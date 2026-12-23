//! Textdateien im Editor des Benutzers öffnen.

use std::{
    ffi::{OsStr, OsString},
    io,
    path::Path,
    process::Command,
};

const FALLBACK: &str = "vi";

/// Wählt den Befehl aus dem Wert von `$EDITOR`, ohne Eintrag gilt `vi`.
pub fn choose(value: Option<OsString>) -> OsString {
    value
        .filter(|value| !value.to_string_lossy().trim().is_empty())
        .unwrap_or_else(|| FALLBACK.into())
}

/// Öffnet die Datei und wartet auf das Ende des Editors.
pub fn open(editor: &OsStr, file: &Path, directory: &Path) -> io::Result<()> {
    // Die Shell wertet Zusätze und Anführungszeichen im Befehl aus, der Dateiname bleibt unberührt.
    let mut script = editor.to_owned();
    script.push(" \"$@\"");
    let status = Command::new("sh")
        .arg("-c")
        .arg(script)
        .arg("ff")
        .arg(file)
        .current_dir(directory)
        .status()?;
    // Mit diesen Werten meldet die Shell, dass sie den Befehl nicht starten konnte.
    match status.code() {
        Some(126) => Err(io::Error::other("nicht ausführbar")),
        Some(127) => Err(io::Error::other("nicht gefunden")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn falls_back_to_vi() {
        assert_eq!(choose(None), "vi");
        assert_eq!(choose(Some(" ".into())), "vi");
        assert_eq!(choose(Some("code --wait".into())), "code --wait");
    }

    #[test]
    fn passes_arguments_and_unusual_file_names() {
        let root = tempfile::tempdir().unwrap();
        let script = root.path().join("mein editor");
        fs::write(&script, "printf '%s|' \"$@\" > ausgabe\n").unwrap();
        let file = root.path().join("a 'b' $HOME.txt");
        let editor = format!("sh '{}' --wait", script.display());
        open(OsStr::new(&editor), &file, root.path()).unwrap();
        assert_eq!(
            fs::read_to_string(root.path().join("ausgabe")).unwrap(),
            format!("--wait|{}|", file.display())
        );
    }

    #[test]
    fn reports_missing_editor_but_not_its_exit_code() {
        let directory = Path::new("/");
        assert!(open(OsStr::new("ff-gibt-es-nicht"), directory, directory).is_err());
        assert!(open(OsStr::new("false"), directory, directory).is_ok());
    }
}
