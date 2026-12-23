//! Vorschau eines Eintrags laden und auf eine Breite umbrechen.

use std::{
    fs::{self, File},
    io::{self, Read},
};

use unicode_width::UnicodeWidthChar;

use crate::archive::{ArchiveItem, is_zip, read_zip};
use crate::entry::{Entry, EntryKind, read_directory, sanitize};

/// Größere Dateien werden nur bis zu dieser Grenze geladen.
pub const MAX_BYTES: usize = 256 * 1024;
const TAB_WIDTH: usize = 4;

#[derive(Debug)]
pub enum Preview {
    Text {
        content: String,
        truncated: bool,
    },
    Directory(Vec<Entry>),
    Archive(Vec<ArchiveItem>),
    /// Beschreibung statt Inhalt.
    Binary(String),
    /// Hinweis statt Inhalt: Fehler oder Spezialdatei.
    Notice(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStyle {
    Text,
    Directory,
    Hidden,
    Notice,
}

#[derive(Debug)]
pub struct Row {
    pub text: String,
    pub style: RowStyle,
}

impl Preview {
    pub fn load(entry: &Entry) -> Self {
        let result = match entry.kind {
            EntryKind::Directory => read_directory(&entry.path).map(Preview::Directory),
            EntryKind::File if is_zip(&entry.path) => match read_zip(&entry.path) {
                Ok(items) => Ok(Preview::Archive(items)),
                Err(_) => load_file(entry).map(|preview| match preview {
                    Preview::Binary(text) => {
                        Preview::Binary(format!("{text}: ZIP-Inhalt nicht lesbar"))
                    }
                    other => other,
                }),
            },
            EntryKind::File => load_file(entry),
            EntryKind::Other => Ok(Preview::Notice(
                "Keine Vorschau: defekter Link oder Spezialdatei".into(),
            )),
        };
        result.unwrap_or_else(|e| Preview::Notice(format!("Nicht lesbar: {e}")))
    }

    pub fn is_text(&self) -> bool {
        matches!(self, Preview::Text { .. })
    }

    pub fn rows(&self, width: usize) -> Vec<Row> {
        match self {
            Preview::Notice(text) | Preview::Binary(text) => {
                wrapped(text, width, RowStyle::Notice).collect()
            }
            Preview::Directory(entries) if entries.is_empty() => {
                wrapped("Leeres Verzeichnis", width, RowStyle::Notice).collect()
            }
            Preview::Directory(entries) => entries
                .iter()
                .map(|e| Row {
                    text: e.label(),
                    style: match (e.is_hidden(), e.is_dir()) {
                        (true, _) => RowStyle::Hidden,
                        (_, true) => RowStyle::Directory,
                        _ => RowStyle::Text,
                    },
                })
                .collect(),
            Preview::Archive(items) if items.is_empty() => {
                wrapped("Leeres Archiv", width, RowStyle::Notice).collect()
            }
            Preview::Archive(items) => items
                .iter()
                .flat_map(|item| {
                    let (size, style) = if item.is_dir {
                        (String::new(), RowStyle::Directory)
                    } else {
                        (format_size(item.size), RowStyle::Text)
                    };
                    wrapped(&format!("{size:>10}  {}", item.path), width, style)
                })
                .collect(),
            Preview::Text { content, truncated } => {
                let mut rows: Vec<Row> = content
                    .lines()
                    .flat_map(|line| wrapped(line, width, RowStyle::Text))
                    .collect();
                if *truncated {
                    let note = format!("[Vorschau endet nach {}]", format_size(MAX_BYTES as u64));
                    rows.extend(wrapped(&note, width, RowStyle::Notice));
                }
                rows
            }
        }
    }
}

fn load_file(entry: &Entry) -> io::Result<Preview> {
    let size = fs::metadata(&entry.path)?.len();
    let mut bytes = Vec::new();
    File::open(&entry.path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() > MAX_BYTES;
    bytes.truncate(MAX_BYTES);

    Ok(match decode_text(&bytes, truncated) {
        Some(content) if content.is_empty() => Preview::Text {
            content: "[Leere Datei]".into(),
            truncated: false,
        },
        Some(content) => Preview::Text { content, truncated },
        None => {
            let kind = match entry.path.extension() {
                Some(ext) => format!("{}-Datei", sanitize(&ext.to_string_lossy()).to_uppercase()),
                None => "ohne Dateiendung".into(),
            };
            Preview::Binary(format!("Binärdatei ({kind}, {})", format_size(size)))
        }
    })
}

/// Liefert `None` für Binärdaten. Text, der kein UTF-8 ist, gilt als Latin-1.
fn decode_text(bytes: &[u8], truncated: bool) -> Option<String> {
    let is_binary_control = |b: &u8| matches!(b, 0..=6 | 14..=26 | 28..=31 | 127);
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_owned()),
        // An der Ladegrenze kann ein Mehrbyte-Zeichen zerschnitten sein.
        Err(e) if truncated && e.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned())
        }
        Err(_) if bytes.iter().any(is_binary_control) => None,
        Err(_) => Some(bytes.iter().map(|&b| b as char).collect()),
    }
}

/// Bricht eine Zeile nach Anzeigebreite um und ersetzt Tabs durch Leerzeichen.
fn wrapped(line: &str, width: usize, style: RowStyle) -> impl Iterator<Item = Row> + use<> {
    let width = width.max(2);
    let mut rows = vec![String::new()];
    let mut column = 0;
    let mut line_column = 0;
    for c in line.chars() {
        let (c, count) = match c {
            '\t' => (' ', TAB_WIDTH - line_column % TAB_WIDTH),
            c if c.is_control() => ('·', 1),
            c => (c, 1),
        };
        let char_width = c.width().unwrap_or(0);
        for _ in 0..count {
            if column + char_width > width {
                rows.push(String::new());
                column = 0;
            }
            rows.last_mut().unwrap().push(c);
            column += char_width;
            line_column += char_width;
        }
    }
    rows.into_iter().map(move |text| Row { text, style })
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} Byte");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(line: &str, width: usize) -> Vec<String> {
        wrapped(line, width, RowStyle::Text)
            .map(|r| r.text)
            .collect()
    }

    #[test]
    fn distinguishes_text_from_binary() {
        assert_eq!(decode_text("Grüße".as_bytes(), false).unwrap(), "Grüße");
        assert_eq!(decode_text(b"Gr\xfc\xdfe", false).unwrap(), "Grüße");
        assert!(decode_text(b"\x89PNG\r\n\x1a\n\0\0", false).is_none());
        assert!(decode_text(b"\xff\x01\x02", false).is_none());
    }

    #[test]
    fn tolerates_character_cut_at_load_limit() {
        assert_eq!(decode_text(b"a\xc3", true).unwrap(), "a");
    }

    #[test]
    fn wraps_by_display_width() {
        assert_eq!(texts("abcde", 3), ["abc", "de"]);
        assert_eq!(texts("日本語", 5), ["日本", "語"]);
        assert_eq!(texts("a\tb", 10), ["a   b"]);
        assert_eq!(texts("", 10), [""]);
    }

    fn load(path: std::path::PathBuf) -> Preview {
        Preview::load(&Entry {
            name: "test".into(),
            path,
            kind: EntryKind::File,
        })
    }

    #[test]
    fn lists_zip_contents() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.ZIP");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("ordner/Grüße.txt", options).unwrap();
        zip.write_all(b"Hallo").unwrap();
        zip.add_directory("ordner", options).unwrap();
        zip.finish().unwrap();

        let rows = load(path.clone()).rows(80);
        let texts: Vec<_> = rows.iter().map(|r| r.text.trim()).collect();
        assert_eq!(texts, ["ordner/", "5 Byte  ordner/Grüße.txt"]);
        assert_eq!(rows[0].style, RowStyle::Directory);

        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
        assert!(matches!(load(path), Preview::Binary(_)));
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(12), "12 Byte");
        assert_eq!(format_size(1536), "1,5 KB");
    }
}
