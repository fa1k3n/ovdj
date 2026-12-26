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
    ] {
        let (code, said) = starts_with(setup);
        assert_eq!(code, Some(78), "{setup}: {said}");
        assert!(said.contains(why), "{setup}: {said}");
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
