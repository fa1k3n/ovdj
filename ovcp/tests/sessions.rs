//! Plays every session file in tests/sessions against the core with a fake clock and fake audio.

#[test]
fn sessions() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions");
    let mut files: Vec<_> =
        std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "ovcp")).collect();
    files.sort();
    assert!(!files.is_empty(), "no session files in {}", dir.display());
    let mut failed = Vec::new();
    for f in &files {
        if let Err(e) = ovcp::script::run_in(&std::fs::read_to_string(f).unwrap(), Some(&dir)) {
            failed.push(format!("{}: {e}", f.file_name().unwrap().to_string_lossy()));
        }
    }
    assert!(failed.is_empty(), "\n{}\n", failed.join("\n\n"));
}
