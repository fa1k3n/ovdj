//! `packaging/ovdj-engine-start`: what the packages' user service starts the engine with.
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// The options the engine gets from a home with these folders, where `xdg-user-dir MUSIC` says `answer` (`None`: it is not there).
fn started(folders: &[&str], answer: Option<&str>, setup: bool) -> String {
    let dir = tempfile::tempdir().unwrap();
    let (home, bin) = (dir.path().join("home"), dir.path().join("bin"));
    for d in folders.iter().map(|f| home.join(f)).chain([bin.clone(), home.join(".config/ovdj")]) {
        std::fs::create_dir_all(d).unwrap();
    }
    if setup {
        std::fs::write(home.join(".config/ovdj/default.toml"), "").unwrap();
    }
    let program = |name: &str, does: &str| {
        let p = bin.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{does}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    program("engine", "echo \"$@\"");
    program("xdg-user-dir", &answer.map_or("exit 127".into(), |a| format!("[ \"$1\" = MUSIC ] && echo \"$HOME{a}\"")));
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/ovdj-engine-start");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let out =
        Command::new("sh").arg(script).env("HOME", &home).env("PATH", path).env("OVDJ", bin.join("engine")).env_remove("XDG_CONFIG_HOME").output();
    let out = String::from_utf8(out.unwrap().stdout).unwrap();
    out.replace(home.to_str().unwrap(), "~")
}

/// Requirements: RP-191.
#[test]
fn the_music_folder_is_found_whatever_the_desktop_calls_it() {
    let media =
        |folders: &[&str], answer| started(folders, answer, false).split_once("--media ").map(|(_, m)| m.split(" --").next().unwrap().to_string());
    let is = |m: &str| Some(m.to_string());
    assert_eq!(media(&["Musik"], Some("/Musik")), is("~/Musik"));
    assert_eq!(media(&["Min musik", "Music"], Some("/Min musik")), is("~/Min musik"), "the one that is set wins, with a space too");
    // the whole home folder is what it says when none is set
    for home in ["", "/", "/."] {
        assert_eq!(media(&["Music"], Some(home)), is("~/Music"));
        assert_eq!(media(&["Musik"], Some(home)), None, "never the whole home folder");
    }
    // the folder that is set is gone; the program is not there
    assert_eq!(media(&["Music"], Some("/Musik")), is("~/Music"));
    assert_eq!(media(&["Music"], None), is("~/Music"));
    assert_eq!(media(&[], None), None);
    // with a setup file, that decides
    assert!(!started(&["Musik"], Some("/Musik"), true).contains("--media"));
}
