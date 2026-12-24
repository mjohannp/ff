//! Textdatei im Vollbild: scrollbarer Ausschnitt, wahlweise an Wortgrenzen umgebrochen.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::preview::{Preview, Progress, Row, extend_segments};

/// So breit, dass keine Zeile umgebrochen wird.
const UNWRAPPED: usize = usize::MAX;
/// Spalten je Tastendruck beim seitlichen Scrollen.
const COLUMN_STEP: isize = 8;

/// Angezeigte Zeile bei eingeschaltetem Umbruch: Teil einer Textzeile in Byte.
struct Part {
    line: usize,
    start: usize,
    end: usize,
}

pub struct Reader<'a> {
    preview: &'a mut Preview,
    wrap: &'a mut bool,
    /// Eine Zeile je Textzeile, nicht umgebrochen.
    rows: Vec<Row>,
    /// Leer bei ausgeschaltetem Umbruch.
    parts: Vec<Part>,
    highlighted: Progress,
    /// Zeilen der Datei, ohne den Hinweis auf die Ladegrenze.
    line_count: usize,
    longest: usize,
    /// Oberste angezeigte Zeile.
    top: usize,
    left: usize,
    width: usize,
    height: usize,
}

/// Leseposition, um nach dem Neuladen an derselben Stelle weiterzulesen.
pub struct Position {
    top: usize,
    left: usize,
    width: usize,
    height: usize,
    at_end: bool,
}

impl<'a> Reader<'a> {
    /// Liefert `None`, wenn die Vorschau keinen Text enthält.
    pub fn new(preview: &'a mut Preview, wrap: &'a mut bool) -> Option<Self> {
        let line_count = preview.line_count()?;
        let rows = preview.rows(UNWRAPPED);
        Some(Reader {
            line_count,
            longest: rows.iter().map(|row| row.text.width()).max().unwrap_or(0),
            rows,
            parts: Vec::new(),
            preview,
            wrap,
            highlighted: Progress::default(),
            top: 0,
            left: 0,
            width: 0,
            height: 0,
        })
    }

    /// Übernimmt die Fenstergröße und liefert die sichtbaren Ausschnitte der Zeilen.
    pub fn visible(&mut self, width: usize, height: usize) -> Vec<Row> {
        if (self.width, self.height) != (width, height) {
            let line = self.line_at(self.top);
            self.width = width;
            self.height = height;
            self.arrange(line);
        }
        let until = self.line_at(self.top + height) + 1;
        self.preview
            .highlight(&mut self.rows, &mut self.highlighted, UNWRAPPED, until);
        if *self.wrap {
            let parts = self.parts.iter().skip(self.top).take(height);
            return parts
                .map(|part| slice(&self.rows[part.line], part.start, part.end))
                .collect();
        }
        self.rows
            .iter()
            .skip(self.top)
            .take(height)
            .map(|row| cut(row, self.left, width))
            .collect()
    }

    pub fn save(&self) -> Position {
        let count = self.count();
        Position {
            top: self.top,
            left: self.left,
            width: self.width,
            height: self.height,
            at_end: count > self.height && self.top + self.height >= count,
        }
    }

    /// Stellt die Position wieder her. Stand sie am Textende, folgt sie dem neuen Ende.
    pub fn restore(&mut self, position: &Position) {
        self.width = position.width;
        self.height = position.height;
        self.arrange(0);
        self.top = if position.at_end {
            usize::MAX
        } else {
            position.top
        };
        self.left = position.left;
        self.clamp();
    }

    /// Schaltet den Umbruch um, die Textzeile am oberen Rand bleibt dieselbe.
    pub fn toggle_wrap(&mut self) {
        let line = self.line_at(self.top);
        *self.wrap = !*self.wrap;
        self.left = 0;
        self.arrange(line);
    }

    /// Bricht bei Bedarf neu um und stellt den Anfang der Textzeile `line` an den oberen Rand.
    fn arrange(&mut self, line: usize) {
        self.parts.clear();
        self.top = line;
        if *self.wrap {
            for (line, row) in self.rows.iter().enumerate() {
                let parts = wrap_words(&row.text, self.width).into_iter();
                self.parts
                    .extend(parts.map(|(start, end)| Part { line, start, end }));
            }
            self.top = self.parts.partition_point(|part| part.line < line);
        }
        self.clamp();
    }

    /// Textzeile, zu der eine angezeigte Zeile gehört, höchstens die letzte.
    fn line_at(&self, index: usize) -> usize {
        if self.parts.is_empty() {
            index.min(self.rows.len().saturating_sub(1))
        } else {
            self.parts[index.min(self.parts.len() - 1)].line
        }
    }

    pub fn position(&self) -> String {
        let bottom = self.top + self.height.saturating_sub(1);
        let first = (self.line_at(self.top) + 1).min(self.line_count);
        let last = (self.line_at(bottom) + 1).min(self.line_count);
        format!("Zeile {first}-{last} von {}", self.line_count)
    }

    pub fn scroll_lines(&mut self, delta: isize) {
        self.top = self.top.saturating_add_signed(delta);
        self.clamp();
    }

    /// Ohne Wirkung bei eingeschaltetem Umbruch.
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

    /// Anzahl der angezeigten Zeilen im ganzen Text.
    fn count(&self) -> usize {
        if *self.wrap {
            self.parts.len()
        } else {
            self.rows.len()
        }
    }

    fn clamp(&mut self) {
        let longest = if *self.wrap { 0 } else { self.longest };
        self.top = self.top.min(self.count().saturating_sub(self.height));
        self.left = self.left.min(longest.saturating_sub(self.width));
    }
}

/// Teilt eine Zeile an Leerzeichen in Abschnitte (Beginn und Ende in Byte) von höchstens `width` Spalten.
/// Leerzeichen, die am Zeilenende nicht mehr passen, entfallen. Nur überlange Wörter werden getrennt.
fn wrap_words(text: &str, width: usize) -> Vec<(usize, usize)> {
    // Breite Zeichen brauchen zwei Spalten.
    let width = width.max(2);
    let mut parts = Vec::new();
    let (mut start, mut end, mut column) = (0, 0, 0);
    let mut position = 0;
    // Jedes Stück besteht aus einem Wort und höchstens einem Leerzeichen danach.
    for piece in text.split_inclusive(' ') {
        let word = piece.strip_suffix(' ').unwrap_or(piece);
        let word_width = word.width();
        // Weicht `end` ab, sind Leerzeichen entfallen und die Zeile ist voll.
        if !word.is_empty()
            && word_width <= width
            && (end < position || column + word_width > width)
        {
            parts.push((start, end));
            (start, end, column) = (position, position, 0);
        }
        for (offset, c) in word.char_indices() {
            let char_width = c.width().unwrap_or(0);
            let at = position + offset;
            if end < at || column + char_width > width {
                parts.push((start, end));
                (start, column) = (at, 0);
            }
            end = at + c.len_utf8();
            column += char_width;
        }
        position += piece.len();
        if word.len() < piece.len() && column < width {
            end = position;
            column += 1;
        }
    }
    parts.push((start, end));
    parts
}

/// Schneidet den Bytebereich `start..end` aus.
fn slice(row: &Row, start: usize, end: usize) -> Row {
    let mut segments = Vec::new();
    for &(segment_end, token) in &row.segments {
        if segment_end > start {
            segments.push((segment_end.min(end) - start, token));
        }
        if segment_end >= end {
            break;
        }
    }
    Row {
        text: row.text[start..end].to_owned(),
        style: row.style,
        segments,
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
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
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
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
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
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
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
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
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
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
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
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
        assert_eq!(texts(&mut reader, 80, 10), ["[Leere Datei]"]);
        assert!(Reader::new(&mut load("a.bin", "\0"), &mut false).is_none());
    }

    #[test]
    fn restores_the_position_or_follows_the_end() {
        for mut wrap in [false, true] {
            let mut old = load("a.txt", &numbered(30));
            let mut reader = Reader::new(&mut old, &mut wrap).unwrap();
            reader.visible(1, 10);
            reader.scroll_lines(4);
            let middle = reader.save();
            reader.jump_to_end();
            let end = reader.save();
            let mut new = load("a.txt", &numbered(50));
            let mut reader = Reader::new(&mut new, &mut wrap).unwrap();
            reader.restore(&middle);
            assert_eq!(texts(&mut reader, 1, 10)[0], "5");
            reader.restore(&end);
            assert!(reader.position().ends_with("-50 von 50"));
        }
    }

    #[test]
    fn wraps_at_word_boundaries() {
        let wrap = |text: &'static str, width| -> Vec<&str> {
            let parts = wrap_words(text, width).into_iter();
            parts.map(|(start, end)| &text[start..end]).collect()
        };
        assert_eq!(wrap("", 5), [""]);
        assert_eq!(wrap("eins zwei drei", 9), ["eins zwei", "drei"]);
        assert_eq!(wrap("eins zwei drei", 8), ["eins ", "zwei ", "drei"]);
        assert_eq!(wrap("eins    zwei", 5), ["eins ", "zwei"]);
        assert_eq!(wrap("  ab cd", 4), ["  ab", "cd"]);
        assert_eq!(wrap("ab      ", 4), ["ab  "]);
        assert_eq!(wrap("ab abcdefgh cd", 5), ["ab ab", "cdefg", "h cd"]);
        assert_eq!(wrap("abcde abcdefg", 5), ["abcde", "abcde", "fg"]);
        assert_eq!(wrap("日本語", 5), ["日本", "語"]);
    }

    #[test]
    fn wrapping_keeps_the_top_line_and_counts_file_lines() {
        let mut preview = load("a.txt", &"eins zwei drei\n".repeat(20));
        let mut wrap = false;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
        reader.visible(5, 4);
        reader.scroll_lines(3);
        reader.scroll_sideways(1);
        reader.toggle_wrap();
        assert_eq!(
            texts(&mut reader, 5, 4),
            ["eins ", "zwei ", "drei", "eins "]
        );
        assert_eq!(reader.position(), "Zeile 4-5 von 20");
        reader.scroll_sideways(1);
        reader.scroll_lines(1);
        assert_eq!(texts(&mut reader, 5, 4)[0], "zwei ");
        assert_eq!(texts(&mut reader, 9, 4)[0], "eins zwei");
        assert_eq!(reader.position(), "Zeile 4-5 von 20");
        reader.scroll_lines(1);
        reader.toggle_wrap();
        assert_eq!(texts(&mut reader, 9, 4)[0], "eins zwei");
        assert_eq!(reader.position(), "Zeile 4-7 von 20");
        reader.toggle_wrap();
        reader.jump_to_end();
        assert_eq!(texts(&mut reader, 9, 4)[3], "drei");
        assert_eq!(reader.position(), "Zeile 19-20 von 20");
    }

    #[test]
    fn highlighting_continues_in_wrapped_lines() {
        let mut preview = load("a.rs", &"let a = \"eins zwei\";\n".repeat(50));
        let mut wrap = true;
        let mut reader = Reader::new(&mut preview, &mut wrap).unwrap();
        reader.visible(14, 4);
        reader.jump_to_end();
        let row = &reader.visible(14, 4)[3];
        assert_eq!(row.text, "zwei\";");
        assert_eq!(row.segments[0], (5, Some(Token::String)));
        assert_eq!(row.segments.last().unwrap().0, row.text.len());
    }
}
