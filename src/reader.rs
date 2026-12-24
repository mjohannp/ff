//! Textdatei im Vollbild: Ausschnitt ohne Umbruch, in alle Richtungen scrollbar.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::preview::{Preview, Progress, Row, extend_segments};

/// So breit, dass keine Zeile umgebrochen wird.
const UNWRAPPED: usize = usize::MAX;
/// Spalten je Tastendruck beim seitlichen Scrollen.
const COLUMN_STEP: isize = 8;

pub struct Reader<'a> {
    preview: &'a mut Preview,
    rows: Vec<Row>,
    highlighted: Progress,
    /// Zeilen der Datei, ohne den Hinweis auf die Ladegrenze.
    line_count: usize,
    longest: usize,
    top: usize,
    left: usize,
    width: usize,
    height: usize,
}

impl<'a> Reader<'a> {
    /// Liefert `None`, wenn die Vorschau keinen Text enthält.
    pub fn new(preview: &'a mut Preview) -> Option<Self> {
        let line_count = preview.line_count()?;
        let rows = preview.rows(UNWRAPPED);
        Some(Reader {
            line_count,
            longest: rows.iter().map(|row| row.text.width()).max().unwrap_or(0),
            rows,
            preview,
            highlighted: Progress::default(),
            top: 0,
            left: 0,
            width: 0,
            height: 0,
        })
    }

    /// Übernimmt die Fenstergröße und liefert die sichtbaren Ausschnitte der Zeilen.
    pub fn visible(&mut self, width: usize, height: usize) -> Vec<Row> {
        self.width = width;
        self.height = height;
        self.clamp();
        let until = self.top + height;
        self.preview
            .highlight(&mut self.rows, &mut self.highlighted, UNWRAPPED, until);
        self.rows
            .iter()
            .skip(self.top)
            .take(height)
            .map(|row| cut(row, self.left, width))
            .collect()
    }

    pub fn position(&self) -> String {
        let first = (self.top + 1).min(self.line_count);
        let last = (self.top + self.height).clamp(first, self.line_count);
        format!("Zeile {first}-{last} von {}", self.line_count)
    }

    pub fn scroll_lines(&mut self, delta: isize) {
        self.top = self.top.saturating_add_signed(delta);
        self.clamp();
    }

    pub fn scroll_sideways(&mut self, steps: isize) {
        self.left = self.left.saturating_add_signed(steps * COLUMN_STEP);
        self.clamp();
    }

    pub fn scroll_pages(&mut self, pages: isize) {
        // Eine Zeile Überlappung erleichtert das Weiterlesen.
        let step = self.height.saturating_sub(1).max(1) as isize;
        self.scroll_lines(pages * step);
    }

    pub fn jump_to_start(&mut self) {
        self.top = 0;
        self.left = 0;
    }

    pub fn jump_to_end(&mut self) {
        self.top = usize::MAX;
        self.left = 0;
        self.clamp();
    }

    fn clamp(&mut self) {
        self.top = self.top.min(self.rows.len().saturating_sub(self.height));
        self.left = self.left.min(self.longest.saturating_sub(self.width));
    }
}

/// Schneidet `width` Spalten ab Spalte `left` aus.
fn cut(row: &Row, left: usize, width: usize) -> Row {
    let mut result = Row {
        text: String::new(),
        style: row.style,
        segments: Vec::new(),
    };
    let mut remaining = row.segments.iter().peekable();
    let mut column = 0;
    for (position, c) in row.text.char_indices() {
        let start = column;
        column += c.width().unwrap_or(0);
        // Kombinierende Zeichen am linken Rand gehören zum abgeschnittenen Zeichen davor.
        if left > 0 && column <= left {
            continue;
        }
        if column > left + width {
            break;
        }
        while remaining.next_if(|(end, _)| *end <= position).is_some() {}
        if start < left {
            // Vom breiten Zeichen ist nur die rechte Hälfte im Fenster.
            result.text.push(' ');
        } else {
            result.text.push(c);
        }
        if let Some((_, token)) = remaining.peek() {
            extend_segments(&mut result.segments, result.text.len(), *token);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entry::{Entry, EntryKind},
        highlight::Token,
        preview::{MAX_BYTES, RowStyle},
    };
    use std::fs;

    fn load(name: &str, content: &str) -> Preview {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(name);
        fs::write(&path, content).unwrap();
        Preview::load(&Entry {
            name: name.into(),
            path,
            kind: EntryKind::File,
        })
    }

    fn texts(reader: &mut Reader, width: usize, height: usize) -> Vec<String> {
        let rows = reader.visible(width, height);
        rows.into_iter().map(|row| row.text).collect()
    }

    fn numbered(count: usize) -> String {
        (1..=count).map(|n| format!("{n}\n")).collect()
    }

    #[test]
    fn long_lines_are_cut_and_reachable_sideways() {
        let mut preview = load("a.txt", "abcdefghijklmnop\n12345678x\n");
        let mut reader = Reader::new(&mut preview).unwrap();
        assert_eq!(texts(&mut reader, 5, 5), ["abcde", "12345"]);
        reader.scroll_sideways(1);
        assert_eq!(texts(&mut reader, 5, 5), ["ijklm", "x"]);
        reader.scroll_sideways(1);
        assert_eq!(texts(&mut reader, 5, 5), ["lmnop", ""]);
        reader.scroll_sideways(-2);
        assert_eq!(texts(&mut reader, 5, 5), ["abcde", "12345"]);
    }

    #[test]
    fn scrolls_by_line_and_page_and_jumps() {
        let mut preview = load("a.txt", &(numbered(30) + "eine lange Zeile"));
        let mut reader = Reader::new(&mut preview).unwrap();
        reader.visible(5, 10);
        assert_eq!(reader.position(), "Zeile 1-10 von 31");
        reader.scroll_lines(1);
        assert_eq!(texts(&mut reader, 5, 10)[0], "2");
        reader.scroll_pages(1);
        assert_eq!(texts(&mut reader, 5, 10)[0], "11");
        reader.scroll_sideways(1);
        reader.jump_to_end();
        assert_eq!(texts(&mut reader, 5, 10)[9], "eine ");
        assert_eq!(reader.position(), "Zeile 22-31 von 31");
        reader.scroll_lines(1);
        assert_eq!(reader.position(), "Zeile 22-31 von 31");
        reader.scroll_sideways(1);
        reader.jump_to_start();
        assert_eq!(texts(&mut reader, 5, 10)[0], "1");
    }

    #[test]
    fn resizing_keeps_the_first_line_if_possible() {
        let mut preview = load("a.txt", &numbered(30));
        let mut reader = Reader::new(&mut preview).unwrap();
        reader.visible(5, 10);
        reader.scroll_lines(12);
        assert_eq!(texts(&mut reader, 5, 5)[0], "13");
        assert_eq!(texts(&mut reader, 5, 25)[0], "6");
        assert_eq!(texts(&mut reader, 5, 100)[0], "1");
        assert_eq!(texts(&mut reader, 0, 0), [""; 0]);
    }

    #[test]
    fn highlighting_matches_the_cut_text() {
        let mut preview = load("a.rs", &("let a = \"日本\";\n".repeat(50)));
        let mut reader = Reader::new(&mut preview).unwrap();
        reader.visible(6, 5);
        reader.jump_to_end();
        reader.scroll_sideways(1);
        let row = &reader.visible(6, 5)[4];
        assert_eq!(row.text, "\"日本\"");
        assert_eq!(row.segments, [(8, Some(Token::String))]);
    }

    #[test]
    fn halves_of_wide_characters_become_spaces() {
        let row = |text: &str| Row {
            text: text.into(),
            style: RowStyle::Text,
            segments: Vec::new(),
        };
        assert_eq!(cut(&row("日本語"), 1, 4).text, " 本");
        assert_eq!(cut(&row("a\u{308}bc"), 1, 2).text, "bc");
        assert_eq!(cut(&row("a\u{308}bc"), 0, 2).text, "a\u{308}b");
    }

    #[test]
    fn load_limit_note_follows_the_last_line() {
        let mut preview = load("a.txt", &"1234567\n".repeat(MAX_BYTES / 8 + 1));
        let mut reader = Reader::new(&mut preview).unwrap();
        reader.visible(80, 10);
        reader.jump_to_end();
        assert_eq!(
            texts(&mut reader, 80, 10)[9],
            "[Vorschau endet nach 256,0 KB]"
        );
        assert_eq!(reader.position(), "Zeile 32760-32768 von 32768");
    }

    #[test]
    fn shows_only_text() {
        let mut preview = load("a.txt", "");
        let mut reader = Reader::new(&mut preview).unwrap();
        assert_eq!(texts(&mut reader, 80, 10), ["[Leere Datei]"]);
        assert!(Reader::new(&mut load("a.bin", "\0")).is_none());
    }
}
