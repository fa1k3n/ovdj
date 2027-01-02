//! `ovdj-engine`: the OVCP core behind TCP (5270, try it with `nc` or `telnet`) and WebSocket (5271, `/ovcp`).
//! Without `--sound` the audio is fake: what the core asks of it is printed, and songs "play" by the clock. With it,
//! each channel plays on its outputs from `default.toml` (#58; `--list-outputs` lists them) and the songs'
//! positions and ends come from the samples played.
//! The venue (channels, ports, the media folder, OVR) comes from `default.toml` in `$XDG_CONFIG_HOME/ovdj`, or
//! `--config FILE`; nothing is built in, so without one the server has no channels and no lanes (#47). The clips
//! come from the media folder (`--media` or `default.toml`), scanned and watched; without one, a few demo clips.
//!
//! With the `spotify` feature, `spotify:track:…` clips play through Spotify's web player in a browser the server
//! starts (with `--sound`), and the STREAMING commands (Spotify) log in and look up links. The login is kept in DATA/spotify.
//!
//! With the `ovr` feature it can follow a game on stats.swehockey.se: the one given with `--game ID`, or the one a
//! screen picks with `MATCH GAME ID`, while OVR feeds the game time or the match data (#191).
//! `[gametime.ovr]` and `[matchdata.ovr]` in `default.toml` (both: `--ovr`) say so for the first start, when there is no
//! saved state; later starts keep what `MATCH GAMETIME` and `MATCH MATCHDATA` switched to.
//!
//! The state (lanes, what they hold, Played, AUTO, LOOP, start points, mixer, the match's own values) is saved in DATA/ovcp-state.json
//! after every change and comes back at the next start, nothing playing; sessions are kept in DATA/sessions.

use std::path::PathBuf;
use std::sync::Arc;

use ovcp::config::Config;
use ovcp::core::{ClipInfo, Core};
use ovcp::handle::{AudioOut, Shared};
use ovcp::hub::{Hub, Out};
use ovcp::line::{Command, MatchOp};
use ovcp::media::{self, MediaIndex, News};
use ovcp::secure::{Identity, Setup};
use ovcp::server::{Net, serve_secure};
use ovcp::sound::Locate;
use tokio::net::TcpListener;

/// How long the server waits for the media folder to be read before it listens.
const READ_FIRST: std::time::Duration = std::time::Duration::from_secs(1);

const HELP: &str =
    "ovdj-engine [--config FILE] [--media DIR] [--data DIR] [--scripts DIR] [--listen ADDR:PORT] [--ws ADDR:PORT] [--web DIR] [--sound] [--ovr] [--game ID]
           [--spotify-sim] [--spotify-client-id ID] [--spotify-window]
ovdj-engine --list-outputs
  --config  the venue instead of ~/.config/ovdj/default.toml (see default.example.toml); the options below
            override it. Without either: no channels and no lanes
  --media   the media folder, scanned and watched: \"goals/a\" is DIR/goals/a.mp3; without one, a few demo clips
  --data    where the state, the sessions, the media index, the Spotify login and the paired devices are kept
            (default ~/.local/share/ovdj)
  --scripts the venue's own automation scripts, *.lua (default ~/.config/ovdj/scripts)
  --listen  %PROTOCOL% over TCP (default 127.0.0.1:5270; 0.0.0.0:5270 for other computers, which must pair)
  --ws      %PROTOCOL% over WebSocket, path /ovcp (default 127.0.0.1:5271; 0.0.0.0:5271 for other computers)
  --web     serve DIR's files on the WebSocket port: http://ADDR:PORT/ is DIR/index.html
  --sound   play on each channel's outputs from default.toml (needs the `sound` feature)
  --list-outputs  the sound outputs there are now (Bluetooth speakers included), as default.toml names them
  --ovr     game time and match data from OVR at the first start (no saved state yet), as [gametime.ovr] and
            [matchdata.ovr] in default.toml: the game chosen on stats.swehockey.se (needs the `ovr` feature).
            Later starts keep what MATCH GAMETIME and MATCH MATCHDATA last set
  --game    the game to follow, its id on the site (or a screen sends MATCH GAME ID)
  --spotify-sim        simulate Spotify: any login works and links give made-up tracks (needs the `spotify` feature)
  --spotify-client-id  your Spotify app's Client ID (kept in DATA/spotify/app.json for later starts); for private
                       listening, not for games: https://developer.spotify.com/policy
  --spotify-window     show the Spotify player's browser window";

/// The Spotify options.
#[derive(Default)]
struct Sp {
    sim: bool,
    client_id: Option<String>,
    window: bool,
}

/// Whether the computer's clock follows the internet's: the kernel then knows how far off it may be, as `timedatectl` asks it. Where that
/// cannot be asked it is taken to be right, as such a computer has a clock that runs while it is off.
#[cfg(target_os = "linux")]
fn clock_is_right() -> bool {
    // SAFETY: all zeros is a timex that changes nothing, and it outlives the call.
    let mut t: libc::timex = unsafe { std::mem::zeroed() };
    unsafe { libc::adjtimex(&mut t) >= 0 && t.maxerror < 16_000_000 }
}
#[cfg(not(target_os = "linux"))]
fn clock_is_right() -> bool {
    true
}

/// How long a Linux computer has been on, ms, its sleep too. The engine's own clock ([`std::time::Instant`]) stands still there
/// while the computer sleeps, and a sleep would look as if somebody set the clock.
fn up_ms() -> Option<u64> {
    let up = std::fs::read_to_string("/proc/uptime").ok()?;
    Some((up.split(' ').next()?.parse::<f64>().ok()? * 1000.0) as u64)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // What the Spotify player does (connected, ready, gone, started again) goes to the log with the rest.
    #[cfg(feature = "spotify")]
    tracing_subscriber::fmt().with_writer(std::io::stderr).with_ansi(false).without_time().with_target(false).init();
    let (mut config_file, mut media_dir, mut data_dir, mut listen, mut ws, mut sound) = (None, None, None, None, None, false);
    let (mut ovr, mut game, mut web) = (false, None, None::<PathBuf>);
    let mut sp = Sp::default();
    let mut with_stdin = false;
    let mut scripts_dir = None;
    // the files of the old name, once (#136)
    for m in ovcp::config::move_old_name() {
        eprintln!("moved {m} (this is {} now)", ovdj_names::ENGINE);
    }
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| exit_help());
        match a.as_str() {
            "--config" => config_file = Some(PathBuf::from(value())),
            "--media" => media_dir = Some(PathBuf::from(value())),
            "--data" => data_dir = Some(PathBuf::from(value())),
            "--scripts" => scripts_dir = Some(PathBuf::from(value())),
            "--listen" => listen = Some(value()),
            "--ws" => ws = Some(value()),
            "--sound" => sound = true,
            "--list-outputs" => list_outputs(),
            "--ovr" => ovr = true,
            "--web" => web = Some(PathBuf::from(value())),
            "--game" => game = Some(value()),
            "--spotify-sim" => sp.sim = true,
            "--spotify-client-id" => sp.client_id = Some(value()),
            "--spotify-window" => sp.window = true,
            // for the tray program on Windows (#144), which has no SIGTERM to send: not in the help
            "--stop-with-stdin" => with_stdin = true,
            _ => exit_help(),
        }
    }
    let (mut config, config_file) = Config::find(config_file.as_deref()).unwrap_or_else(|e| {
        eprintln!("the setup: {e}");
        std::process::exit(WRONG_SETUP)
    });
    match &config_file {
        Some(f) => eprintln!("setup from {}", f.display()),
        None => eprintln!("no setup file ({} not found)", ovcp::config::default_path().unwrap_or_else(|| ovcp::config::FILE.into()).display()),
    }
    config.paths.media = media_dir.or(config.paths.media);
    config.paths.data = data_dir.or(config.paths.data);
    let scripts_dir = scripts_dir.or(config.paths.scripts.clone()).or_else(ovcp::config::default_scripts);
    let listen = listen.unwrap_or_else(|| config.ovcp.at(config.ovcp.tcp_port));
    let ws = ws.unwrap_or_else(|| config.ovcp.at(config.ovcp.ws_port));
    let adapters = if ovr { ovcp::game::OVR } else { config.adapters() };
    let site = if ovr { ovcp::game::Source::Ovr } else { config.source() };
    if sound && !cfg!(feature = "sound") {
        eprintln!("--sound: this ovdj-engine is built without the `sound` feature");
        std::process::exit(2);
    }
    let mut core = Core::with_channels(config.channel_ids());
    for c in &config.channels {
        core.channels.get_mut(c.id.get_ref()).expect("just made").name = c.name.clone();
    }
    if let Some(p) = &config.pfl {
        core.add_pfl(p.blend.as_ref().map_or(0.0, |b| *b.get_ref()));
    }
    if core.channels.is_empty() {
        eprintln!("no channels set up: no lanes, and no sound device is opened. Add [[channel]] to default.toml and restart");
    } else {
        let names = |outs: &[ovcp::config::OutputSetup]| {
            outs.iter().map(|o| format!("{:?}{}", o.name, if o.muted { " (muted)" } else { "" })).collect::<Vec<_>>().join(" and ")
        };
        let on = |c: &ovcp::config::Channel| format!("{} on {}{}", c.id.get_ref(), names(&c.outputs()), if c.mono { ", mono" } else { "" });
        let mut list: Vec<String> = config.channels.iter().map(on).collect();
        list.extend(config.pfl.iter().map(|p| format!("the headphones on {}", names(p.outputs.get_ref()))));
        eprintln!("channels: {}", list.join("; "));
    }
    // No channels: nothing can play, so no sound device is opened.
    let sound = sound && !core.channels.is_empty();
    let routes = if sound { routes(&config) } else { Vec::new() };
    for (channel, outputs) in config.outputs() {
        let state = |o: &ovcp::config::OutputSetup| ovcp::core::OutputState { network: o.desks, ..ovcp::core::OutputState::new(&o.name, o.muted) };
        core.set_outputs(channel, outputs.iter().map(state).collect());
    }
    // With real sound the songs' positions and ends come from the samples played; fake audio goes by the clock.
    core.audio_timing = sound;
    core.no_sound = !sound;
    // A Spotify song that starts over something else is waited for (#418); without sound only the simulation's that never comes is.
    #[cfg(feature = "spotify")]
    {
        core.slow = if sound { Some(|_| true) } else { Some(spotify::sim_never) };
    }
    core.seed(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64));
    let index = match &config.paths.media {
        Some(root) => {
            if !root.is_dir() {
                eprintln!("the media folder {} is not a folder", root.display());
                std::process::exit(2);
            }
            // What it was when the server last ran; the folder itself is read further down, when the server is there.
            let index = MediaIndex::open(root, config.data().as_deref());
            core.media = index.clips();
            core.missing = index.missing().map(String::from).collect();
            core.reading = Some((0, 0));
            Some(Arc::new(std::sync::Mutex::new(index)))
        }
        None => {
            for (clip, ms, title, style, tempo) in [
                ("goals/rock-the-rink", 95_000, "Rock the Rink", Some("Rock"), Some(142)),
                ("goals/away-horn", 8_000, "Away horn", None, None),
                ("pause/warmup-mix", 240_000, "Warm-up mix", Some("Electronic"), Some(124)),
                ("pause/organ-loop", 60_000, "Organ loop", Some("Organ"), Some(96)),
                ("sfx/make-some-noise", 4_000, "Make some noise", None, None),
            ] {
                core.media.insert(
                    clip.into(),
                    ClipInfo { length: ms, title: Some(title.into()), style: style.map(String::from), tempo, ..Default::default() },
                );
            }
            eprintln!("{} demo clips", core.media.len());
            None
        }
    };
    if let Some(dir) = web.as_ref().filter(|d| !d.join("index.html").is_file()) {
        eprintln!("--web: no index.html in {}", dir.display());
        std::process::exit(2);
    }
    let data = config.data().unwrap_or_else(|| PathBuf::from("."));
    let (store, loaded) = ovcp::disk::DiskStore::open(&data).unwrap_or_else(|e| {
        eprintln!("--data {}: {e}", data.display());
        std::process::exit(2)
    });
    // on a box what goes over somebody else's network is encrypted (#664)
    let secure = std::env::var("OVDJ_SECURE").ok().map(|v| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let open = |setup: Setup| Ok((setup.clone(), Identity::open(&data, &ovcp::server::host_names(), setup.plain, now)?));
        // never on without it: what was to be encrypted would go in plain text
        v.parse().and_then(open).unwrap_or_else(|e: String| {
            eprintln!("OVDJ_SECURE: {e}");
            std::process::exit(2)
        })
    });
    let pairing = ovcp::pair::Pairing::new(Box::new(|b: &mut [u8]| getrandom::fill(b).expect("random bytes from the system")));
    // the tests cannot wait for hours: for how many seconds a box lets a device in, and after how many away it is forgotten
    let lease = std::env::var("OVDJ_LEASE").ok().and_then(|v| v.split_once(',').and_then(|(l, a)| Some((l.parse().ok()?, a.parse().ok()?))));
    let pairing = if let Some((lease, away)) = lease { pairing.lent_for(lease, away) } else { pairing };
    let mut hub = Hub::new(core, ovcp::automation::Automation::boxed()).with_pairing(if secure.is_some() { pairing.by_way() } else { pairing });
    hub = hub.born(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    // The computer's own clock each time, as a kit without a network may be given the right time late.
    let (started, up) = (std::time::Instant::now(), up_ms().unwrap_or(0));
    hub = hub.with_clock(Box::new(move |_| {
        let t = chrono::Local::now();
        let up = up_ms().unwrap_or(up + started.elapsed().as_millis() as u64);
        ovcp::playlog::Stamp {
            ms: t.timestamp_millis().max(0) as u64,
            up,
            sure: clock_is_right(),
            text: t.format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
        }
    }));
    hub = hub.with_store(Box::new(store));
    hub.setup_file = config_file.map(|f| f.display().to_string());
    hub.epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    hub.scripts_folder = scripts_dir.as_ref().map(|d| d.display().to_string());
    // before the state, whose automation needs them
    let scripts = scripts_dir.as_deref().map(ovcp::disk::read_scripts).unwrap_or_default();
    if !scripts.is_empty() {
        eprintln!("{} automation scripts from {}", scripts.len(), scripts_dir.as_deref().unwrap_or(std::path::Path::new("")).display());
        hub.scripts(&scripts, 0);
    }
    // A damaged state does not stop the server: it starts from the backup, or with no lanes, and says so. A saved
    // state's lanes win: only a new state starts with none.
    let mut restored = ovcp::state::apply_pfl(&mut hub.core, None);
    // The adapters as at the first start; a saved state says otherwise.
    (hub.game.gametime, hub.game.matchdata) = adapters;
    hub.game.start_on(site);
    hub.game.board = config.gametime.gpio.as_ref().map(|_| Default::default());
    // So does the game: after a restart it is the one chosen since, or none (#866). On the command line it always counts.
    if let (ovdj_store::Loaded::Missing | ovdj_store::Loaded::Broken(_), None, Some(g)) = (&loaded, &game, config.game()) {
        follow_game(&mut hub, &g);
    }
    match loaded {
        ovdj_store::Loaded::Ok(st) => {
            eprintln!("state from {}", data.join(ovcp::disk::STATE_FILE).display());
            restored = hub.restore(st);
        }
        ovdj_store::Loaded::Recovered(st, why) => {
            restored = hub.restore(st);
            hub.warn(ovdj_names::msg!("state.recovered", why = why));
        }
        ovdj_store::Loaded::Broken(why) => {
            hub.warn(ovdj_names::msg!("state.started_empty", why = why));
        }
        ovdj_store::Loaded::Missing => {}
    }
    hub.game.poller = cfg!(feature = "ovr");
    eprintln!(
        "game time: {}; match data: {}",
        match hub.game.gametime {
            None => "no adapter, by hand",
            Some(ovcp::game::TimeAdapter::Gpio) => "the scoreboard",
            Some(_) => hub.game.source.title(),
        },
        hub.game.matchdata.map_or("no adapter", |s| s.title())
    );
    hub.game.lists = cfg!(feature = "ovr");
    if !sound {
        for (channel, outputs) in config.outputs() {
            for n in 1..=outputs.len().max(1) {
                hub.output_of(channel, n, "off", None, None, 0);
            }
        }
    }
    // the tests cannot wait for hours: seconds without a Spotify song, and without its device
    if let Some((idle, away)) =
        std::env::var("OVDJ_SPOTIFY_LOAN").ok().and_then(|v| v.split_once(',').map(|(i, a)| (i.parse::<u64>(), a.parse::<u64>())))
        && let (Ok(idle), Ok(away)) = (idle, away)
    {
        hub = hub.with_loan(idle * 1000, away * 1000);
    }
    if let Some(g) = game {
        follow_game(&mut hub, &g);
    }

    let locate: Box<dyn Locate> = match &index {
        Some(ix) => Box::new(ix.clone()),
        None => Box::new(ovcp::sound::Folder(".".into())),
    };
    if (sp.sim || sp.client_id.is_some() || sp.window) && !cfg!(feature = "spotify") {
        eprintln!("--spotify-…: this ovdj-engine is built without the `spotify` feature");
        std::process::exit(2);
    }
    let player = start_spotify(&sp, config.data(), &ws);
    // The headphones' mix goes to the desks that ask for it, over the network (#90), and a desk's voice comes from it (#158).
    let desks: DesksRef = sound.then(Default::default);
    let (audio, reports) = if sound {
        start_sound(locate, sp_ref(&player), routes, desks.clone(), config.sound.buffer.as_ref().map(|b| *b.get_ref()))
    } else {
        (Arc::new(|a: &ovcp::core::Audio| eprintln!("audio: {a:?}")) as AudioOut, None)
    };
    for a in &hub.for_the_edge(restored) {
        audio(a);
    }
    if config.ovcp.open_network.is_some() {
        eprintln!("open_network under [ovcp] does nothing any more: every device pairs with a PIN (#589)");
    }
    let shared = Shared::new(hub, audio);
    let net = Net::new(shared.clone()).with_origins(config.ovcp.origins.clone());
    #[cfg(feature = "sound")]
    let net = match desks {
        Some((d, m)) => net.with_desks(d, m),
        None => net,
    };
    {
        let net = net.clone();
        ovcp::vitals::attach(&shared, data.clone(), move || net.reached());
    }
    #[cfg(unix)]
    ovcp::kit::attach(&shared, ovcp::kit::socket()).await;
    ovcp::awake::attach(&shared);
    #[cfg_attr(not(feature = "sound"), allow(unused_variables))]
    let (changed, changed_rx) = std::sync::mpsc::channel::<()>();
    #[cfg(feature = "sound")]
    if let Some(ix) = &index {
        ovcp::wave::attach(&shared, ix.clone());
        // How loud each file is, measured in the background; what it says goes to the hub.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let s = shared.clone();
        tokio::spawn(async move {
            while let Some((n, of)) = rx.recv().await {
                s.act(|hub, now| hub.measured(n, of, now)).await;
            }
        });
        let (beats, mut heard) = tokio::sync::mpsc::unbounded_channel::<(String, Option<u32>, Option<_>)>();
        let s = shared.clone();
        tokio::spawn(async move {
            while let Some((clip, tempo, beats)) = heard.recv().await {
                s.act(|hub, now| {
                    if let Some(b) = beats {
                        hub.beats(&clip, b);
                    }
                    match tempo {
                        Some(t) => hub.tempo(&clip, t, now),
                        None => hub.tick(now),
                    }
                })
                .await;
            }
        });
        ovcp::loudness::spawn(
            ix.clone(),
            changed_rx,
            move |n, of| {
                let _ = tx.send((n, of));
            },
            move |clip, tempo, at| {
                let _ = beats.send((clip.into(), tempo, at));
            },
        );
    }
    if let Some(dir) = scripts_dir {
        watch_scripts(shared.clone(), dir, scripts);
    }
    let spotify = sp_ref(&player);
    let more = spotify_edge(&shared, player);
    // The watcher lasts as long as the server; what it sees goes to the hub.
    let (read, is_read) = tokio::sync::oneshot::channel();
    let _watch = index.map(|ix| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let (s, seen, mut read) = (shared.clone(), ix.clone(), Some(read));
        tokio::spawn(async move {
            let say =
                |c: &ovcp::core::MediaChange| eprintln!("media: {} added, {} removed, {} renamed", c.added.len(), c.removed.len(), c.renamed.len());
            while let Some(news) = rx.recv().await {
                match news {
                    News::Reading(n, of) => s.act(|hub, now| hub.reading(n, of, now)).await,
                    News::Read(change) => {
                        s.act(|hub, now| hub.media_read(&change, now)).await;
                        {
                            let ix = seen.lock().unwrap_or_else(|p| p.into_inner());
                            eprintln!(
                                "media: {} clips in {} ({} files read, the rest from the cache)",
                                ix.clips().len(),
                                ix.root().display(),
                                ix.reads
                            );
                        }
                        if let Some(read) = read.take() {
                            let _ = read.send(());
                        }
                    }
                    News::Changed(change) => {
                        say(&change);
                        s.act(|hub, now| hub.media(&change, now)).await;
                    }
                }
            }
        });
        media::watch(ix, move |news| {
            let files = !matches!(news, News::Reading(..));
            let _ = tx.send(news);
            if files {
                let _ = changed.send(());
            }
        })
        .map_err(|e| eprintln!("media: not watching the folder: {e}; restart to see new files"))
    });
    if cfg!(feature = "ovr") {
        follow(shared.clone(), &config);
    } else if ovr || adapters.0.and_then(ovcp::game::TimeAdapter::source).is_some() || adapters.1.is_some() {
        eprintln!("--ovr, and a site under [gametime] or [matchdata]: this ovdj-engine is built without the `ovr` feature");
        std::process::exit(2)
    }
    if let Some(input) = &config.gametime.gpio {
        tokio::spawn(ovcp::scoreboard::run(shared.clone(), wired(input)));
    }
    if let Some(mut rx) = reports {
        let s = shared.clone();
        tokio::spawn(async move {
            while let Some(r) = rx.recv().await {
                on_report(&s, r).await;
            }
        });
    }
    // As a rule the folder is read at once, and screens find all there. A big one that is new, or on a slow disk, is read while
    // they are connected: `READING` says how far it is.
    let _ = tokio::time::timeout(READ_FIRST, is_read).await;
    let tcp = TcpListener::bind(&listen).await?;
    let wsl = TcpListener::bind(&ws).await?;
    // as they are, and not as they were asked for: port 0 is one that the system chooses (#1079)
    let (listen, ws) = (tcp.local_addr()?, wsl.local_addr()?);
    let (mut net, mut doors) = (net, None);
    if let Some((setup, identity)) = secure {
        // the music does not wait for them, and plain text is taken nowhere else without them either
        match (TcpListener::bind(setup.tcp).await, TcpListener::bind(setup.web).await) {
            (Ok(tcp), Ok(web)) => {
                eprintln!("encrypted on {} (TCP) and https://{}; the key is {}", setup.tcp, setup.web, identity.key);
                doors = Some((tcp, web));
            }
            (t, w) => {
                let why = t.err().or(w.err()).expect("one of them");
                eprintln!("nothing is encrypted, and other networks are shut out: {} or {} cannot be had: {why}", setup.tcp, setup.web);
            }
        }
        net = net.with_secure(identity, setup.plain);
    }
    // only now, as a server that finds its ports taken never ran
    let _mark = notices(&config.notice, &shared, &data);
    eprintln!(
        "{} on {listen} (TCP) and ws://{ws}/ovcp; {}",
        ovdj_names::PROTOCOL,
        if sound { "sound on the channels' outputs" } else { "the audio is fake" }
    );
    if [&tcp, &wsl].iter().any(|l| l.local_addr().is_ok_and(|a| !a.ip().is_loopback())) {
        eprintln!(
            "other devices must pair: they ask for the PIN {} (paired devices are in {})",
            if ovcp::server::pin_in_log() { "shown below" } else { "that this computer and the paired devices show, and this log does not" },
            data.join(ovcp::disk::SCREENS_FILE).display()
        );
    }
    if let Some(dir) = &web {
        eprintln!("the files in {} on http://{ws}/", dir.display());
    }
    serve_mcp(&config.mcp, &net, &data).await;
    let r = tokio::select! {
        r = serve_secure(net, tcp, wsl, doors, web, more) => r,
        _ = told_to_stop() => Ok(()),
        _ = stdin_closed(), if with_stdin => Ok(()),
    };
    shared
        .act(|hub, _| {
            hub.flush();
            Out::default()
        })
        .await;
    #[cfg(feature = "notice")]
    if let Some(m) = _mark {
        m.stopped();
    }
    // The Spotify player's browser and its tap go with the server.
    shutdown(spotify);
    r
}

/// `[notice]` (#404): tells of what goes wrong from here on, and at once when the server did not stop as it should the last time.
#[cfg(feature = "notice")]
fn notices(set: &ovcp::config::Notice, shared: &Shared, data: &std::path::Path) -> Option<ovcp::notice::Mark> {
    let tell = ovcp::notice::start(set.told()?);
    let (mark, crashed) = ovcp::notice::Mark::new(data, std::time::SystemTime::now());
    if crashed {
        tell(ovdj_names::msg!("notice.crash"));
    }
    shared.set_notices(tell);
    eprintln!("notices are sent when something goes wrong");
    Some(mark)
}
#[cfg(not(feature = "notice"))]
fn notices(set: &ovcp::config::Notice, _: &Shared, _: &std::path::Path) -> Option<()> {
    if set.url.is_some() {
        eprintln!("[notice]: this ovdj-engine is built without the `notice` feature");
    }
    None
}

/// Reads the venue's automation scripts again when one changes. Looked at every other second, as the folder may come later, be a
/// network share, or be written by an editor that puts a new file in the old one's place.
fn watch_scripts(shared: Shared, dir: PathBuf, mut known: Vec<(String, String)>) {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(std::time::Duration::from_secs(2));
        loop {
            every.tick().await;
            let d = dir.clone();
            let Ok(now) = tokio::task::spawn_blocking(move || ovcp::disk::read_scripts(&d)).await else { continue };
            if now != known {
                eprintln!("the automation scripts changed: {} in {}", now.len(), dir.display());
                shared.act(|hub, at| hub.scripts(&now, at)).await;
                known = now;
            }
        }
    });
}

/// MCP (#318), when `[mcp]` says so. The music does not depend on it: where it cannot listen, the server goes on without it.
#[cfg_attr(not(feature = "mcp"), allow(unused_variables))]
async fn serve_mcp(set: &ovcp::config::Mcp, net: &Net, data: &std::path::Path) {
    if !set.enabled {
        return;
    }
    #[cfg(not(feature = "mcp"))]
    eprintln!("[mcp]: this ovdj-engine is built without the `mcp` feature");
    #[cfg(feature = "mcp")]
    match TcpListener::bind((set.address.as_str(), set.port)).await {
        Ok(at) => {
            let files = ovcp::mcp::folder(set.gametypes.as_deref(), data);
            let shown = at.local_addr().map_or_else(|_| format!("{}:{}", set.address, set.port), |a| a.to_string());
            eprintln!("MCP on http://{shown}/mcp, for planning; the game types are in {}", files.display());
            let s = net.clone();
            tokio::spawn(ovcp::mcp::serve(s, at, files));
        }
        Err(e) => eprintln!("mcp: cannot listen on {}:{}: {e}", set.address, set.port),
    }
}

/// Whoever started the server let go of its input, or is gone. On a thread of its own, as a read cannot be taken back.
async fn stdin_closed() {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        let _ = tx.send(());
    });
    let _ = rx.await;
}

/// Ctrl-C, or the system's word to stop (`systemctl stop`, a shutdown): the state is written and the player's browser goes.
async fn told_to_stop() {
    #[cfg(unix)]
    if let Ok(mut term) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
        return;
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(feature = "spotify")]
type SpRef = Option<Arc<spotify::Spotify>>;
#[cfg(not(feature = "spotify"))]
type SpRef = Option<()>;

#[cfg(feature = "spotify")]
fn sp_ref(p: &Player) -> SpRef {
    p.as_ref().map(|(sp, _)| sp.clone())
}
#[cfg(not(feature = "spotify"))]
fn sp_ref(_p: &Player) -> SpRef {
    None
}

#[cfg(feature = "spotify")]
fn shutdown(sp: SpRef) {
    if let Some(sp) = sp {
        sp.shutdown();
    }
}
#[cfg(not(feature = "spotify"))]
fn shutdown(_sp: SpRef) {}

#[cfg(feature = "spotify")]
type Player = Option<(Arc<spotify::Spotify>, tokio::sync::mpsc::UnboundedReceiver<spotify::Failure>)>;
#[cfg(not(feature = "spotify"))]
type Player = Option<()>;

/// Spotify, logged in with the login kept from last time. Its player page is served on the WebSocket's port.
#[cfg(feature = "spotify")]
fn start_spotify(o: &Sp, data: Option<PathBuf>, ws: &str) -> Player {
    let dir = data.unwrap_or_else(|| ".".into()).join("spotify");
    if let Some(id) = &o.client_id {
        if let Err(e) = spotify::save_client_id(&dir, id) {
            eprintln!("cannot write {}: {e}", dir.display());
            std::process::exit(2);
        }
    }
    // The player's browser runs on this computer: it reaches the server on the loopback address, of the same kind.
    let addr: std::net::SocketAddr = ws.parse().unwrap_or_else(|_| exit_help());
    let host = match addr.ip() {
        std::net::IpAddr::V4(ip) if ip.is_unspecified() => std::net::Ipv4Addr::LOCALHOST.into(),
        std::net::IpAddr::V6(ip) if ip.is_unspecified() => std::net::Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    let opts = spotify::Options {
        sim: o.sim,
        lent: on_a_box(),
        client_id: o.client_id.clone().or_else(|| spotify::saved_client_id(&dir)),
        page: Some(format!("http://{}", std::net::SocketAddr::new(host, addr.port()))),
        window: o.window,
        no_player: spotify::no_player(std::env::consts::OS, std::env::consts::ARCH),
        // the tests' stand-in for Google, on any computer
        module: match std::env::var("OVDJ_WIDEVINE_SERVICE") {
            Ok(service) => Some(spotify::widevine::Module { arch: "arm64", service }),
            Err(_) => spotify::widevine::needed(std::env::consts::OS, std::env::consts::ARCH),
        },
    };
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let sp = spotify::Spotify::new(dir, opts, tx);
    sp.start();
    eprintln!("spotify: {}{}", sp.status().state, if o.sim { " (simulated)" } else { "" });
    Some((sp, rx))
}

/// A portable box, which is lent out (#733).
#[cfg(feature = "spotify")]
fn on_a_box() -> bool {
    #[cfg(unix)]
    return ovcp::kit::socket().exists();
    #[cfg(not(unix))]
    false
}

#[cfg(not(feature = "spotify"))]
fn start_spotify(_o: &Sp, _data: Option<PathBuf>, _ws: &str) -> Player {
    None
}

#[cfg(feature = "spotify")]
fn spotify_edge(s: &Shared, p: Player) -> axum::Router {
    let Some((sp, fails)) = p else { return axum::Router::new() };
    ovcp::spotify_edge::start(s, sp.clone(), fails);
    ovcp::spotify_edge::routes(sp)
}

#[cfg(not(feature = "spotify"))]
fn spotify_edge(_s: &Shared, _p: Player) -> axum::Router {
    axum::Router::new()
}

#[cfg(feature = "sound")]
type Reports = Option<tokio::sync::mpsc::UnboundedReceiver<ovcp::sound::Report>>;
#[cfg(not(feature = "sound"))]
type Reports = Option<tokio::sync::mpsc::UnboundedReceiver<()>>;

/// The desks that listen over the network.
#[cfg(feature = "sound")]
type DesksRef = Option<(Arc<ovcp::desks::Desks>, Arc<ovcp::mic::Mic>)>;
#[cfg(not(feature = "sound"))]
type DesksRef = Option<()>;

/// The sound thread; what it reports comes back on the channel.
#[cfg(feature = "sound")]
fn start_sound(
    locate: Box<dyn Locate>,
    player: SpRef,
    routes: Vec<ovcp::speakers::Route>,
    desks: DesksRef,
    buffer: Option<u32>,
) -> (AudioOut, Reports) {
    use ovcp::sound::spawn;
    use ovcp::speakers::{Cpal, Speakers};
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let speakers = move || {
        let s = Speakers::new(Cpal::new().with_buffer(buffer), &routes).with_buffer(buffer);
        let s = match desks {
            Some((d, m)) => s.with_desks(d).with_mic(m),
            None => s,
        };
        #[cfg(feature = "spotify")]
        let s = match player {
            Some(sp) => s.with_spotify(sp),
            None => s,
        };
        #[cfg(not(feature = "spotify"))]
        let _ = player;
        s
    };
    let h = spawn(speakers, locate, move |r| {
        let _ = tx.send(r);
    });
    (
        Arc::new(move |a: &ovcp::core::Audio| {
            eprintln!("audio: {a:?}");
            h.send(a.clone())
        }),
        Some(rx),
    )
}

#[cfg(not(feature = "sound"))]
fn start_sound(_locate: Box<dyn Locate>, _player: SpRef, _routes: Vec<()>, _desks: DesksRef, _buffer: Option<u32>) -> (AudioOut, Reports) {
    unreachable!("checked in main")
}

/// Each channel's outputs as devices to open: a name in `default.toml` that is no output (and does not look like
/// one that is unplugged now) stops the server, listing the outputs found.
#[cfg(feature = "sound")]
fn routes(config: &Config) -> Vec<ovcp::speakers::Route> {
    use ovcp::speakers::{Backend, Cpal, Route};
    let mut cpal = Cpal::new();
    let found = cpal.list().unwrap_or_else(|e| {
        eprintln!("sound: cannot list the outputs: {e}");
        Vec::new()
    });
    let mut routes = Vec::new();
    for (channel, setup) in config.outputs() {
        let who = if channel == ovcp::line::PFL { "[pfl]".to_string() } else { format!("channel {channel}") };
        let mut outputs = Vec::new();
        for o in setup {
            match if o.desks { Ok(ovcp::speakers::DESKS.into()) } else { ovcp::sound::resolve(&o.name, &found) } {
                Ok(id) => outputs.push((id, o.muted)),
                Err(e) => {
                    eprintln!("the setup: {who}: {e}");
                    // not WRONG_SETUP: a loudspeaker that is not there yet, at the start of the computer, has no name either
                    std::process::exit(2);
                }
            }
        }
        let mono = config.channels.iter().any(|c| *c.id.get_ref() == channel && c.mono);
        routes.push(Route { channel, outputs, mono });
    }
    // the same device by two names: the arena would hear what is listened to
    if let Some(h) = routes.iter().find(|r| r.channel == ovcp::line::PFL) {
        if let Some((id, _)) =
            h.outputs.iter().find(|(id, _)| routes.iter().any(|r| r.channel != h.channel && r.outputs.iter().any(|(o, _)| o == id)))
        {
            let line = config.pfl.as_ref().map_or(0, |p| p.line);
            eprintln!("the setup: line {line}, [pfl]: the headphones need an output of their own: {id} is the arena's too");
            std::process::exit(WRONG_SETUP);
        }
    }
    routes
}

#[cfg(not(feature = "sound"))]
fn routes(_config: &Config) -> Vec<()> {
    Vec::new()
}

#[cfg(feature = "sound")]
fn list_outputs() -> ! {
    match ovcp::speakers::list_outputs() {
        Ok(s) => {
            print!("{s}");
            std::process::exit(0)
        }
        Err(e) => {
            eprintln!("cannot list the sound outputs: {e}");
            std::process::exit(1)
        }
    }
}

#[cfg(not(feature = "sound"))]
fn list_outputs() -> ! {
    eprintln!("--list-outputs: this ovdj-engine is built without the `sound` feature");
    std::process::exit(2)
}

#[cfg(feature = "sound")]
async fn on_report(s: &Shared, r: ovcp::sound::Report) {
    use ovcp::sound::Report;
    match r {
        Report::Failed { lane, take, error } => {
            eprintln!("sound: {lane}: {error}");
            s.act(|hub, now| hub.failed_take(lane, take, now)).await;
        }
        Report::Waits { lane, take } => s.act(|hub, now| hub.waits_take(lane, take, now)).await,
        Report::Stalled { lane, take } => {
            eprintln!("sound: {lane}: {}", ovcp::sound::NO_ANSWER);
            s.act(|hub, now| hub.stalled_take(lane, take, now)).await;
        }
        Report::Sounds { lane, clip } => s.act(|hub, now| hub.sounds(lane, &clip, now)).await,
        Report::NoSound { lane, clip, error } => {
            eprintln!("sound: {lane}: {clip} {error}");
            s.act(|hub, now| hub.no_sound_of(lane, &clip, now)).await
        }
        Report::Position { lane, take, ms, length } => s.act(|hub, now| hub.position(lane, take, ms, length, now)).await,
        Report::Switched { lane, take } => s.act(|hub, now| hub.switched(lane, take, now)).await,
        Report::Spectrum { channel, hearing } => s.act(|hub, _| hub.spectrum(channel, hearing)).await,
        Report::NoNext { lane, take } => s.act(|hub, now| hub.no_ahead(lane, take, now)).await,
        Report::Ended { lane, take } => s.act(|hub, now| hub.ended(lane, take, now)).await,
        Report::Dropouts { channel, output, n } => {
            eprintln!("sound: channel {channel} output {output} had a gap: the computer was late with the next samples");
            s.act(|hub, _| hub.dropouts(channel, output, n)).await
        }
        Report::Output { channel, output, health: h } => {
            eprintln!(
                "sound: channel {channel} output {output} ({}) {}{}",
                h.name.as_deref().unwrap_or("?"),
                h.output.as_str(),
                h.error.as_deref().map(|e| format!(" ({e})")).unwrap_or_default()
            );
            s.act(|hub, now| hub.output_of(channel, output, h.output.as_str(), h.error.clone(), h.name.as_deref(), now)).await;
        }
    }
}

#[cfg(not(feature = "sound"))]
async fn on_report(_s: &Shared, _r: ()) {}

/// The game feed's fetcher: it reads the game chosen while its site feeds the game time or the match data.
#[cfg(feature = "ovr")]
fn follow(s: Shared, c: &ovcp::config::Config) {
    let lists = ovcp::feed_fetch::Lists { district: c.ovr.district, profixio: c.profixio.clone(), genius: c.genius.clone() };
    ovcp::feed_fetch::attach(&s, lists.clone());
    tokio::spawn(ovcp::feed_fetch::run(s, lists));
    eprintln!(
        "OVR, Profixio, Genius Sports: the game chosen is read every {} s while its site feeds the game time or the match data",
        ovcp::feed_fetch::POLL.as_secs()
    );
}

#[cfg(not(feature = "ovr"))]
fn follow(_: Shared, _: &ovcp::config::Config) {}

/// `[gametime.gpio]` as the edge that reads it wants it.
fn wired(c: &ovcp::config::Gpio) -> ovcp::scoreboard::Input {
    use ovcp::scoreboard::{Input, Source};
    let source = match &c.file {
        Some(f) => Source::File(f.clone()),
        None => Source::Pin { gpio: c.pin, low: c.running == ovcp::config::Level::Low },
    };
    Input { source, debounce: std::time::Duration::from_millis(c.debounce.into()) }
}

/// `default.toml` is wrong (`EX_CONFIG` of sysexits.h): to start again changes nothing, so `ovdj-engine.service` does not (#451).
/// Every other fault may be over at the next try, and the engine is to come back in a game.
const WRONG_SETUP: i32 = 78;

/// The game to follow, as `--game` or `default.toml` says.
fn follow_game(hub: &mut Hub, game: &str) {
    let Ok(Command::Match(op @ MatchOp::Game(_))) = ovcp::line::parse(&format!("MATCH GAME {game}")).cmd else { exit_help() };
    hub.game.apply(&op).expect("a game id");
}

fn exit_help() -> ! {
    eprintln!("{}", HELP.replace("%PROTOCOL%", ovdj_names::PROTOCOL));
    std::process::exit(2)
}
