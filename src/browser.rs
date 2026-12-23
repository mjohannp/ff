//! Zustand des Dateimanagers: Verzeichnis, Auswahl, Vorschau.

use std::{
    io,
    path::{Path, PathBuf},
};

use ratatui::widgets::ListState;

use crate::{
    details::{self, Details},
    entry::{Entry, read_directory},
    preview::{Preview, Progress, Row},
};

pub struct Browser {
    pub directory: PathBuf,
    pub entries: Vec<Entry>,
    pub list: ListState,
    pub message: Option<String>,
    pub scroll: usize,
    pub details: Option<Details>,
    preview: Option<Preview>,
    /// Umgebrochene Vorschau, gültig für die gemerkte Breite.
    rows: Vec<Row>,
    rows_width: Option<usize>,
    highlighted: Progress,
    page: usize,
}

impl Browser {
    pub fn new(directory: PathBuf) -> io::Result<Self> {
        let mut browser = Browser {
            entries: list_entries(&directory)?,
            directory,
            list: ListState::default(),
            message: None,
            scroll: 0,
            details: None,
            preview: None,
            rows: Vec::new(),
            rows_width: None,
            highlighted: Progress::default(),
            page: 1,
        };
        browser.select(first_index(&browser.entries));
        Ok(browser)
    }

    pub fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.list.selected()?)
    }

    pub fn move_selection(&mut self, delta: isize) {
        let current = self.list.selected().unwrap_or(0);
        let last = self.entries.len().saturating_sub(1);
        let target = current.saturating_add_signed(delta).min(last);
        if target != current {
            self.select(target);
        }
    }

    pub fn scroll_preview(&mut self, pages: isize) {
        // Eine Zeile Überlappung erleichtert das Weiterlesen.
        let step = self.page.saturating_sub(1).max(1) as isize;
        self.scroll = self.scroll.saturating_add_signed(pages * step);
        self.clamp_scroll();
    }

    /// Wechselt in ein ausgewähltes Verzeichnis oder liefert die Textdatei, die zu bearbeiten ist.
    pub fn open_selected(&mut self) -> Option<PathBuf> {
        let entry = self.selected()?;
        let path = entry.path.clone();
        if entry.is_parent() {
            self.go_up();
            None
        } else if entry.is_dir() {
            self.change_directory(path, None);
            None
        } else {
            self.preview.as_ref()?.is_text().then_some(path)
        }
    }

    pub fn go_up(&mut self) {
        if let Some(parent) = self.directory.parent() {
            let origin = self.directory.clone();
            self.change_directory(parent.to_path_buf(), Some(&origin));
        }
    }

    /// Liest das Verzeichnis neu und behält Auswahl und Scrollposition bei.
    pub fn reload(&mut self) {
        let path = self.selected().map(|e| e.path.clone());
        let scroll = self.scroll;
        let offset = self.list.offset();
        self.change_directory(self.directory.clone(), path.as_deref());
        *self.list.offset_mut() = offset;
        if self.selected().map(|e| &e.path) == path.as_ref() {
            self.scroll = scroll;
        }
    }

    /// Umgebrochene Zeilen für die Vorschaufläche.
    pub fn preview_rows(&mut self, width: usize, height: usize) -> &[Row] {
        if self.rows_width != Some(width) {
            self.rows = self.preview.as_ref().map_or(Vec::new(), |p| p.rows(width));
            self.rows_width = Some(width);
            self.highlighted = Progress::default();
        }
        self.page = height;
        self.clamp_scroll();
        if let Some(preview) = &mut self.preview {
            let until = self.scroll + height;
            preview.highlight(&mut self.rows, &mut self.highlighted, width, until);
        }
        &self.rows
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.min(self.rows.len().saturating_sub(self.page));
    }

    fn change_directory(&mut self, directory: PathBuf, select: Option<&Path>) {
        match list_entries(&directory) {
            Ok(entries) => {
                let index = select
                    .and_then(|path| entries.iter().position(|e| e.path == path))
                    .unwrap_or_else(|| first_index(&entries));
                self.directory = directory;
                self.entries = entries;
                self.list = ListState::default();
                self.select(index);
            }
            Err(e) => self.message = Some(format!("{}: {e}", directory.display())),
        }
    }

    fn select(&mut self, index: usize) {
        self.list
            .select((!self.entries.is_empty()).then_some(index));
        self.preview = self.selected().map(Preview::load);
        self.details = self
            .selected()
            .zip(self.preview.as_ref())
            .map(|(entry, preview)| details::describe(entry, preview));
        self.rows_width = None;
        self.scroll = 0;
    }
}

/// Einträge des aktuellen Verzeichnisses, außer in `/` mit ".." an erster Stelle.
fn list_entries(directory: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = read_directory(directory)?;
    if let Some(parent) = directory.parent() {
        entries.insert(0, Entry::parent(parent.to_path_buf()));
    }
    Ok(entries)
}

/// Anfangsauswahl: der erste Eintrag nach "..", damit die Vorschau sofort Neues zeigt.
fn first_index(entries: &[Entry]) -> usize {
    usize::from(entries.len() > 1 && entries[0].is_parent())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample() -> (tempfile::TempDir, Browser) {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("zoo")).unwrap();
        fs::create_dir(root.path().join("Alpha")).unwrap();
        fs::write(root.path().join("b.txt"), "Zeile\n".repeat(50)).unwrap();
        fs::write(root.path().join("A.bin"), [0u8, 1, 2]).unwrap();
        let browser = Browser::new(root.path().to_path_buf()).unwrap();
        (root, browser)
    }

    fn name(browser: &Browser) -> &str {
        &browser.selected().unwrap().name
    }

    #[test]
    fn sorts_directories_first_ignoring_case() {
        let (_root, browser) = sample();
        let names: Vec<_> = browser.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["..", "Alpha", "zoo", "A.bin", "b.txt"]);
    }

    #[test]
    fn going_up_selects_the_directory_we_came_from() {
        let (root, mut browser) = sample();
        browser.move_selection(1);
        assert_eq!(browser.open_selected(), None);
        assert_eq!(browser.directory, root.path().join("zoo"));
        assert_eq!(name(&browser), "..");
        browser.go_up();
        assert_eq!(name(&browser), "zoo");
    }

    #[test]
    fn opening_parent_entry_goes_up() {
        let (root, mut browser) = sample();
        assert_eq!(name(&browser), "Alpha");
        browser.open_selected();
        assert_eq!(name(&browser), "..");
        assert_eq!(browser.open_selected(), None);
        assert_eq!(browser.directory, root.path());
        assert_eq!(name(&browser), "Alpha");
    }

    #[test]
    fn root_has_no_parent_entry() {
        let browser = Browser::new(PathBuf::from("/")).unwrap();
        assert!(!browser.entries.iter().any(Entry::is_parent));
    }

    #[test]
    fn opens_only_text_files_for_editing() {
        let (root, mut browser) = sample();
        browser.move_selection(2);
        assert_eq!(browser.open_selected(), None);
        browser.move_selection(1);
        assert_eq!(browser.open_selected(), Some(root.path().join("b.txt")));
    }

    #[test]
    fn scrolling_stays_within_preview_and_survives_reload() {
        let (_root, mut browser) = sample();
        browser.move_selection(3);
        browser.preview_rows(20, 10);
        browser.scroll_preview(1);
        assert_eq!(browser.scroll, 9);
        browser.reload();
        browser.preview_rows(20, 10);
        assert_eq!(browser.scroll, 9);
        for _ in 0..20 {
            browser.scroll_preview(1);
        }
        assert_eq!(browser.scroll, 40);
    }

    #[test]
    fn stays_put_when_directory_vanished() {
        let (root, mut browser) = sample();
        fs::remove_dir(root.path().join("Alpha")).unwrap();
        browser.open_selected();
        assert_eq!(browser.directory, root.path());
        assert!(browser.message.is_some());
    }
}
