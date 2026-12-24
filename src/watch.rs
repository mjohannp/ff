//! Änderungen im Dateisystem durch regelmäßiges Prüfen erkennen.

use std::{
    collections::HashMap,
    fs, io,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

use ratatui::crossterm::event::{self, Event};

use crate::entry::{Entry, EntryKind};

const INTERVAL: Duration = Duration::from_secs(1);

/// Stand der Einträge eines Verzeichnisses, zwei Stände lassen sich vergleichen.
pub type Stamps = HashMap<PathBuf, Stamp>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    kind: EntryKind,
    /// Fehlt, wenn der Eintrag inzwischen verschwunden ist.
    state: Option<(Option<SystemTime>, u64)>,
}

pub fn stamps(entries: &[Entry]) -> Stamps {
    entries
        .iter()
        .map(|entry| {
            let metadata = fs::metadata(&entry.path).or_else(|_| fs::symlink_metadata(&entry.path));
            let stamp = Stamp {
                kind: entry.kind,
                state: metadata.ok().map(|m| (m.modified().ok(), m.len())),
            };
            (entry.path.clone(), stamp)
        })
        .collect()
}

/// Zeitplan der Prüfungen.
pub struct Schedule {
    next: Instant,
}

impl Schedule {
    pub fn new() -> Self {
        Schedule {
            next: Instant::now() + INTERVAL,
        }
    }

    /// Wartet auf eine Eingabe. Liefert `None`, sobald eine Prüfung fällig ist.
    pub fn wait(&self) -> io::Result<Option<Event>> {
        let remaining = self.next.saturating_duration_since(Instant::now());
        // Auch bei gehaltener Taste kommt die Prüfung an die Reihe.
        if remaining.is_zero() || !event::poll(remaining)? {
            return Ok(None);
        }
        event::read().map(Some)
    }

    /// Führt die Prüfung aus und legt die nächste fest.
    pub fn run<T>(&mut self, check: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = check();
        self.next = Instant::now() + pause(start.elapsed());
        result
    }

    pub fn check_soon(&mut self) {
        self.next = Instant::now();
    }
}

/// Langsame Laufwerke sollen die Bedienung nicht dauernd blockieren.
fn pause(duration: Duration) -> Duration {
    (duration * 10).max(INTERVAL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_checks_are_repeated_less_often() {
        assert_eq!(pause(Duration::from_millis(5)), INTERVAL);
        assert_eq!(pause(Duration::from_millis(300)), Duration::from_secs(3));
    }
}
