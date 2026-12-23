//! Einträge anhand ihres Namens suchen.

use unicode_normalization::UnicodeNormalization;

use crate::entry::Entry;

pub struct Query(String);

impl Query {
    pub fn new(text: &str) -> Self {
        Query(fold(text))
    }

    pub fn matches(&self, entry: &Entry) -> bool {
        !entry.is_parent() && fold(&entry.name).contains(&self.0)
    }
}

/// Gleicht Groß- und Kleinschreibung an und setzt zerlegte Umlaute zusammen, wie macOS sie teils speichert.
fn fold(text: &str) -> String {
    text.nfc().flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;

    fn matches(text: &str, name: &str) -> bool {
        Query::new(text).matches(&Entry {
            path: name.into(),
            name: name.into(),
            kind: EntryKind::File,
        })
    }

    #[test]
    fn matches_anywhere_ignoring_case_and_umlaut_form() {
        assert!(matches("Dow", "Downloads"));
        assert!(matches("dow", "Shutdown"));
        assert!(matches("ÜBER", "u\u{308}bersicht.txt"));
        assert!(matches("u\u{308}ber", "Übersicht.txt"));
        assert!(!matches("Dow", "Dokumente"));
        assert!(!matches(".", ".."));
    }
}
