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
    ] {
        let (code, said) = starts_with(setup);
        assert_eq!(code, Some(78), "{setup}: {said}");
        assert!(said.contains(why) && !said.contains("secret"), "{setup}: {said}");
    }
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
    let came = (0..200).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        std::net::TcpStream::connect(("127.0.0.1", port)).ok()
    });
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

/// Requirements: RP-44. The game that `default.toml` names is for the first start: later it is the one that was chosen, or none (#866).
#[cfg(unix)]
#[test]
fn after_a_restart_the_game_chosen_is_followed_and_not_the_files() {
    use std::io::{BufRead, BufReader, Write};
    let dir = tempfile::tempdir().unwrap();
    let setup = dir.path().join("default.toml");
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
        let mut engine = c.args(args).stderr(std::process::Stdio::null()).spawn().unwrap();
        let came = (0..200).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(50));
            std::net::TcpStream::connect(("127.0.0.1", port)).ok()
        });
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
