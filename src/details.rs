//! Metadaten eines Eintrags für die Box unter der Verzeichnisliste.

use std::{fs, os::unix::fs::PermissionsExt};

use chrono::{DateTime, Local};

use crate::{
    entry::{Entry, EntryKind},
    picture::is_svg,
    preview::{Preview, format_size},
};

/// Anzahl der Zeilen, damit die Box ihre Höhe nie ändert.
pub const ROW_COUNT: usize = 4;

pub type Details = [(&'static str, String); ROW_COUNT];

/// Bei Links gelten Größe, Datum und Rechte des Ziels, bei defekten Links die des Links.
pub fn describe(entry: &Entry, preview: &Preview) -> Details {
    let is_link = entry.path.is_symlink();
    let metadata = fs::metadata(&entry.path).or_else(|_| fs::symlink_metadata(&entry.path));
    let unknown = || "unbekannt".to_owned();

    let kind = match (entry.kind, preview) {
        (EntryKind::Directory, _) => "Verzeichnis",
        (EntryKind::File, Preview::Text { .. }) if is_svg(&entry.path) => "SVG-Datei",
        (EntryKind::File, Preview::Text { .. }) => "Textdatei",
        (EntryKind::File, Preview::Archive(_)) => "ZIP-Archiv",
        (EntryKind::File, Preview::Picture(_)) => "Bilddatei",
        (EntryKind::File, Preview::Binary(_)) => "Binärdatei",
        (EntryKind::File, _) => "Datei",
        (EntryKind::Other, _) => "Spezialdatei",
    };
    let kind = if is_link && !entry.path.exists() {
        "Defekter Link".to_owned()
    } else if is_link {
        format!("{kind}-Link")
    } else {
        kind.to_owned()
    };

    let extent = match (entry.kind, preview) {
        (EntryKind::Directory, Preview::Directory(entries)) => (
            "Inhalt",
            match entries.len() {
                1 => "1 Eintrag".to_owned(),
                n => format!("{n} Einträge"),
            },
        ),
        (EntryKind::Directory, _) => ("Inhalt", unknown()),
        _ => (
            "Größe",
            metadata
                .as_ref()
                .map_or_else(|_| unknown(), |m| format_size(m.len())),
        ),
    };

    let modified = metadata
        .as_ref()
        .ok()
        .and_then(|m| m.modified().ok())
        .map_or_else(unknown, |time| {
            DateTime::<Local>::from(time)
                .format("%d.%m.%Y %H:%M")
                .to_string()
        });
    let permissions = metadata
        .as_ref()
        .map_or_else(|_| unknown(), |m| format_mode(m.permissions().mode()));

    [
        ("Typ", kind),
        extent,
        ("Geändert", modified),
        ("Rechte", permissions),
    ]
}

/// Schreibweise wie bei `ls -l`, ohne Typzeichen und Sonderbits.
fn format_mode(mode: u32) -> String {
    (0..9)
        .map(|i| {
            if mode & (0o400 >> i) != 0 {
                ['r', 'w', 'x'][i % 3]
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::read_directory;

    fn details_of(root: &std::path::Path, name: &str) -> Details {
        let entries = read_directory(root).unwrap();
        let entry = entries.iter().find(|e| e.name == name).unwrap();
        describe(entry, &Preview::load(entry))
    }

    #[test]
    fn describes_files_directories_and_links() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        fs::create_dir(path.join("ordner")).unwrap();
        fs::write(path.join("ordner/a.txt"), "Hallo").unwrap();
        fs::write(path.join("b.bin"), [0u8; 3]).unwrap();
        std::os::unix::fs::symlink("ordner/a.txt", path.join("link")).unwrap();
        std::os::unix::fs::symlink("fehlt", path.join("defekt")).unwrap();

        let directory = details_of(path, "ordner");
        assert_eq!(directory[0].1, "Verzeichnis");
        assert_eq!(directory[1], ("Inhalt", "1 Eintrag".into()));
        let binary = details_of(path, "b.bin");
        assert_eq!(binary[0].1, "Binärdatei");
        assert_eq!(binary[1], ("Größe", "3 Byte".into()));
        let link = details_of(path, "link");
        assert_eq!(link[0].1, "Textdatei-Link");
        assert_eq!(link[1].1, "5 Byte");
        assert_eq!(details_of(path, "defekt")[0].1, "Defekter Link");
    }

    #[test]
    fn formats_permissions() {
        assert_eq!(format_mode(0o100644), "rw-r--r--");
        assert_eq!(format_mode(0o40755), "rwxr-xr-x");
    }
}
