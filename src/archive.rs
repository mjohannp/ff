//! Inhaltsverzeichnis von ZIP-Archiven lesen, ohne etwas zu entpacken.

use std::{fs::File, io::BufReader, path::Path};

use zip::{ZipArchive, result::ZipResult};

use crate::entry::sanitize;

#[derive(Debug)]
pub struct ArchiveItem {
    /// Voller Pfad im Archiv, Verzeichnisse enden auf "/".
    pub path: String,
    /// Entpackte Größe in Byte.
    pub size: u64,
    pub is_dir: bool,
}

pub fn is_zip(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
}

/// Liest alle Einträge, nach Pfad sortiert.
pub fn read_zip(path: &Path) -> ZipResult<Vec<ArchiveItem>> {
    let archive = ZipArchive::new(BufReader::new(File::open(path)?))?;
    let mut items = (0..archive.len())
        .map(|index| {
            let item = archive.by_index_data(index)?;
            // macOS schreibt UTF-8-Namen teils ohne Kennzeichnung, daher zuerst UTF-8 versuchen.
            let name = match std::str::from_utf8(item.name_raw()) {
                Ok(name) => sanitize(name),
                Err(_) => sanitize(&item.name()?),
            };
            Ok(ArchiveItem {
                path: name,
                size: item.size(),
                is_dir: item.is_dir(),
            })
        })
        .collect::<ZipResult<Vec<_>>>()?;
    items.sort_by_cached_key(|item| item.path.to_lowercase());
    Ok(items)
}
