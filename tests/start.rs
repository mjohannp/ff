//! Startfehler des fertigen Programms (R-4, R-6 und R-7).

use std::{
    fs::{self, Permissions},
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Stdio},
};

/// Startet `ff` ohne Terminal und liefert Exit-Code und Fehlerausgabe.
fn start(directory: &Path, arguments: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ff"))
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.stdout.is_empty());
    (
        output.status.code(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn rejects_parameters() {
    let root = tempfile::tempdir().unwrap();
    let (code, error) = start(root.path(), &["--dry-run"]);
    assert_eq!(code, Some(2));
    assert!(error.contains("--dry-run"));
}

#[test]
fn needs_a_terminal() {
    let root = tempfile::tempdir().unwrap();
    let (code, error) = start(root.path(), &[]);
    assert_eq!(code, Some(1));
    assert_eq!(error, "ff braucht ein Terminal\n");
}

#[test]
fn names_an_unreadable_start_directory() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("gesperrt");
    fs::create_dir(&directory).unwrap();
    // Ohne Leserecht, der Wechsel hinein bleibt erlaubt.
    fs::set_permissions(&directory, Permissions::from_mode(0o300)).unwrap();
    let (code, error) = start(&directory, &[]);
    assert_eq!(code, Some(1));
    assert!(error.contains("gesperrt: Permission denied"), "{error}");
}
