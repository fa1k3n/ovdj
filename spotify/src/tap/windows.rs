//! The tap on Windows (#144): WASAPI's loopback of one program and what it starts (Windows 10 2004 and later).
//!
//! The browser runs in a job of ours: that says which sound is the player's, and Windows ends the browser with us, also after a crash.
//! It plays to the speakers as every program does, so it is turned down to where nobody hears it; see [`crate::level`].

use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{
    BLOB, CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IAgileObject, IAgileObject_Impl,
};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{BOOL, HRESULT, IUnknown, Interface, PWSTR, Ref, Result, implement};

use super::{KEEP, RATE, Tap};
use crate::Pcm;
use crate::level::{Keeper, Lift, Volume};

/// Interleaved stereo f32 at [`RATE`]; Windows converts.
const FORMAT: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
    nChannels: 2,
    nSamplesPerSec: RATE,
    nAvgBytesPerSec: RATE * 8,
    nBlockAlign: 8,
    wBitsPerSample: 32,
    cbSize: 0,
};
/// How long Windows may keep sound for us, in 100 ns: 0.2 s.
const BUFFER: i64 = 2_000_000;
/// How often the volumes are looked at: until the player is turned down, and after.
const LOOK: Duration = Duration::from_millis(50);
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// A handle that is closed with its owner.
struct Owned(HANDLE);
// SAFETY: a kernel handle may be used from any thread
unsafe impl Send for Owned {}
unsafe impl Sync for Owned {}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: ours, and closed once
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The browser and everything it starts. Closing it ends them.
struct Job(Owned);

impl Job {
    fn new() -> Result<Job> {
        // SAFETY: `limits` is the structure this class wants, and of its size
        unsafe {
            let job = Job(Owned(CreateJobObjectW(None, None)?));
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(job.0.0, JobObjectExtendedLimitInformation, &raw const limits as *const _, size_of_val(&limits) as u32)?;
            Ok(job)
        }
    }
    fn take(&self, pid: u32) -> Result<()> {
        // SAFETY: both handles live through the call
        unsafe {
            let p = Owned(OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid)?);
            AssignProcessToJobObject(self.0.0, p.0)
        }
    }
    fn end(&self) {
        // SAFETY: as above
        let _ = unsafe { TerminateJobObject(self.0.0, 0) };
    }
    /// Is `pid` in the job, and which program is it? None when Windows does not say, as for a process that is gone.
    fn look(&self, pid: u32) -> Option<(bool, String)> {
        // SAFETY: `name` is as long as `n` says, and Windows writes how much it used
        unsafe {
            let p = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
            let mut ours = BOOL(0);
            IsProcessInJob(p.0, Some(self.0.0), &mut ours).ok()?;
            let (mut name, mut n) = ([0u16; 1024], 1024);
            QueryFullProcessImageNameW(p.0, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n).ok()?;
            Some((ours.as_bool(), String::from_utf16_lossy(&name[..n as usize]).to_lowercase()))
        }
    }
}

pub struct LoopbackTap {
    job: Arc<Job>,
    pid: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl LoopbackTap {
    /// `dir`: where the browser's volume from before is kept while the player runs.
    pub fn open(pcm: Arc<Pcm>, dir: &Path) -> std::result::Result<LoopbackTap, String> {
        let job = Arc::new(Job::new().map_err(|e| e.to_string())?);
        let (pid, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let run = Run { job: job.clone(), pid: pid.clone(), stop: stop.clone(), pcm, kept: dir.join("browser-volume.json") };
        let thread = std::thread::Builder::new().name("spotify-tap".into()).spawn(move || run.run()).map_err(|e| e.to_string())?;
        Ok(LoopbackTap { job, pid, stop, thread: Mutex::new(Some(thread)) })
    }
}

impl Tap for LoopbackTap {
    fn browser_env(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn watch_pid(&self, pid: u32) {
        if let Err(e) = self.job.take(pid) {
            tracing::warn!("spotify tap: cannot keep the player's browser apart, so it stays silent: {e}");
        }
        self.pid.store(pid, Ordering::SeqCst);
    }
    fn close(&self) {
        // first the browser: its volume is put back when it plays no more
        self.job.end();
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.lock().unwrap().take() {
            let _ = t.join();
        }
    }
}

struct Run {
    job: Arc<Job>,
    pid: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    pcm: Arc<Pcm>,
    kept: PathBuf,
}

impl Run {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn run(self) {
        // SAFETY: this thread's own, and ended below when it began
        if let Err(e) = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok() } {
            tracing::warn!("spotify tap: Windows' sound cannot be used: {e}");
            return;
        }
        let kept = std::fs::read(&self.kept).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let mut volumes = Volumes { keeper: Keeper::new(kept), written: kept, ours: Vec::new(), program: String::new() };
        let mut told = String::new();
        while !self.stopped() {
            if let Err(e) = self.listen(&mut volumes) {
                // once for each fault, not once a second
                let why = e.to_string();
                if why != told {
                    tracing::warn!("spotify tap: cannot hear the player's browser: {why}; trying again");
                    told = why;
                }
                for _ in 0..20 {
                    if !self.stopped() {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        }
        volumes.put_back(&self.kept);
        drop(volumes);
        // SAFETY: every COM object of this thread is gone
        unsafe { CoUninitialize() };
    }

    /// Take in the browser's sound until told to stop.
    fn listen(&self, volumes: &mut Volumes) -> Result<()> {
        let pid = loop {
            match self.pid.load(Ordering::SeqCst) {
                _ if self.stopped() => return Ok(()),
                0 => std::thread::sleep(Duration::from_millis(5)),
                pid => break pid,
            }
        };
        let (_client, from) = capture(pid)?;
        tracing::info!("spotify tap: the browser's sound is taken in, and it is turned down in Windows");
        let (mut lift, mut low, mut looked) = (Lift::default(), false, None::<Instant>);
        while !self.stopped() {
            if looked.is_none_or(|t| t.elapsed() >= if low { LOOK_AGAIN } else { LOOK }) {
                low = volumes.look(&self.job, &self.kept).unwrap_or(false);
                looked = Some(Instant::now());
            }
            // SAFETY: the buffer is Windows' until it is released, and as long as it says
            unsafe {
                while from.GetNextPacketSize()? > 0 {
                    let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                    from.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    let n = frames as usize * 2;
                    let mut s = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        vec![0.0; n]
                    } else {
                        std::slice::from_raw_parts(data as *const f32, n).to_vec()
                    };
                    from.ReleaseBuffer(frames)?;
                    lift.feed(&mut s, low);
                    self.pcm.push_live(&s, KEEP);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }
}

/// The volumes that Windows has for the browser.
struct Volumes {
    keeper: Keeper,
    /// What is in the file.
    written: Option<Volume>,
    /// The player's, kept so that they can be put back when it is gone.
    ours: Vec<(String, ISimpleAudioVolume)>,
    /// The browser's program: another process of it is the user's own.
    program: String,
}

impl Volumes {
    /// Turn the player down, and leave the user's own windows as they were. True when the player plays, all of it turned down.
    fn look(&mut self, job: &Job, kept: &Path) -> Result<bool> {
        let (mut theirs, mut found, mut low) = (Vec::new(), false, true);
        for s in sessions()? {
            // SAFETY: plain calls on an object we hold
            let Ok(pid) = (unsafe { s.GetProcessId() }) else { continue };
            let Some((ours, program)) = job.look(pid) else { continue };
            let Ok(volume) = s.cast::<ISimpleAudioVolume>() else { continue };
            if !ours {
                theirs.push((program, volume));
                continue;
            }
            found = true;
            self.program = program;
            if let Some(v) = self.keeper.ours(get(&volume)?) {
                // written first: after a crash it is known what it was
                self.write(kept);
                low = false; // from the next look on
                set(&volume, v)?;
            }
            let id = id(&s)?;
            if !self.ours.iter().any(|(i, _)| *i == id) {
                self.ours.push((id, volume));
            }
        }
        for (_, volume) in theirs.iter().filter(|(p, _)| *p == self.program) {
            if let Some(v) = self.keeper.theirs(get(volume)?) {
                set(volume, v)?;
            }
        }
        Ok(found && low)
    }

    fn write(&mut self, kept: &Path) {
        let before = self.keeper.before();
        if before.is_some() && before != self.written {
            match std::fs::write(kept, serde_json::to_vec(&before).expect("json")) {
                Ok(()) => self.written = before,
                Err(e) => tracing::warn!("spotify tap: cannot keep the browser's volume: {e}"),
            }
        }
    }

    /// The browser as it was before the player.
    fn put_back(&mut self, kept: &Path) {
        if self.ours.is_empty() {
            return; // it never played: what a crash left is for the next time
        }
        let mut all = true;
        for (_, v) in self.ours.drain(..) {
            if let Err(e) = set(&v, self.keeper.back()) {
                tracing::warn!("spotify tap: cannot put the browser's volume back: {e}");
                all = false;
            }
        }
        if all {
            let _ = std::fs::remove_file(kept);
        }
    }
}

fn get(v: &ISimpleAudioVolume) -> Result<Volume> {
    // SAFETY: plain calls on an object we hold
    unsafe { Ok(Volume { level: v.GetMasterVolume()?, muted: v.GetMute()?.as_bool() }) }
}

fn set(v: &ISimpleAudioVolume, to: Volume) -> Result<()> {
    // SAFETY: as above; no event context
    unsafe {
        v.SetMasterVolume(to.level, std::ptr::null())?;
        v.SetMute(to.muted, std::ptr::null())
    }
}

fn id(s: &IAudioSessionControl2) -> Result<String> {
    // SAFETY: the string is ours to free, once
    unsafe {
        let p = s.GetSessionInstanceIdentifier()?;
        let id = p.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        Ok(id)
    }
}

/// Every program's sound, on every output there is.
fn sessions() -> Result<Vec<IAudioSessionControl2>> {
    let mut all = Vec::new();
    // SAFETY: plain COM calls
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..list.GetCount()? {
            // an output can go away while we look
            let Ok(manager) = list.Item(d).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
            let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
            for i in 0..sessions.GetCount()? {
                if let Ok(s) = sessions.GetSession(i).and_then(|s| s.cast()) {
                    all.push(s);
                }
            }
        }
    }
    Ok(all)
}

#[implement(IActivateAudioInterfaceCompletionHandler, IAgileObject)]
struct Done(Arc<Owned>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        // SAFETY: the event lives as long as this
        unsafe { SetEvent(self.0.0) }
    }
}
impl IAgileObject_Impl for Done_Impl {}

/// The sound of `pid` and what it started.
fn capture(pid: u32) -> Result<(IAudioClient, IAudioCaptureClient)> {
    // SAFETY: `params` and `how` live until the activation is done, which is waited for
    unsafe {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };
        // never dropped: it points to `params`, which is not COM's to free
        let how = ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&params) as u32, pBlobData: &raw mut params as *mut u8 } },
                    ..Default::default()
                }),
            },
        });
        let event = Arc::new(Owned(CreateEventW(None, true, false, None)?));
        let done: IActivateAudioInterfaceCompletionHandler = Done(event.clone()).into();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*how), &done)?;
        if WaitForSingleObject(event.0, 5000) != WAIT_OBJECT_0 {
            return Err(windows::core::Error::new(E_FAIL, "Windows does not answer"));
        }
        let (mut hr, mut got) = (HRESULT(0), None::<IUnknown>);
        op.GetActivateResult(&mut hr, &mut got)?;
        hr.ok()?;
        let client: IAudioClient = got.ok_or(E_FAIL)?.cast()?;
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &FORMAT, None)?;
        let from: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        Ok((client, from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    fn output() -> Result<IMMDevice> {
        // SAFETY: plain COM calls
        unsafe {
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            all.GetDefaultAudioEndpoint(eRender, eConsole)
        }
    }

    /// Not a test: the program the test below listens to, a tone at half of full.
    #[test]
    #[ignore = "run by the_player_is_heard_by_us_alone"]
    fn tone() {
        // SAFETY: as in Windows' own example of playing a stream
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let client: IAudioClient = output().unwrap().Activate(CLSCTX_ALL, None).unwrap();
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &FORMAT, None).unwrap();
            let size = client.GetBufferSize().unwrap();
            let to: IAudioRenderClient = client.GetService().unwrap();
            client.Start().unwrap();
            let (began, mut n) = (Instant::now(), 0u32);
            while began.elapsed() < Duration::from_secs(60) {
                let room = size - client.GetCurrentPadding().unwrap();
                if room == 0 {
                    // Windows gives no memory for nothing, and a slice may not be made of that
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                let s = std::slice::from_raw_parts_mut(to.GetBuffer(room).unwrap() as *mut f32, room as usize * 2);
                for f in s.as_chunks_mut::<2>().0 {
                    f.fill((n as f32 * 441.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.5);
                    n = (n + 1) % RATE;
                }
                to.ReleaseBuffer(room, 0).unwrap();
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    struct Tone(Child);
    impl Tone {
        fn new() -> Tone {
            Tone(Command::new(std::env::current_exe().unwrap()).args(["--exact", "tap::windows::tests::tone", "--ignored"]).spawn().unwrap())
        }
        fn volume(&self) -> Option<Volume> {
            // SAFETY: a plain call
            let mine = |s: &IAudioSessionControl2| unsafe { s.GetProcessId() }.is_ok_and(|p| p == self.0.id());
            get(&sessions().ok()?.iter().find(|s| mine(s))?.cast().ok()?).ok()
        }
        fn until(&self, level: f32) {
            let began = Instant::now();
            while !self.volume().is_some_and(|v| (v.level - level).abs() < 1e-4 && !v.muted) {
                assert!(began.elapsed() < Duration::from_secs(10), "{:?} is not {level}", self.volume());
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
    impl Drop for Tone {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// The loudest sample of the next second.
    fn loudest(pcm: &Pcm) -> f32 {
        let (mut top, mut q) = (0f32, std::collections::VecDeque::new());
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(20));
            pcm.take(KEEP, &mut q);
            top = q.drain(..).fold(top, |a: f32, s| a.max(s.abs()));
        }
        top
    }

    /// Requirements: SP-19.
    #[test]
    fn the_player_is_heard_by_us_alone_and_the_users_volume_comes_back() {
        // SAFETY: this thread's own; the test's process ends it
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        if output().is_err() {
            println!("NOT TESTED: this computer has no sound output");
            return;
        }
        let dir = std::env::temp_dir().join(format!("ovdj-test-tap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pcm = Pcm::new();
        let tap = LoopbackTap::open(pcm.clone(), &dir).unwrap();
        let player = Tone::new();
        tap.watch_pid(player.0.id());
        player.until(crate::level::LOW);
        std::thread::sleep(Duration::from_millis(700));
        let top = loudest(&pcm);
        assert!((0.45..0.55).contains(&top), "heard as loud as it plays: {top}");
        assert!(dir.join("browser-volume.json").exists());

        // the same program, started by the user: Windows gives it the player's volume, and we the one from before
        let own = Tone::new();
        own.until(1.0);
        std::thread::sleep(Duration::from_millis(700));
        player.until(crate::level::LOW);
        let top = loudest(&pcm);
        assert!((0.45..0.55).contains(&top), "the user's own is not taken in: {top}");
        drop(own);

        tap.close();
        assert!(!dir.join("browser-volume.json").exists());
        let later = Tone::new();
        std::thread::sleep(Duration::from_secs(1));
        later.until(1.0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Edge itself, whose sound comes from a process of its own: open from the start as the player's page has it, and 3 s later a tone.
    /// Requirements: SP-19.
    #[test]
    #[ignore = "needs Edge and a sound output"]
    fn edge_is_heard_as_loud_as_it_plays() {
        use crate::browser::{Kind, find, prepare, spawn};
        const PAGE: &str = "data:text/html,<script>const c = new AudioContext(), s = c.createConstantSource(); s.offset.value = 1e-6; \
            s.connect(c.destination); s.start(); const o = c.createOscillator(), g = c.createGain(); g.gain.value = 0.5; \
            o.connect(g); g.connect(c.destination); o.start(c.currentTime + 3);</script>";
        let dir = std::env::temp_dir().join(format!("ovdj-test-tap-edge-{}", std::process::id()));
        let profile = dir.join("profile");
        prepare(Kind::Chromium, &profile, None).unwrap();
        let pcm = Pcm::new();
        let tap = LoopbackTap::open(pcm.clone(), &dir).unwrap();
        let mut edge = spawn(Kind::Chromium, &find(Kind::Chromium).unwrap(), &profile, PAGE, false, &[]).unwrap();
        tap.watch_pid(edge.id());
        // never louder than it plays, from its first sound on. For 20 s, and on until the tone has been there for 5: Edge may be slow to start
        let mut heard: Vec<f32> = Vec::new();
        while heard.len() < 20 || heard.len() < 60 && heard[heard.len() - 5..].iter().any(|t| *t <= 0.45) {
            heard.push(loudest(&pcm));
        }
        tap.close();
        let _ = edge.wait();
        let _ = std::fs::remove_dir_all(dir);
        println!("{heard:?}");
        assert!(heard.iter().all(|t| *t < 0.55), "{heard:?}");
        assert!(heard[heard.len() - 5..].iter().all(|t| *t > 0.45), "{heard:?}");
    }

    /// Requirements: SP-19.
    #[test]
    fn the_browser_ends_with_us() {
        let job = Job::new().unwrap();
        let mut child = Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        job.take(child.id()).unwrap();
        let (ours, program) = job.look(child.id()).unwrap();
        assert!(ours && program.ends_with("ping.exe"), "{program}");
        assert!(!job.look(std::process::id()).unwrap().0);
        // as when we crash: Windows closes what we had
        drop(job);
        let began = Instant::now();
        while child.try_wait().unwrap().is_none() {
            assert!(began.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
