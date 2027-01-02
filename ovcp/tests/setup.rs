//! The program and its setup file: how it stops when that is wrong, which `ovdj-engine.service` goes by.

use std::path::Path;
use std::process::Command;

/// The program's exit code and what it wrote last, with this `default.toml`.
fn starts_with(setup: &str) -> (Option<i32>, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("default.toml");
    std::fs::write(&file, setup).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_ovdj-engine"));
    let out = c.arg("--config").arg(&file).arg("--data").arg(dir.path().join("data")).output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr).trim_end().to_string();
    (out.status.code(), said)
}

/// Requirements: RP-190.
#[test]
fn a_wrong_setup_file_has_an_exit_code_of_its_own_that_the_service_does_not_try_again() {
    for (setup, why) in [
        ("[[channel]]\nid = 1\noutputt = \"default\"\n", "outputt"),
        ("[sound]\nbuffer = 10\n", "64 to 8192"),
        ("[ovcp]\naddress = \"arena\"\n", "0.0.0.0"),
        ("no toml", "the setup: "),
        // found at the start, and not when the first notice is sent (#862)
        ("[notice]\nurl = \"https://ntfy.sh:port/secret\"\n", "line 2, key `url`"),
        ("[notice]\nurl = \"https://ntfy .sh/secret\"\n", "line 2, key `url`"),
        // what cannot be read is not shown as it is written: the address is a secret (#868)
        ("[notice]\nurl = \"https://ntfy.sh/secret\n", "line 2, key `url`: "),
        ("[notice]\nurl = https://ntfy.sh/secret\n", "line 2, key `url`: "),
        ("[notice]\nurl \"https://ntfy.sh/secret\"\n", "line 2: "),
        ("[notice]\n\"https://ntfy.sh/secret\" = 1\n", "line 2: "),
        ("[notice]\nurl = [\"https://ntfy.sh/secret\"]\n", "line 2, key `url`: "),
        ("[ovcp]\ntcp_port = \"https://ntfy.sh/secret\"\n", "line 2, key `tcp_port`: "),
        ("[notice]\nurl = \"\"\"https://ntfy.sh/secret\n\n", "the setup: "),
        // nor without its https://, or in the place of another value
        ("[notice]\nurl \"ntfy.sh/secret?a=b\"\n", "line 2: "),
        ("[notice]\n\"ntfy.sh/secret\" = 1\n", "line 2: "),
        ("[ovcp]\naddress = \"ntfy.sh/secret\"\n", "line 2, key `address`"),
        ("[profixio]\norganisation = \"ntfy.sh/secret\"\n", "line 2, key `organisation`"),
        ("[paths]\n\n[rcp]\naddress = \"arena\"\n", "line 4, key `address`"),
        ("[[channel]]\nid = 1\noutputs = [{ network = \"user:secret@x\" }]\n", "line 3, key `outputs`: "),
        // nor when it looks like no address at all (#1003)
        ("[ovcp]\ntcp_port = \"user:secret@ntfy.example\"\n", "line 2, key `tcp_port`: invalid type, expected u16"),
        ("[ovcp]\ntcp_port = \"secret, expected much\"\n", "line 2, key `tcp_port`: invalid type, expected u16"),
        ("[notice]\nlanguage = \"secret\"\n", "line 2, key `language`: unknown variant, expected"),
        ("[ovcp]\ntcp_port = 70000\n", "line 2, key `tcp_port`: invalid value, expected u16"),
        ("[ovr]\ngame = \"ntfy.sh/secret\"\n", "line 2, key `game`"),
        // a game is a number (#867)
        ("[paths]\n\n[ovr]\ngame = \"1195846 x\"\n", "line 4, key `game`: "),
        ("[profixio]\ngame = \"\"\n", "line 2, key `game`"),
        ("[genius]\ngame = \"12;OFF\"\n", "line 2, key `game`"),
    ] {
        let (code, said) = starts_with(setup);
        assert_eq!(code, Some(78), "{setup}: {said}");
        assert!(said.contains(why) && !said.contains("secret"), "{setup}: {said}");
    }
    // a blank around the game's number does no harm, as it did none before: the next fault is told
    let (_, said) = starts_with("[ovr]\ngame = \" 1195846 \"\n[profixio]\norganisation = \"\"\n");
    assert!(said.contains("organisation") && !said.contains("`game`"), "{said}");
    // what may be right at the next try is another fault
    let (code, said) = starts_with("[paths]\nmedia = \"/not/there/yet\"\n");
    assert_eq!(code, Some(2), "{said}");
    let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging");
    for f in ["ovdj-engine.service", "laptop-install.sh"] {
        let unit = std::fs::read_to_string(packaging.join(f)).unwrap();
        for l in ["Restart=on-failure", "RestartSec=2", "RestartPreventExitStatus=78"] {
            assert!(unit.lines().any(|x| x == l), "{f}: {l}");
        }
    }
}

/// Until Engine itself says in its log that it listens on `port`. To connect until somebody answers is not enough: another test can
/// have the port for a moment, as can a program that one starts just then, which inherits what is open until it runs (#1063).
fn listens(log: &std::path::Path, port: u16) -> bool {
    (0..400).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::fs::read_to_string(log).unwrap().contains(&format!(":{port} (TCP)"))
    })
}

/// Wrong PINs, one after the other, are a few lines in the log and not one each: they would push out what is said of the game (#802).
/// Requirements: RP-236.
#[test]
fn whoever_guesses_pins_does_not_fill_the_log() {
    use std::io::{BufRead, BufReader, Write};
    let dir = tempfile::tempdir().unwrap();
    let (setup, log) = (dir.path().join("default.toml"), dir.path().join("log"));
    std::fs::write(&setup, "").unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut c = Command::new(env!("CARGO_BIN_EXE_ovdj-engine"));
    c.arg("--config").arg(&setup).arg("--data").arg(dir.path().join("data")).args(["--ws", "127.0.0.1:0", "--listen", &format!("127.0.0.1:{port}")]);
    let mut engine = c.stderr(std::fs::File::create(&log).unwrap()).spawn().unwrap();
    let came = listens(&log, port).then(|| std::net::TcpStream::connect(("127.0.0.1", port)).unwrap());
    let answers = came.map(|mut sock| {
        let mut said = BufReader::new(sock.try_clone().unwrap()).lines();
        let mut guess = |pin: &str| {
            sock.write_all(format!("PAIR {pin} x\r\n").as_bytes()).unwrap();
            said.next().unwrap().unwrap()
        };
        (0..300).map(|i| guess(["12345x", "0000000000000000"][i % 2])).filter(|a| a.starts_with("403") || a.starts_with("503")).count()
    });
    let _ = (engine.kill(), engine.wait());
    let log = std::fs::read_to_string(&log).unwrap();
    assert_eq!(answers, Some(300), "each is answered: {log}");
    assert_eq!(log.lines().filter(|l| l.contains("pairing refused")).count(), 5, "{log}");
}

/// The log says how each connection ended: one that the device closed, one that broke, one that Engine closed, over TCP and WebSocket.
/// Requirements: RP-246.
#[test]
fn the_log_says_why_each_connection_ended() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    let dir = tempfile::tempdir().unwrap();
    let (setup, log) = (dir.path().join("default.toml"), dir.path().join("log"));
    std::fs::write(&setup, "").unwrap();
    let free = || std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (tcp, ws) = (free(), free());
    let mut c = Command::new(env!("CARGO_BIN_EXE_ovdj-engine"));
    c.arg("--config").arg(&setup).arg("--data").arg(dir.path().join("data")).args([
        "--ws",
        &format!("127.0.0.1:{ws}"),
        "--listen",
        &format!("127.0.0.1:{tcp}"),
    ]);
    let mut engine = c.stderr(std::fs::File::create(&log).unwrap()).spawn().unwrap();
    let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    // each one comes when the one before it has gone, so the numbers are known: #1, #2 …
    let ended = |n: u32| {
        (0..400).find_map(|_| {
            wait(50);
            let log = std::fs::read_to_string(&log).unwrap();
            log.lines().find_map(|l| l.strip_prefix(&format!("#{n} disconnected: ")).map(String::from))
        })
    };
    let come = |port: u16| TcpStream::connect(("127.0.0.1", port)).unwrap();
    let web = || {
        let mut sock = come(ws);
        let ask = format!(
            "GET /ovcp HTTP/1.1\r\nHost: 127.0.0.1:{ws}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        sock.write_all(ask.as_bytes()).unwrap();
        let mut line = String::new();
        BufReader::new(sock.try_clone().unwrap()).read_line(&mut line).unwrap();
        assert!(line.contains(" 101 "), "{line}");
        sock
    };
    if !listens(&log, tcp) {
        let _ = (engine.kill(), engine.wait());
        panic!("it starts: {}", std::fs::read_to_string(&log).unwrap());
    }
    let mut told = Vec::new();
    let mut sock = come(tcp);
    sock.write_all(b"PING\r\n").unwrap();
    let _ = sock.read(&mut [0; 64]);
    drop(sock);
    told.push(ended(1));
    let mut sock = come(tcp);
    sock.write_all(b"BYE\r\n").unwrap();
    told.push(ended(2));
    let mut sock = come(tcp);
    let _ = sock.write_all(&vec![b'x'; 40 << 20]);
    told.push(ended(3));
    // a close frame, masked as a browser's are, and then an end without one
    web().write_all(&[0x88, 0x80, 0, 0, 0, 0]).unwrap();
    told.push(ended(4));
    drop(web());
    told.push(ended(5));
    let (quiet, hushed) = (come(tcp), web());
    told.push(ended(6));
    told.push(ended(7));
    drop((quiet, hushed));
    let _ = (engine.kill(), engine.wait());
    let log = std::fs::read_to_string(&log).unwrap();
    let silent = "closed here, as nothing was heard from it for 15 s";
    let want = [
        "the device closed it",
        "closed here, as it said BYE",
        "closed here, as it sent a line that is too long",
        "the device closed it",
        "the connection broke",
        silent,
        silent,
    ];
    for (n, (said, want)) in told.iter().zip(want).enumerate() {
        assert!(said.as_deref().is_some_and(|s| s.starts_with(want)), "#{}: {said:?}, not {want}: {log}", n + 1);
    }
}

/// Requirements: RP-44. The game that `default.toml` names is for the first start: later it is the one that was chosen, or none (#866).
#[cfg(unix)]
#[test]
fn after_a_restart_the_game_chosen_is_followed_and_not_the_files() {
    use std::io::{BufRead, BufReader, Write};
    let dir = tempfile::tempdir().unwrap();
    let (setup, log) = (dir.path().join("default.toml"), dir.path().join("log"));
    std::fs::write(&setup, "[ovr]\ngame = \"1111111\"\n").unwrap();
    // which game is followed after a start with these, and then the line is sent and Engine stopped
    let run = |args: &[&str], line: &str| {
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut c = Command::new(env!("CARGO_BIN_EXE_ovdj-engine"));
        c.arg("--config").arg(&setup).arg("--data").arg(dir.path().join("data")).args([
            "--ws",
            "127.0.0.1:0",
            "--listen",
            &format!("127.0.0.1:{port}"),
        ]);
        let mut engine = c.args(args).stderr(std::fs::File::create(&log).unwrap()).spawn().unwrap();
        let came = listens(&log, port).then(|| std::net::TcpStream::connect(("127.0.0.1", port)).unwrap());
        let game = came.map(|mut sock| {
            sock.write_all(format!("MATCH INFO\r\n{line}\r\n").as_bytes()).unwrap();
            let said: Vec<String> = BufReader::new(sock.try_clone().unwrap()).lines().take(3).map(Result::unwrap).collect();
            assert!(said[2].starts_with("202"), "{said:?}");
            serde_json::from_str::<serde_json::Value>(&said[1]).unwrap()["game"].as_str().unwrap_or("none").to_string()
        });
        let _ = Command::new("kill").arg(engine.id().to_string()).status();
        let _ = engine.wait();
        game.expect("it starts")
    };
    assert_eq!(run(&[], "MATCH GAME 2222222"), "1111111");
    assert_eq!(run(&[], "MATCH GAME OFF"), "2222222");
    assert_eq!(run(&[], "MATCH GAME OFF"), "none");
    assert_eq!(run(&["--game", "3333333"], "MATCH GAME OFF"), "3333333");
}

/// Requirements: RP-190. An IPv6 address in the file, with Spotify in the program too, which reads it (#867).
#[test]
fn an_ipv6_address_is_one_to_listen_on() {
    use std::io::{BufRead, BufReader, Write};
    if std::net::TcpListener::bind("[::1]:0").is_err() {
        return; // a computer without IPv6
    }
    for address in ["::1", "::"] {
        let free = || std::net::TcpListener::bind("[::]:0").unwrap().local_addr().unwrap().port();
        let (dir, tcp, ws) = (tempfile::tempdir().unwrap(), free(), free());
        let (setup, log) = (dir.path().join("default.toml"), dir.path().join("log"));
        std::fs::write(&setup, format!("[ovcp]\naddress = \"{address}\"\ntcp_port = {tcp}\nws_port = {ws}\n")).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_ovdj-engine"));
        c.arg("--config").arg(&setup).arg("--data").arg(dir.path().join("data")).arg("--spotify-sim");
        let mut engine = c.stderr(std::fs::File::create(&log).unwrap()).spawn().unwrap();
        let answer = listens(&log, tcp).then(|| std::net::TcpStream::connect(("::1", tcp)).ok()).flatten().and_then(|mut sock| {
            sock.write_all(b"PING\r\n").unwrap();
            BufReader::new(sock).lines().next()?.ok()
        });
        let page = std::net::TcpStream::connect(("::1", ws)).is_ok();
        let _ = (engine.kill(), engine.wait());
        assert!(answer.is_some() && page, "{address}: {}", std::fs::read_to_string(&log).unwrap());
    }
}
