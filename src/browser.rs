//! Zustand des Dateimanagers: Verzeichnis, Auswahl, Vorschau.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use ratatui::widgets::ListState;

use crate::{
    create::{self, Creation, NewKind},
    delete::{Deletion, Failure},
    details::{self, Details},
    entry::{Entry, read_directory},
    picture::is_svg,
    preview::{Preview, Progress, Row},
    reader::Reader,
    search::Query,
    watch::{Stamps, stamps},
};

/// So lange bleiben neue und geänderte Einträge markiert.
const MARK_DURATION: Duration = Duration::from_secs(10);

/// Laufende Sucheingabe.
pub struct Search {
    pub text: String,
    pub found: bool,
    /// Auswahl vor der Suche.
    origin: usize,
}

pub struct Browser {
    pub directory: PathBuf,
    pub entries: Vec<Entry>,
    pub list: ListState,
    pub message: Option<String>,
    pub scroll: usize,
    pub details: Option<Details>,
    /// Löschvorgang, der auf Bestätigung wartet.
    pub deletion: Option<Deletion>,
    /// Laufende Eingabe für einen neuen Eintrag.
    pub creation: Option<Creation>,
    pub search: Option<Search>,
    /// Zuletzt bestätigter Suchtext, gilt nur im aktuellen Verzeichnis.
    search_text: String,
    /// Umbruch im Vollbild, gilt bis zum Beenden für alle Textdateien.
    wrap: bool,
    /// Zuletzt gesehener Stand der Einträge.
    stamps: Stamps,
    /// Neue und geänderte Einträge mit dem Zeitpunkt der Entdeckung.
    marks: HashMap<PathBuf, Instant>,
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
            deletion: None,
            creation: None,
            search: None,
            search_text: String::new(),
            wrap: false,
            stamps: Stamps::new(),
            marks: HashMap::new(),
            preview: None,
            rows: Vec::new(),
            rows_width: None,
            highlighted: Progress::default(),
            page: 1,
        };
        browser.stamps = stamps(&browser.entries);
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

    /// Pfad der Auswahl, wenn sie sich im Vollbild als Bild anzeigen lässt.
    pub fn selected_picture(&self) -> Option<PathBuf> {
        (matches!(self.preview, Some(Preview::Picture(_))) || self.is_svg_selected())
            .then(|| self.selected().map(|entry| entry.path.clone()))
            .flatten()
    }

    /// Vollbild der Auswahl, wenn sie eine Textdatei ist.
    pub fn read_selected(&mut self) -> Option<Reader<'_>> {
        Reader::new(self.preview.as_mut()?, &mut self.wrap)
    }

    pub fn is_text_selected(&self) -> bool {
        self.preview.as_ref().is_some_and(Preview::is_text)
    }

    fn is_svg_selected(&self) -> bool {
        self.is_text_selected() && self.selected().is_some_and(|entry| is_svg(&entry.path))
    }

    pub fn go_up(&mut self) {
        if let Some(parent) = self.directory.parent() {
            let origin = self.directory.clone();
            self.change_directory(parent.to_path_buf(), Some(&origin));
        }
    }

    pub fn start_creation(&mut self, kind: NewKind) {
        self.creation = Some(Creation::new(kind));
    }

    pub fn edit_creation(&mut self, edit: impl FnOnce(&mut String)) {
        if let Some(creation) = &mut self.creation {
            edit(&mut creation.name);
            creation.problem = None;
        }
    }

    /// Legt den Eintrag an und wählt ihn aus. Bei ungeeignetem Namen bleibt die Eingabe offen.
    pub fn confirm_creation(&mut self) {
        let Some(mut creation) = self.creation.take() else {
            return;
        };
        if creation.name.is_empty() {
            return;
        }
        match creation.execute(&self.directory) {
            Ok(path) => {
                let offset = self.list.offset();
                self.change_directory(self.directory.clone(), Some(&path));
                *self.list.offset_mut() = offset;
            }
            Err(create::Failure::Name(problem)) => {
                creation.problem = Some(problem);
                self.creation = Some(creation);
            }
            Err(create::Failure::Other(error)) => {
                self.message = Some(format!("Nicht angelegt: {}: {error}", creation.name));
            }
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

    pub fn start_search(&mut self) {
        self.search = Some(Search {
            text: String::new(),
            found: true,
            origin: self.list.selected().unwrap_or(0),
        });
    }

    /// Ändert den Suchtext und springt zum ersten Treffer, ohne Treffer zurück zum Ausgangspunkt.
    pub fn edit_search(&mut self, edit: impl FnOnce(&mut String)) {
        let Some(search) = &mut self.search else {
            return;
        };
        edit(&mut search.text);
        let origin = search.origin;
        let target = if search.text.is_empty() {
            search.found = true;
            None
        } else {
            let query = Query::new(&search.text);
            let target = self.entries.iter().position(|entry| query.matches(entry));
            search.found = target.is_some();
            target
        };
        self.jump_to(target.unwrap_or(origin));
    }

    pub fn accept_search(&mut self) {
        if let Some(search) = self.search.take()
            && !search.text.is_empty()
        {
            self.search_text = search.text;
        }
    }

    pub fn cancel_search(&mut self) {
        if let Some(search) = self.search.take() {
            self.jump_to(search.origin);
        }
    }

    /// Springt zum nächsten Treffer unterhalb der Auswahl, nach dem letzten wieder zum ersten.
    pub fn next_match(&mut self) {
        if self.search_text.is_empty() {
            self.message = Some("Kein Suchtext, Suche mit / beginnen".into());
            return;
        }
        let query = Query::new(&self.search_text);
        let start = self.list.selected().map_or(0, |index| index + 1);
        let count = self.entries.len();
        let target = (start..count)
            .chain(0..start.min(count))
            .find(|&index| query.matches(&self.entries[index]));
        match target {
            Some(index) => self.jump_to(index),
            None => self.message = Some(format!("Kein Treffer für \"{}\"", self.search_text)),
        }
    }

    /// Lädt die Vorschau nur neu, wenn sich die Auswahl ändert.
    fn jump_to(&mut self, index: usize) {
        if self.list.selected() != Some(index) {
            self.select(index);
        }
    }

    /// Bereitet das Löschen der Auswahl vor. Gelöscht wird erst mit `confirm_deletion`.
    pub fn request_deletion(&mut self) {
        let Some(entry) = self.selected() else {
            return;
        };
        if entry.is_parent() {
            self.message = Some("\"..\" lässt sich nicht löschen".into());
            return;
        }
        match Deletion::plan(&entry.path, entry.name.clone()) {
            Ok(deletion) => self.deletion = Some(deletion),
            Err(Failure { path, error, .. }) => {
                self.message = Some(format!("Nicht löschbar: {}: {error}", self.relative(&path)));
            }
        }
    }

    /// Löscht das Vorbereitete.
    pub fn confirm_deletion(&mut self) {
        let Some(deletion) = self.deletion.take() else {
            return;
        };
        let result = deletion.execute();
        self.refresh_after_deletion();
        if let Err(Failure {
            path,
            error,
            deleted,
        }) = result
        {
            self.message = Some(format!(
                "Abbruch nach {deleted} gelöschten Einträgen: {}: {error}",
                self.relative(&path)
            ));
        }
    }

    /// Pfad ab dem aktuellen Verzeichnis, damit in Meldungen Platz für den Fehlertext bleibt.
    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.directory)
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Liest neu und behält die Position in der Liste, damit der nachrückende Eintrag ausgewählt ist.
    fn refresh_after_deletion(&mut self) {
        let index = self.list.selected().unwrap_or(0);
        match list_entries(&self.directory) {
            Ok(entries) => {
                let stamps = stamps(&entries);
                self.adopt(entries, stamps);
                self.select(index.min(self.entries.len().saturating_sub(1)));
            }
            Err(e) => self.message = Some(format!("{}: {e}", self.directory.display())),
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
                let stamps = stamps(&entries);
                if self.directory != directory {
                    self.search_text.clear();
                    self.marks.clear();
                    self.stamps.clone_from(&stamps);
                }
                self.directory = directory;
                self.adopt(entries, stamps);
                self.list = ListState::default();
                self.select(index);
            }
            Err(e) => self.message = Some(format!("{}: {e}", directory.display())),
        }
    }

    /// Solange eine Eingabe läuft, darf sich darunter nichts verschieben.
    pub fn is_busy(&self) -> bool {
        self.deletion.is_some() || self.search.is_some() || self.creation.is_some()
    }

    pub fn is_marked(&self, entry: &Entry) -> bool {
        self.marks.contains_key(&entry.path)
    }

    /// Übernimmt Änderungen im Dateisystem und behält Auswahl und Scrollposition bei.
    pub fn refresh(&mut self, now: Instant) {
        self.marks
            .retain(|_, since| now.saturating_duration_since(*since) < MARK_DURATION);
        let entries = match list_entries(&self.directory) {
            Ok(entries) => entries,
            Err(e) => {
                self.message = Some(format!("{}: {e}", self.directory.display()));
                return;
            }
        };
        let new = stamps(&entries);
        if new == self.stamps {
            return;
        }
        let index = self.list.selected().unwrap_or(0);
        let path = self.selected().map(|entry| entry.path.clone());
        let changed = path
            .as_ref()
            .is_none_or(|path| new.get(path) != self.stamps.get(path));
        // Ist die Auswahl verschwunden, rückt der nächste verbliebene Eintrag nach.
        let target = self.entries[index.min(self.entries.len())..]
            .iter()
            .filter(|old| new.contains_key(&old.path))
            .find_map(|old| entries.iter().position(|entry| entry.path == old.path))
            .unwrap_or(entries.len().saturating_sub(1));
        self.adopt(entries, new);
        if self.entries.get(target).map(|entry| &entry.path) != path.as_ref() {
            self.select(target);
            return;
        }
        self.list.select(Some(target));
        if changed {
            self.reload_preview();
        }
    }

    /// Momentaufnahme, mit der sich Änderungen erkennen lassen, während die Vorschau ausgeliehen ist.
    pub fn probe(&self) -> Probe {
        Probe {
            directory: self.directory.clone(),
            stamps: self.stamps.clone(),
        }
    }

    /// Ersetzt die Einträge des aktuellen Verzeichnisses und markiert neue und geänderte.
    fn adopt(&mut self, entries: Vec<Entry>, stamps: Stamps) {
        let now = Instant::now();
        for entry in entries.iter().filter(|entry| !entry.is_parent()) {
            if stamps.get(&entry.path) != self.stamps.get(&entry.path) {
                self.marks.insert(entry.path.clone(), now);
            }
        }
        self.entries = entries;
        self.stamps = stamps;
    }

    /// Lädt den Inhalt neu. Am Ende einer scrollbaren Vorschau folgt sie dem neuen Ende.
    fn reload_preview(&mut self) {
        let at_end = self.rows_width.is_some()
            && self.rows.len() > self.page
            && self.scroll + self.page >= self.rows.len();
        let scroll = if at_end { usize::MAX } else { self.scroll };
        self.load_preview();
        // Begrenzt wird beim nächsten Umbruch.
        self.scroll = scroll;
    }

    fn select(&mut self, index: usize) {
        self.list
            .select((!self.entries.is_empty()).then_some(index));
        self.load_preview();
    }

    fn load_preview(&mut self) {
        self.preview = self.selected().map(Preview::load);
        self.details = self
            .selected()
            .zip(self.preview.as_ref())
            .map(|(entry, preview)| details::describe(entry, preview));
        self.rows_width = None;
        self.scroll = 0;
    }
}

/// Siehe `Browser::probe`.
pub struct Probe {
    directory: PathBuf,
    stamps: Stamps,
}

impl Probe {
    pub fn has_changed(&self) -> bool {
        list_entries(&self.directory).map_or(true, |entries| stamps(&entries) != self.stamps)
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
    fn fullscreen_leaves_the_preview_unchanged() {
        let (_root, mut browser) = sample();
        assert!(browser.read_selected().is_none());
        browser.move_selection(3);
        browser.preview_rows(3, 10);
        browser.scroll_preview(1);
        let mut reader = browser.read_selected().unwrap();
        reader.visible(80, 20);
        reader.jump_to_end();
        reader.visible(80, 20);
        assert_eq!(browser.scroll, 9);
        assert_eq!(browser.preview_rows(3, 10)[0].text, "Zei");
    }

    #[test]
    fn wrapping_stays_on_for_the_next_file() {
        let (root, mut browser) = sample();
        fs::write(root.path().join("c.txt"), "eins zwei").unwrap();
        browser.reload();
        browser.move_selection(3);
        browser.read_selected().unwrap().toggle_wrap();
        browser.move_selection(1);
        let rows = browser.read_selected().unwrap().visible(5, 5);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn deletes_only_after_confirmation_and_selects_the_next_entry() {
        let (root, mut browser) = sample();
        browser.request_deletion();
        assert!(browser.deletion.is_some());
        assert!(root.path().join("Alpha").exists());
        browser.confirm_deletion();
        assert!(!root.path().join("Alpha").exists());
        assert_eq!(name(&browser), "zoo");
        browser.move_selection(5);
        browser.request_deletion();
        browser.confirm_deletion();
        assert!(!root.path().join("b.txt").exists());
        assert_eq!(name(&browser), "A.bin");
        assert_eq!(browser.message, None);
    }

    fn create(browser: &mut Browser, kind: NewKind, name: &str) {
        browser.start_creation(kind);
        browser.edit_creation(|text| text.push_str(name));
        browser.confirm_creation();
    }

    #[test]
    fn created_entry_is_selected_and_opens() {
        let (root, mut browser) = sample();
        create(&mut browser, NewKind::File, "Übung.txt");
        assert!(browser.creation.is_none());
        assert_eq!(name(&browser), "Übung.txt");
        assert_eq!(browser.open_selected(), Some(root.path().join("Übung.txt")));
        create(&mut browser, NewKind::Directory, "mitte");
        assert_eq!(name(&browser), "mitte");
        browser.open_selected();
        assert_eq!(browser.directory, root.path().join("mitte"));
    }

    #[test]
    fn unsuitable_name_can_be_corrected() {
        let (root, mut browser) = sample();
        create(&mut browser, NewKind::File, "b.txt");
        let creation = browser.creation.as_ref().unwrap();
        assert_eq!(creation.problem, Some("Gibt es schon"));
        assert_eq!(name(&browser), "Alpha");
        browser.edit_creation(|text| text.push('2'));
        assert_eq!(browser.creation.as_ref().unwrap().problem, None);
        browser.confirm_creation();
        assert_eq!(name(&browser), "b.txt2");
        assert!(root.path().join("b.txt2").exists());
    }

    #[test]
    fn empty_name_cancels_and_errors_are_reported() {
        let (root, mut browser) = sample();
        create(&mut browser, NewKind::File, "");
        assert!(browser.creation.is_none());
        assert_eq!(browser.message, None);
        assert_eq!(name(&browser), "Alpha");
        browser.directory = root.path().join("fehlt");
        create(&mut browser, NewKind::File, "neu");
        assert!(browser.creation.is_none());
        let message = browser.message.unwrap();
        assert!(message.starts_with("Nicht angelegt: neu: "));
    }

    fn marked(browser: &Browser) -> Vec<&str> {
        let marked = browser.entries.iter().filter(|e| browser.is_marked(e));
        marked.map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn refresh_keeps_selection_and_marks_changes() {
        let (root, mut browser) = sample();
        browser.move_selection(1);
        let probe = browser.probe();
        // Eigenes Verzeichnis, denn ".." ist sonst das Temp-Verzeichnis, das andere Tests ändern.
        let inner = Browser::new(root.path().join("zoo")).unwrap();
        assert!(!inner.probe().has_changed());
        browser.refresh(Instant::now());
        assert!(marked(&browser).is_empty());

        fs::create_dir(root.path().join("mitte")).unwrap();
        fs::write(root.path().join("A.bin"), [0u8; 9]).unwrap();
        fs::write(root.path().join("Alpha/innen"), "").unwrap();
        assert!(probe.has_changed());
        browser.refresh(Instant::now());
        assert_eq!(name(&browser), "zoo");
        assert_eq!(marked(&browser), ["Alpha", "mitte", "A.bin"]);
        browser.refresh(Instant::now() + MARK_DURATION);
        assert!(marked(&browser).is_empty());
    }

    #[test]
    fn refresh_moves_on_when_the_selection_vanished() {
        let (root, mut browser) = sample();
        browser.move_selection(1);
        fs::remove_dir(root.path().join("Alpha")).unwrap();
        fs::remove_dir(root.path().join("zoo")).unwrap();
        browser.refresh(Instant::now());
        assert_eq!(name(&browser), "A.bin");
        browser.move_selection(1);
        fs::remove_file(root.path().join("b.txt")).unwrap();
        browser.refresh(Instant::now());
        assert_eq!(name(&browser), "A.bin");
    }

    #[test]
    fn refresh_keeps_scroll_position_or_follows_the_end() {
        let (root, mut browser) = sample();
        let path = root.path().join("b.txt");
        browser.move_selection(3);
        browser.preview_rows(20, 10);
        browser.scroll_preview(1);
        fs::write(&path, "neu\n".repeat(60)).unwrap();
        browser.refresh(Instant::now());
        assert_eq!(browser.preview_rows(20, 10)[0].text, "neu");
        assert_eq!(browser.scroll, 9);
        browser.scroll_preview(100);
        fs::write(&path, "neu\n".repeat(80)).unwrap();
        browser.refresh(Instant::now());
        browser.preview_rows(20, 10);
        assert_eq!(browser.scroll, 70);
        fs::write(&path, "kurz").unwrap();
        browser.refresh(Instant::now());
        browser.preview_rows(20, 10);
        assert_eq!(browser.scroll, 0);
    }

    #[test]
    fn refresh_reports_a_vanished_directory_and_keeps_entries() {
        let (root, mut browser) = sample();
        fs::remove_dir_all(root.path()).unwrap();
        browser.refresh(Instant::now());
        assert!(browser.message.is_some());
        assert_eq!(name(&browser), "Alpha");
        fs::create_dir(root.path()).unwrap();
        browser.refresh(Instant::now());
        assert_eq!(name(&browser), "..");
    }

    #[test]
    fn marks_do_not_survive_directory_change() {
        let (root, mut browser) = sample();
        create(&mut browser, NewKind::Directory, "neu");
        assert_eq!(marked(&browser), ["neu"]);
        browser.open_selected();
        browser.go_up();
        assert_eq!(browser.directory, root.path());
        assert!(marked(&browser).is_empty());
    }

    #[test]
    fn parent_entry_cannot_be_deleted() {
        let (_root, mut browser) = sample();
        browser.move_selection(-1);
        browser.request_deletion();
        assert!(browser.deletion.is_none());
        assert!(browser.message.is_some());
    }

    #[test]
    fn failed_deletion_is_reported() {
        let (root, mut browser) = sample();
        browser.request_deletion();
        fs::write(root.path().join("Alpha/neu"), "x").unwrap();
        browser.confirm_deletion();
        assert!(root.path().join("Alpha/neu").exists());
        let message = browser.message.unwrap();
        assert!(message.starts_with("Abbruch nach 0 gelöschten Einträgen: Alpha: "));
    }

    fn type_search(browser: &mut Browser, text: &str) {
        browser.start_search();
        for c in text.chars() {
            browser.edit_search(|text| text.push(c));
        }
    }

    #[test]
    fn search_jumps_while_typing_and_continues_with_next() {
        let (_root, mut browser) = sample();
        browser.move_selection(5);
        assert_eq!(name(&browser), "b.txt");
        type_search(&mut browser, "A");
        assert_eq!(name(&browser), "Alpha");
        browser.accept_search();
        browser.next_match();
        assert_eq!(name(&browser), "A.bin");
        browser.next_match();
        assert_eq!(name(&browser), "Alpha");
    }

    #[test]
    fn search_without_match_or_cancelled_returns_to_origin() {
        let (_root, mut browser) = sample();
        browser.move_selection(1);
        type_search(&mut browser, "bx");
        assert!(!browser.search.as_ref().unwrap().found);
        assert_eq!(name(&browser), "zoo");
        browser.edit_search(|text| {
            text.pop();
        });
        assert_eq!(name(&browser), "A.bin");
        browser.cancel_search();
        assert_eq!(name(&browser), "zoo");
        browser.next_match();
        assert!(browser.message.is_some());
    }

    #[test]
    fn search_text_survives_reload_but_not_directory_change() {
        let (_root, mut browser) = sample();
        type_search(&mut browser, "b.");
        browser.accept_search();
        type_search(&mut browser, "zoo");
        browser.cancel_search();
        browser.reload();
        assert_eq!(browser.search_text, "b.");
        browser.go_up();
        assert_eq!(browser.search_text, "");
    }

    #[test]
    fn svg_is_text_and_picture() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("a.svg"), "<svg/>").unwrap();
        fs::write(root.path().join("b.txt"), "<svg/>").unwrap();
        let mut browser = Browser::new(root.path().to_path_buf()).unwrap();
        let path = root.path().join("a.svg");
        assert_eq!(browser.selected_picture(), Some(path.clone()));
        assert_eq!(browser.open_selected(), Some(path));
        assert_eq!(browser.details.as_ref().unwrap()[0].1, "SVG-Datei");
        browser.move_selection(1);
        assert_eq!(browser.selected_picture(), None);
        assert!(browser.read_selected().is_some());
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
