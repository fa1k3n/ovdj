//! What the computer says of itself (#737): its heat, power, processor, memory and disk, and how the devices reach it. It is looked at
//! here and goes to the hub once in [`STEP`] ms, which keeps the last hour in memory. Nothing is written down. What a computer cannot
//! say is left out: on Windows the heat, the power and the network.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sysinfo::{MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::handle::Shared;
use crate::words::{Reached, Vitals};

/// As the hub's own (health.rs), which counts in these.
const STEP: u64 = 10_000;
/// The heat and the power come and go within a step.
const OFTEN: Duration = Duration::from_secs(1);
/// A Raspberry Pi: warm from here, and from here it slows itself down.
const PI: [f32; 2] = [70.0, 80.0];
/// Where Linux tells of its devices; `OVDJ_SYS` is another place (the tests).
const SYS: &str = "/sys";
/// A disk that has said nothing for so long does not answer.
const SILENT: Duration = Duration::from_secs(30);
const SOUND_SERVERS: [&str; 4] = ["pipewire", "pipewire-pulse", "wireplumber", "pulseaudio"];

/// A connection from another computer.
pub struct Line {
    pub id: u64,
    pub ip: IpAddr,
    /// ms.
    pub delay: Option<f32>,
}

/// How long it is to a connection's other end and back, as the system has measured it; looked at when something is read from it.
#[derive(Default)]
pub struct Delay {
    /// In µs; 0: not known.
    us: AtomicU64,
    /// When it was looked at, s since 1970: once a second is enough.
    at: AtomicU64,
}

impl Delay {
    pub fn ms(&self) -> Option<f32> {
        Some(self.us.load(Ordering::Relaxed)).filter(|us| *us > 0).map(|us| us as f32 / 1000.0)
    }

    pub fn look(&self, sock: &tokio::net::TcpStream) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        if self.at.swap(now, Ordering::Relaxed) != now
            && let Some(us) = there_and_back(sock)
        {
            self.us.store(us, Ordering::Relaxed);
        }
    }
}

#[cfg(target_os = "linux")]
fn there_and_back(sock: &tokio::net::TcpStream) -> Option<u64> {
    use std::os::fd::AsRawFd;
    let mut len = size_of::<libc::tcp_info>() as libc::socklen_t;
    // SAFETY: tcp_info is numbers only, so zeros are one; the system writes at most `len` bytes of it, and the socket is open as long
    // as it is borrowed.
    let (r, info) = unsafe {
        let mut info: libc::tcp_info = std::mem::zeroed();
        let r = libc::getsockopt(sock.as_raw_fd(), libc::IPPROTO_TCP, libc::TCP_INFO, (&raw mut info).cast(), &raw mut len);
        (r, info)
    };
    (r == 0 && info.tcpi_rtt > 0).then_some(info.tcpi_rtt.into())
}
#[cfg(not(target_os = "linux"))]
fn there_and_back(_: &tokio::net::TcpStream) -> Option<u64> {
    None
}

/// How many bytes sent on a connection its other end has not taken yet. None: the system does not say.
#[cfg(target_os = "linux")]
pub(crate) fn on_its_way(sock: &tokio::net::TcpStream) -> Option<u64> {
    use std::os::fd::AsRawFd;
    let mut n: libc::c_int = 0;
    // SAFETY: the system writes one int, and the socket is open as long as it is borrowed.
    let r = unsafe { libc::ioctl(sock.as_raw_fd(), libc::TIOCOUTQ, &raw mut n) };
    (r == 0).then(|| n.max(0) as u64)
}
#[cfg(not(target_os = "linux"))]
pub(crate) fn on_its_way(_: &tokio::net::TcpStream) -> Option<u64> {
    None
}

/// Look at the computer from now on. `data`: where the state is kept, whose disk is the one that counts.
///
/// A disk or a program may never answer. So it is looked at on a thread of its own, which the end of the program does not wait for
/// (as it does for `spawn_blocking`), and when nothing comes the hub is told so (#743).
pub fn attach(s: &Shared, data: PathBuf, lines: impl Fn() -> Vec<Line> + Send + 'static) {
    let s = s.clone();
    let sys = std::env::var_os("OVDJ_SYS").map_or_else(|| SYS.into(), PathBuf::from);
    let (asks, mut answers) = looks(move || Look::new(sys, data));
    tokio::spawn(async move {
        let mut every = tokio::time::interval(OFTEN);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut told: Option<Instant> = None;
        // the processor has been looked at once; the last look has not come back
        let (mut begun, mut waits) = (false, false);
        loop {
            every.tick().await;
            // the first ones at once, as soon as the processor has been looked at twice
            let due = told.is_none_or(|t| t.elapsed() >= Duration::from_millis(STEP)) && begun;
            if !waits && asks.send(due.then(&lines)).is_err() {
                return;
            }
            let v = match tokio::time::timeout(Duration::from_millis(STEP), answers.recv()).await {
                Ok(None) => return,
                // what comes too late is old: the next one says how it is
                Ok(Some(_)) if std::mem::take(&mut waits) => continue,
                Ok(Some(v)) => {
                    begun = true;
                    v
                }
                Err(_) => {
                    waits = true;
                    Some(Vitals { silent: true, ..Vitals::default() })
                }
            };
            if let Some(v) = v {
                // by the plan and not by when it was done, so that the points stay 10 s apart
                told = Some(told.map_or_else(Instant::now, |t| t + Duration::from_millis(STEP)));
                if told.is_some_and(|t| t.elapsed() > Duration::from_millis(STEP)) {
                    told = Some(Instant::now()); // it slept
                }
                s.act(|hub, now| hub.vitals(&v, now)).await;
            }
        }
    });
}

type Asks = std::sync::mpsc::Sender<Option<Vec<Line>>>;
type Answers = tokio::sync::mpsc::UnboundedReceiver<Option<Vitals>>;

/// The thread that looks: one answer to each question, with all of it when it is asked with the connections. It ends with them.
fn looks(begin: impl FnOnce() -> Look + Send + 'static) -> (Asks, Answers) {
    let (asks, asked) = std::sync::mpsc::channel::<Option<Vec<Line>>>();
    let (tell, answers) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        let mut look = begin();
        while let Ok(lines) = asked.recv() {
            look.often();
            if tell.send(lines.map(|l| look.all(&l))).is_err() {
                return;
            }
        }
    });
    (asks, answers)
}

/// The disk with a folder, looked at on a thread of its own once in a step: when it does not answer, the rest is still told.
struct Disk(Arc<Mutex<Said>>);

/// Free and all, MB, and when it was said.
type Said = (Option<(u64, u64)>, Instant);

impl Disk {
    fn new(look: impl Fn() -> Option<(u64, u64)> + Send + 'static) -> Disk {
        let kept = Arc::new(Mutex::new((None, Instant::now())));
        let to = Arc::downgrade(&kept);
        std::thread::spawn(move || {
            loop {
                let is = look();
                let Some(to) = to.upgrade() else { return };
                *to.lock().unwrap_or_else(PoisonError::into_inner) = (is, Instant::now());
                drop(to);
                std::thread::sleep(Duration::from_millis(STEP));
            }
        });
        Disk(kept)
    }

    /// Free and all, MB, and whether it has been silent for `long`: then what it said last is not told.
    fn says(&self, long: Duration) -> (Option<(u64, u64)>, bool) {
        let (is, at) = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let silent = at.elapsed() > long;
        (is.filter(|_| !silent), silent)
    }
}

struct Look {
    sys: PathBuf,
    disk: Disk,
    /// None: this system does not let itself be asked.
    os: Option<System>,
    /// The processor has been looked at once: from the next time on it says something.
    begun: bool,
    /// The highest since the last step, and whether the power was too weak in it.
    temp: Option<f32>,
    weak: Option<bool>,
}

impl Look {
    fn new(sys: PathBuf, data: PathBuf) -> Look {
        Look { sys, disk: Disk::new(move || disk(&data)), os: System::new().ok(), begun: false, temp: None, weak: None }
    }

    fn often(&mut self) {
        if !self.begun {
            self.processes();
            self.begun = true;
        }
        if let Some((t, _)) = heat(&self.sys) {
            self.temp = Some(self.temp.map_or(t, |x| x.max(t)));
        }
        if let Some(w) = weak(&self.sys) {
            self.weak = Some(self.weak.unwrap_or(false) || w);
        }
    }

    fn processes(&mut self) {
        if let Some(os) = &mut self.os {
            os.refresh_cpu_usage();
            os.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu().without_tasks());
        }
    }

    fn all(&mut self, lines: &[Line]) -> Vitals {
        self.processes();
        let net = network(&self.sys, lines);
        let (disk_mb, disk_silent) = self.disk.says(SILENT);
        let mut v = Vitals {
            temp: self.temp.take(),
            limits: heat(&self.sys).and_then(|(_, l)| l),
            fan: fan(&self.sys),
            weak: self.weak.take(),
            disk_mb,
            disk_silent,
            signal: net.0,
            reached: net.1,
            ..Vitals::default()
        };
        let Some(os) = &mut self.os else { return v };
        os.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        let cores = os.cpus().len().max(1) as f32;
        let all: HashMap<Pid, (Option<Pid>, String, f32)> =
            os.processes().iter().map(|(id, p)| (*id, (p.parent(), p.name().to_string_lossy().into_owned(), p.cpu_usage() / cores))).collect();
        let own = Pid::from_u32(std::process::id());
        let sum = |which: &dyn Fn(Pid, &str) -> bool| {
            let of: Vec<f32> = all.iter().filter(|(id, (_, name, _))| which(**id, name)).map(|(.., (_, _, cpu))| *cpu).collect();
            (!of.is_empty()).then(|| of.iter().sum::<f32>())
        };
        v.cpu = Some(os.global_cpu_usage());
        v.cpu_engine = sum(&|id, _| id == own);
        // what this program has started is Spotify's player: its browser and what taps it
        v.cpu_spotify = sum(&|id, _| id != own && comes_from(&all, id, own));
        v.cpu_sound = sum(&|_, name| SOUND_SERVERS.contains(&name));
        let (total, free) = (os.total_memory(), os.available_memory());
        if total > 0 {
            v.memory = Some((total - free.min(total)) as f32 / total as f32 * 100.0);
            v.memory_mb = Some(total >> 20);
        }
        v
    }
}

fn comes_from(all: &HashMap<Pid, (Option<Pid>, String, f32)>, id: Pid, from: Pid) -> bool {
    let (mut at, mut seen) = (id, HashSet::new());
    while let Some(parent) = all.get(&at).and_then(|(p, ..)| *p) {
        if parent == from {
            return true;
        }
        // a number may be used again while it is looked at
        if !seen.insert(at) {
            return false;
        }
        at = parent;
    }
    false
}

/// Free and all, MB, on the disk that has the folder. No other disk is asked: one that OV DJ does not use may be the one that never
/// answers (#743).
#[cfg(target_os = "linux")]
fn disk(folder: &Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let at = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    // SAFETY: statvfs is numbers only, so zeros are one; the system writes one of them, and the name ends with a zero.
    let (r, d) = unsafe {
        let mut d: libc::statvfs = std::mem::zeroed();
        let r = libc::statvfs(at.as_ptr(), &raw mut d);
        (r, d)
    };
    #[allow(clippy::useless_conversion, clippy::unnecessary_cast)] // other widths on other computers
    let mb = |blocks: u64| blocks.saturating_mul(d.f_frsize as u64) >> 20;
    #[allow(clippy::unnecessary_cast)]
    (r == 0).then(|| (mb(d.f_bavail as u64), mb(d.f_blocks as u64)))
}
#[cfg(not(target_os = "linux"))]
fn disk(folder: &Path) -> Option<(u64, u64)> {
    // on Windows canonicalize gives `\\?\C:\…`, which is on no disk that has a letter
    let at = if cfg!(windows) { std::path::absolute(folder) } else { std::fs::canonicalize(folder) }.ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list_specifics(sysinfo::DiskRefreshKind::nothing().with_storage()).ok()?;
    let d = disks.iter().filter(|d| at.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len())?;
    Some((d.available_space() >> 20, d.total_space() >> 20))
}

fn number(file: &Path) -> Option<f32> {
    std::fs::read_to_string(file).ok()?.trim().parse().ok()
}

/// The computer's sensors, by their names.
fn sensors(sys: &Path) -> Vec<(String, PathBuf)> {
    let Ok(all) = std::fs::read_dir(sys.join("class/hwmon")) else { return Vec::new() };
    let mut out: Vec<_> =
        all.flatten().filter_map(|d| Some((std::fs::read_to_string(d.path().join("name")).ok()?.trim().to_string(), d.path()))).collect();
    out.sort();
    out
}

/// How hot the processor is, °C, and from where it is hot and slows down, when that is known.
fn heat(sys: &Path) -> Option<(f32, Option<[f32; 2]>)> {
    let all = sensors(sys);
    let (name, at) = ["cpu_thermal", "coretemp", "k10temp"].iter().find_map(|n| all.iter().find(|(name, _)| name == n))?;
    let of = |what: &str| number(&at.join(what)).map(|t| t / 1000.0);
    let limits = if name == "cpu_thermal" { Some(PI) } else { of("temp1_crit").filter(|t| *t > 50.0).map(|slow| [slow - 10.0, slow]) };
    Some((of("temp1_input")?, limits))
}

/// Whether a Raspberry Pi's power is too weak now; None on another computer. The system asks the Pi every other second.
fn weak(sys: &Path) -> Option<bool> {
    let all = sensors(sys);
    let (_, at) = all.iter().find(|(name, _)| name == "rpi_volt")?;
    Some(number(&at.join("in0_lcrit_alarm"))? > 0.0)
}

fn fan(sys: &Path) -> Option<f32> {
    sensors(sys).iter().find_map(|(_, at)| number(&at.join("fan1_input")))
}

/// Its own signal to a Wi-Fi that it has joined, and how each device comes to it.
fn network(sys: &Path, lines: &[Line]) -> (Option<f32>, Vec<(u64, Reached)>) {
    let wifi = |dev: &str| sys.join("class/net").join(dev).join("phy80211").exists();
    let radio = std::fs::read_dir(sys.join("class/net")).is_ok_and(|d| d.flatten().any(|d| wifi(&d.file_name().to_string_lossy())));
    let said =
        |args: &[&str]| Command::new("iw").args(args).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let radios = if radio { radios(&said(&["dev"])) } else { Vec::new() };
    let heard: HashMap<String, f32> = radios.iter().flat_map(|(dev, _)| signals(&said(&["dev", dev, "station", "dump"]), dev)).collect();
    let near = neighbours(&std::fs::read_to_string("/proc/net/arp").unwrap_or_default());
    let own =
        radios.iter().filter(|(_, own)| !own).find_map(|(dev, _)| heard.iter().find(|(k, _)| k.starts_with(&format!("{dev} "))).map(|(_, s)| *s));
    let reached = lines.iter().map(|l| {
        let to = near.get(&l.ip);
        let radio = to.and_then(|(dev, _)| radios.iter().find(|(d, _)| d == dev));
        let by = match (to, radio) {
            (Some(_), Some((_, true))) => Some("wifi"),
            (Some((dev, _)), None) if sys.join("class/net").join(dev).join("device").exists() => Some("cable"),
            _ => None, // by a network of somebody else's, or not known
        };
        let signal = to.filter(|_| by == Some("wifi")).and_then(|(dev, mac)| heard.get(&format!("{dev} {mac}")).copied());
        (l.id, Reached { by, signal, delay: l.delay })
    });
    (own, reached.collect())
}

/// `iw dev`: the Wi-Fi cards, and whether each makes a network of its own.
fn radios(said: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut at = None;
    for l in said.lines().map(str::trim) {
        if let Some(dev) = l.strip_prefix("Interface ") {
            at = Some(dev.to_string());
        } else if l.starts_with("Unnamed") {
            at = None;
        } else if let (Some(kind), Some(dev)) = (l.strip_prefix("type "), &at) {
            out.push((dev.clone(), kind == "AP"));
        }
    }
    out
}

/// `iw dev X station dump`: how strong each other end is heard, dBm, by the card and its address.
fn signals(said: &str, dev: &str) -> Vec<(String, f32)> {
    let mut out = Vec::new();
    let mut at = None;
    for l in said.lines() {
        if let Some(rest) = l.strip_prefix("Station ") {
            at = rest.split(' ').next().map(str::to_ascii_lowercase);
        } else if let (Some(rest), Some(mac)) = (l.trim().strip_prefix("signal:"), &at) {
            // `signal:  	-52 [-55, -54] dBm`
            if let Some(s) = rest.split_whitespace().next().and_then(|s| s.parse().ok()) {
                out.push((format!("{dev} {mac}"), s));
            }
        }
    }
    out
}

/// `/proc/net/arp`: the card and the address behind each IP address.
fn neighbours(table: &str) -> HashMap<IpAddr, (String, String)> {
    let row = |l: &str| {
        let f: Vec<&str> = l.split_whitespace().collect();
        Some((f.first()?.parse().ok()?, (f.get(5)?.to_string(), f.get(3)?.to_ascii_lowercase())))
    };
    table.lines().skip(1).filter_map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A computer's /sys with these sensors: name, file, what is in it.
    fn sys(all: &[(&str, &[(&str, &str)])]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (i, (name, files)) in all.iter().enumerate() {
            let at = dir.path().join(format!("class/hwmon/hwmon{i}"));
            fs::create_dir_all(&at).unwrap();
            fs::write(at.join("name"), format!("{name}\n")).unwrap();
            files.iter().for_each(|(f, text)| fs::write(at.join(f), format!("{text}\n")).unwrap());
        }
        dir
    }

    /// Requirements: RP-229.
    #[test]
    fn a_pi_a_laptop_and_a_computer_that_says_nothing() {
        let pi = sys(&[("rpi_volt", &[("in0_lcrit_alarm", "1")]), ("cpu_thermal", &[("temp1_input", "72400")])]);
        assert_eq!((heat(pi.path()), weak(pi.path()), fan(pi.path())), (Some((72.4, Some(PI))), Some(true), None));
        let laptop = sys(&[
            ("acpitz", &[("temp1_input", "20000")]),
            ("coretemp", &[("temp1_input", "61000"), ("temp1_crit", "100000")]),
            ("thinkpad", &[("fan1_input", "2900")]),
        ]);
        assert_eq!((heat(laptop.path()), weak(laptop.path()), fan(laptop.path())), (Some((61.0, Some([90.0, 100.0]))), None, Some(2900.0)));
        let none = tempfile::tempdir().unwrap();
        assert_eq!((heat(none.path()), weak(none.path()), fan(none.path())), (None, None, None));
    }

    /// Requirements: RP-229.
    #[test]
    fn the_worst_of_a_step_is_told() {
        let pi = sys(&[("rpi_volt", &[("in0_lcrit_alarm", "1")]), ("cpu_thermal", &[("temp1_input", "75000")])]);
        let mut look = Look::new(pi.path().into(), pi.path().into());
        look.often();
        fs::write(pi.path().join("class/hwmon/hwmon0/in0_lcrit_alarm"), "0").unwrap();
        fs::write(pi.path().join("class/hwmon/hwmon1/temp1_input"), "60000").unwrap();
        look.often();
        let v = look.all(&[]);
        assert_eq!((v.temp, v.weak, v.limits), (Some(75.0), Some(true), Some(PI)));
        assert!(v.cpu.is_some() && v.cpu_engine.is_some() && v.memory.is_some_and(|m| m > 0.0 && m < 100.0), "{v:?}");
        assert!(!v.disk_silent && disk(pi.path()).is_some_and(|(free, all)| free <= all && all > 0), "{v:?}");
        // elsewhere the drive is asked, whether the folder is there or not
        assert!(cfg!(not(target_os = "linux")) || disk(&pi.path().join("not there")).is_none());
        look.often();
        assert_eq!((look.all(&[]).temp, look.weak), (Some(60.0), None));
    }

    /// Requirements: RP-229.
    #[test]
    fn a_disk_that_does_not_answer_holds_nothing_up() {
        let (go, held) = std::sync::mpsc::channel::<()>();
        // it answers once, and then never again
        let first = std::sync::atomic::AtomicBool::new(true);
        let d = Disk::new(move || {
            if !first.swap(false, Ordering::Relaxed) {
                let _ = held.recv();
            }
            Some((21_000, 29_000))
        });
        let begun = Instant::now();
        while d.says(SILENT).0.is_none() {
            assert!(begun.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(d.says(SILENT), (Some((21_000, 29_000)), false));
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(d.says(Duration::from_millis(10)), (None, true), "what it said last is old");
        drop(go);
    }

    /// Requirements: RP-229.
    #[test]
    fn a_look_that_hangs_does_not_keep_the_program() {
        let (go, held) = std::sync::mpsc::channel::<()>();
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        let begun = Instant::now();
        rt.block_on(async {
            let (asks, mut answers) = looks(move || {
                let _ = held.recv();
                Look::new("/".into(), "/".into())
            });
            asks.send(None).unwrap();
            assert!(tokio::time::timeout(Duration::from_millis(50), answers.recv()).await.is_err());
        });
        drop(rt); // waits for what spawn_blocking has begun
        assert!(begun.elapsed() < Duration::from_secs(5));
        drop(go);
    }

    /// Requirements: RP-229.
    #[test]
    fn the_wifi_cards_and_who_is_heard_on_them() {
        let dev = "phy#0\n\tUnnamed/non-netdev interface\n\t\twdev 0x2\n\t\ttype P2P-device\n\tInterface wlan0\n\t\tifindex 3\n\t\tssid OV DJ\n\t\ttype AP\n\tInterface wlan1\n\t\ttype managed\n";
        assert_eq!(radios(dev), [("wlan0".to_string(), true), ("wlan1".to_string(), false)]);
        let dump = "Station AA:bb:cc:00:11:22 (on wlan0)\n\tinactive time:\t40 ms\n\tsignal:  \t-52 [-55, -54] dBm\n\tsignal avg:\t-51 dBm\n";
        assert_eq!(signals(dump, "wlan0"), [("wlan0 aa:bb:cc:00:11:22".to_string(), -52.0)]);
        let arp = "IP address       HW type     Flags       HW address            Mask     Device\n10.42.0.7        0x1         0x2         aa:bb:cc:00:11:22     *        wlan0\n";
        assert_eq!(neighbours(arp)[&"10.42.0.7".parse::<IpAddr>().unwrap()], ("wlan0".to_string(), "aa:bb:cc:00:11:22".to_string()));
    }
}
