//! Vorschau eines Eintrags laden und auf eine Breite umbrechen.

use std::{
    fs::{self, File},
    io::{self, Read},
};

use unicode_width::UnicodeWidthChar;

use crate::archive::{ArchiveItem, is_zip, read_zip};
use crate::entry::{Entry, EntryKind, read_directory, sanitize};
use crate::highlight::{Highlighter, Segment, Token};
use crate::picture;

/// Größere Dateien werden nur bis zu dieser Grenze geladen.
pub const MAX_BYTES: usize = 256 * 1024;
pub const FULLSCREEN_HINT: &str = "Leertaste: Vollbild-Vorschau";
const TAB_WIDTH: usize = 4;

#[derive(Debug)]
pub enum Preview {
    Text {
        content: String,
        truncated: bool,
        /// Fehlt, wenn die Sprache nicht erkannt ist.
        highlighter: Option<Highlighter>,
    },
    Directory(Vec<Entry>),
    Archive(Vec<ArchiveItem>),
    /// Beschreibung, das Bild selbst erscheint nur im Vollbild.
    Picture(String),
    /// Beschreibung statt Inhalt.
    Binary(String),
    /// Hinweis statt Inhalt: Fehler oder Spezialdatei.
    Notice(String),
    /// Pfade, die der Testlauf löschen würde.
    DryRun(Vec<String>),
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
    /// Farbige Abschnitte. Leer, solange das Highlighting die Zeile nicht erreicht hat.
    pub segments: Vec<Segment>,
}

/// Wie weit die umgebrochenen Zeilen bereits farbig sind.
#[derive(Debug, Default)]
pub struct Progress {
    line: usize,
    /// Beginn der nächsten Textzeile in Byte.
    offset: usize,
    row: usize,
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

    /// Anzahl der geladenen Textzeilen, `None` bei allem außer Text.
    pub fn line_count(&self) -> Option<usize> {
        match self {
            Preview::Text { content, .. } => Some(content.lines().count()),
            _ => None,
        }
    }

    pub fn rows(&self, width: usize) -> Vec<Row> {
        match self {
            Preview::Notice(text) | Preview::Binary(text) => {
                wrapped(text, width, RowStyle::Notice).collect()
            }
            Preview::Picture(text) => [text, "", FULLSCREEN_HINT]
                .into_iter()
                .flat_map(|line| wrapped(line, width, RowStyle::Notice))
                .collect(),
            Preview::DryRun(paths) => paths
                .iter()
                .flat_map(|path| wrapped(path, width, RowStyle::Text))
                .collect(),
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
                    segments: Vec::new(),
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
            Preview::Text {
                content, truncated, ..
            } => {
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

    /// Färbt die von `rows(width)` gelieferten Zeilen bis `until` ein und merkt sich den Stand.
    pub fn highlight(
        &mut self,
        rows: &mut [Row],
        progress: &mut Progress,
        width: usize,
        until: usize,
    ) {
        let Preview::Text {
            content,
            highlighter: Some(highlighter),
            ..
        } = self
        else {
            return;
        };
        while progress.row < until {
            let rest = &content[progress.offset..];
            let Some(line) = rest.lines().next() else {
                return;
            };
            let Some(segments) = highlighter.line(progress.line, line) else {
                return;
            };
            for row in wrapped_segments(line, width, RowStyle::Text, segments) {
                rows[progress.row] = row;
                progress.row += 1;
            }
            progress.line += 1;
            progress.offset += rest.find('\n').map_or(rest.len(), |end| end + 1);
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
            highlighter: None,
        },
        Some(content) => Preview::Text {
            highlighter: Highlighter::new(&entry.path, &content),
            content,
            truncated,
        },
        None => {
            if let Some(info) = picture::inspect(&entry.path) {
                let (width, height) = info.dimensions;
                return Ok(Preview::Picture(format!(
                    "Bilddatei ({}, {width} x {height} Pixel, {})",
                    info.format,
                    format_size(size)
                )));
            }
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
    wrapped_segments(line, width, style, &[])
}

/// Wie `wrapped`, überträgt zusätzlich die Abschnitte der Zeile auf die umgebrochenen Zeilen.
fn wrapped_segments(
    line: &str,
    width: usize,
    style: RowStyle,
    segments: &[Segment],
) -> impl Iterator<Item = Row> + use<> {
    let width = width.max(2);
    let new_row = || Row {
        text: String::new(),
        style,
        segments: Vec::new(),
    };
    let mut rows = vec![new_row()];
    let mut remaining = segments.iter().peekable();
    let mut column = 0;
    let mut line_column = 0;
    for (position, c) in line.char_indices() {
        while remaining.next_if(|(end, _)| *end <= position).is_some() {}
        let token = remaining.peek().map(|(_, token)| *token);
        let (c, count) = match c {
            '\t' => (' ', TAB_WIDTH - line_column % TAB_WIDTH),
            c if c.is_control() => ('·', 1),
            c => (c, 1),
        };
        let char_width = c.width().unwrap_or(0);
        for _ in 0..count {
            if column + char_width > width {
                rows.push(new_row());
                column = 0;
            }
            let row = rows.last_mut().unwrap();
            row.text.push(c);
            if let Some(token) = token {
                extend_segments(&mut row.segments, row.text.len(), token);
            }
            column += char_width;
            line_column += char_width;
        }
    }
    rows.into_iter()
}

/// Verlängert den letzten Abschnitt bis `end` oder beginnt bei anderer Art einen neuen.
pub fn extend_segments(segments: &mut Vec<Segment>, end: usize, token: Option<Token>) {
    match segments.last_mut() {
        Some(last) if last.1 == token => last.0 = end,
        _ => segments.push((end, token)),
    }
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

    #[test]
    fn highlighting_keeps_text_and_wrapping() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.rs");
        let code = "\tlet text = \"日本語 Grüße\"; // Ende\r\n\nfn main() {}\n".repeat(20);
        fs::write(&path, code).unwrap();
        let mut preview = load(path);
        for width in [7, 80] {
            let plain = preview.rows(width);
            let mut rows = preview.rows(width);
            let mut progress = Progress::default();
            preview.highlight(&mut rows, &mut progress, width, 5);
            assert!(rows[0].segments.iter().any(|(_, token)| token.is_some()));
            assert!(rows.last().unwrap().segments.is_empty());
            preview.highlight(&mut rows, &mut progress, width, usize::MAX);
            assert!(!rows.last().unwrap().segments.is_empty());
            assert_eq!(progress.row, rows.len());
            for (row, plain) in rows.iter().zip(&plain) {
                assert_eq!(row.text, plain.text);
                assert_eq!(
                    row.segments.last().map_or(0, |(end, _)| *end),
                    row.text.len()
                );
            }
        }
    }

    #[test]
    fn empty_file_notice_is_not_highlighted() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.toml");
        fs::write(&path, "").unwrap();
        assert!(matches!(
            load(path),
            Preview::Text {
                highlighter: None,
                ..
            }
        ));
    }

    #[test]
    fn describes_pictures() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("a.dat");
        image::DynamicImage::new_rgb8(30, 20)
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        let rows = load(path.clone()).rows(80);
        assert!(rows[0].text.starts_with("Bilddatei (PNG, 30 x 20 Pixel, "));
        assert_eq!(rows[2].text, "Leertaste: Vollbild-Vorschau");
        // "BM" ist auch die Kennung von BMP.
        fs::write(&path, "BMW ist ein Autohersteller").unwrap();
        assert!(load(path).is_text());
    }

    /// Messung für V-13, nur im Release-Build aussagekräftig:
    /// `cargo test --release -- --ignored --nocapture --test-threads=1`
    #[test]
    #[ignore]
    fn measures_highlighting() {
        use std::time::Instant;
        let root = tempfile::tempdir().unwrap();
        let source = include_str!("preview.rs");
        let code = source.repeat(MAX_BYTES / source.len() + 1);
        // Zeilen knapp unter der Grenze aus V-14.
        let long_line = "a=f(1,\"x\");".repeat(450) + "\n";
        let long_lines = long_line.repeat(MAX_BYTES / long_line.len());
        for (name, code) in [
            ("ohne_endung", &code),
            ("a.rs", &code),
            ("b.rs", &code),
            ("lange_zeilen.js", &long_lines),
        ] {
            let path = root.path().join(name);
            fs::write(&path, code).unwrap();
            let start = Instant::now();
            let mut preview = load(path);
            let mut rows = preview.rows(100);
            let mut progress = Progress::default();
            preview.highlight(&mut rows, &mut progress, 100, 60);
            println!("{name}: erste Seite {:?}", start.elapsed());
            let start = Instant::now();
            preview.highlight(&mut rows, &mut progress, 100, usize::MAX);
            println!("{name}: Rest {:?}", start.elapsed());
        }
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
