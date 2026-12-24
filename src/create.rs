//! Leere Dateien und Verzeichnisse anlegen, ohne Bestehendes zu verändern.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewKind {
    File,
    Directory,
}

/// Laufende Eingabe des Namens.
pub struct Creation {
    pub kind: NewKind,
    pub name: String,
    /// Grund, aus dem der Name korrigiert werden muss.
    pub problem: Option<&'static str>,
}

#[derive(Debug)]
pub enum Failure {
    /// Ein anderer Name kann helfen.
    Name(&'static str),
    Other(io::Error),
}

impl Creation {
    pub fn new(kind: NewKind) -> Self {
        Creation {
            kind,
            name: String::new(),
            problem: None,
        }
    }

    /// Legt den Eintrag an und liefert seinen Pfad.
    pub fn execute(&self, directory: &Path) -> Result<PathBuf, Failure> {
        if self.name.contains('/') || matches!(self.name.as_str(), "." | "..") {
            return Err(Failure::Name("Name nicht erlaubt"));
        }
        let path = directory.join(&self.name);
        // Beide Aufrufe schlagen fehl, wenn es den Namen schon gibt, auch als defekten Link.
        let result = match self.kind {
            NewKind::File => File::create_new(&path).map(drop),
            NewKind::Directory => fs::create_dir(&path),
        };
        match result {
            Ok(()) => Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                Err(Failure::Name("Gibt es schon"))
            }
            Err(e) => Err(Failure::Other(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn create(kind: NewKind, name: &str, directory: &Path) -> Result<PathBuf, Failure> {
        let mut creation = Creation::new(kind);
        creation.name = name.into();
        creation.execute(directory)
    }

    #[test]
    fn creates_empty_entries() {
        let root = tempfile::tempdir().unwrap();
        let file = create(NewKind::File, ".größe 1.txt", root.path()).unwrap();
        assert_eq!(fs::read(file).unwrap(), b"");
        let directory = create(NewKind::Directory, "neu", root.path()).unwrap();
        assert!(directory.is_dir());
    }

    #[test]
    fn never_touches_existing_entries() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("a"), "Inhalt").unwrap();
        symlink(root.path().join("ziel"), root.path().join("link")).unwrap();
        for kind in [NewKind::File, NewKind::Directory] {
            for name in ["a", "link"] {
                let failure = create(kind, name, root.path()).unwrap_err();
                assert!(matches!(failure, Failure::Name("Gibt es schon")));
            }
        }
        assert_eq!(fs::read(root.path().join("a")).unwrap(), b"Inhalt");
        assert!(!root.path().join("ziel").exists());
    }

    #[test]
    fn rejects_paths_and_reports_other_errors() {
        let root = tempfile::tempdir().unwrap();
        for name in ["a/b", "/a", ".", ".."] {
            let failure = create(NewKind::Directory, name, root.path()).unwrap_err();
            assert!(matches!(failure, Failure::Name("Name nicht erlaubt")));
        }
        let missing = root.path().join("fehlt");
        let failure = create(NewKind::File, "a", &missing).unwrap_err();
        assert!(matches!(failure, Failure::Other(_)));
    }
}
