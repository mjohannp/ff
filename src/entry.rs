//! Einträge eines Verzeichnisses lesen und sortieren.

use std::{fs, io, path::Path, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Directory,
    File,
    /// Defekte Symlinks, Sockets, Pipes, Geräte.
    Other,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: EntryKind,
}

impl Entry {
    /// Der Eintrag "..", der eine Verzeichnisebene höher führt.
    pub fn parent(path: PathBuf) -> Self {
        Entry {
            path,
            name: "..".into(),
            kind: EntryKind::Directory,
        }
    }

    pub fn is_parent(&self) -> bool {
        self.name == ".."
    }

    pub fn is_dir(&self) -> bool {
        self.kind == EntryKind::Directory
    }

    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.') && !self.is_parent()
    }

    /// Verzeichnisse tragen wie im Midnight Commander einen führenden Schrägstrich.
    pub fn label(&self) -> String {
        format!("{}{}", if self.is_dir() { '/' } else { ' ' }, self.name)
    }
}

/// Liest ein Verzeichnis: Verzeichnisse zuerst, dann alphabetisch.
pub fn read_directory(path: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(path)? {
        let item = item?;
        let path = item.path();
        let file_type = match item.file_type() {
            // Symlinks nach ihrem Ziel einordnen.
            Ok(t) if t.is_symlink() => fs::metadata(&path).map(|m| m.file_type()),
            other => other,
        };
        let kind = match file_type {
            Ok(t) if t.is_dir() => EntryKind::Directory,
            Ok(t) if t.is_file() => EntryKind::File,
            _ => EntryKind::Other,
        };
        let name = sanitize(&item.file_name().to_string_lossy());
        entries.push(Entry { path, name, kind });
    }
    entries.sort_by_cached_key(|e| (!e.is_dir(), e.name.to_lowercase(), e.name.clone()));
    Ok(entries)
}

/// Ersetzt Steuerzeichen, damit Namen und Inhalte die Darstellung nicht stören.
pub fn sanitize(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '·' } else { c })
        .collect()
}
