//! Syntax-Highlighting: Textzeilen der Reihe nach in farbige Abschnitte zerlegen.

use std::{path::Path, sync::LazyLock};

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

/// Ab der ersten längeren Zeile endet das Highlighting, sonst blockiert z. B. minimiertes JavaScript.
const MAX_LINE_CHARS: usize = 5_000;

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Keyword,
    String,
    Constant,
    /// Typen, Funktionsnamen, Überschriften, Schlüssel und Tags.
    Name,
    Comment,
}

/// Abschnitt einer Zeile: Endposition in Byte und Art, `None` für normalen Text.
pub type Segment = (usize, Option<Token>);

/// Schlüssel, auch wenn sie als Zeichenkette geschrieben sind.
static KEYS: LazyLock<[Scope; 2]> = LazyLock::new(|| {
    ["meta.tag.key.toml", "meta.mapping.key.json"]
        .map(|scope| Scope::new(scope).expect("gültiger Scope"))
});

/// Die erste passende Regel gilt, daher stehen Ausnahmen vor dem allgemeinen Fall.
static RULES: LazyLock<Vec<(Scope, Option<Token>)>> = LazyLock::new(|| {
    [
        // Code innerhalb von Zeichenketten zählt nicht als Zeichenkette.
        ("meta.interpolation", None),
        ("comment", Some(Token::Comment)),
        ("string", Some(Token::String)),
        ("constant", Some(Token::Constant)),
        ("keyword.name.ini", Some(Token::Name)),
        ("keyword.operator.word", Some(Token::Keyword)),
        ("keyword.operator", None),
        ("keyword", Some(Token::Keyword)),
        ("storage", Some(Token::Keyword)),
        ("entity.name.function", Some(Token::Name)),
        ("entity.name.type", Some(Token::Name)),
        ("entity.name.class", Some(Token::Name)),
        ("entity.name.struct", Some(Token::Name)),
        ("entity.name.enum", Some(Token::Name)),
        ("entity.name.union", Some(Token::Name)),
        ("entity.name.trait", Some(Token::Name)),
        ("entity.name.interface", Some(Token::Name)),
        ("entity.name.impl", Some(Token::Name)),
        ("entity.name.tag", Some(Token::Name)),
        ("entity.name.table", Some(Token::Name)),
        // Bei unterstrichenen Überschriften ist nur die Linie gekennzeichnet, nicht der Text.
        ("markup.heading.1.setext", None),
        ("markup.heading.2.setext", None),
        ("markup.heading", Some(Token::Name)),
        ("entity.other.inherited-class", Some(Token::Name)),
        ("support.type.property-name", None),
        ("support.type", Some(Token::Name)),
        ("support.class", Some(Token::Name)),
        ("support.function", Some(Token::Name)),
        ("support.macro", Some(Token::Name)),
        ("variable.function", Some(Token::Name)),
    ]
    .into_iter()
    .map(|(scope, token)| (Scope::new(scope).expect("gültiger Scope"), token))
    .collect()
});

#[derive(Debug)]
pub struct Highlighter {
    state: ParseState,
    stack: ScopeStack,
    /// Ergebnisse der bisher zerlegten Zeilen, damit ein Neuumbruch nichts erneut zerlegt.
    lines: Vec<Vec<Segment>>,
    finished: bool,
}

impl Highlighter {
    /// Liefert `None`, wenn die Sprache nicht erkannt wird.
    pub fn new(path: &Path, content: &str) -> Option<Self> {
        let syntax = find_syntax(path, content)?;
        Some(Highlighter {
            state: ParseState::new(syntax),
            stack: ScopeStack::new(),
            lines: Vec::new(),
            finished: false,
        })
    }

    /// Zerlegt die Zeile `index`. Zeilen sind lückenlos ab 0 abzurufen, Wiederholungen sind erlaubt.
    /// Liefert `None`, sobald das Highlighting endet.
    pub fn line(&mut self, index: usize, text: &str) -> Option<&[Segment]> {
        if index == self.lines.len() && !self.finished {
            match self.parse(text) {
                Some(segments) => self.lines.push(segments),
                None => self.finished = true,
            }
        }
        self.lines.get(index).map(Vec::as_slice)
    }

    fn parse(&mut self, text: &str) -> Option<Vec<Segment>> {
        if is_too_long(text) {
            return None;
        }
        // Die Sprachdefinitionen erwarten ein Zeilenende.
        let operations = self
            .state
            .parse_line(&format!("{text}\n"), &SYNTAXES)
            .ok()?;
        let mut segments: Vec<Segment> = Vec::new();
        let mut start = 0;
        for (position, operation) in &operations {
            let end = (*position).min(text.len());
            if end > start {
                segments.push((end, token(&self.stack)));
                start = end;
            }
            self.stack.apply(operation).ok()?;
        }
        if text.len() > start {
            segments.push((text.len(), token(&self.stack)));
        }
        Some(segments)
    }
}

fn is_too_long(line: &str) -> bool {
    line.chars().nth(MAX_LINE_CHARS).is_some()
}

fn find_syntax(path: &Path, content: &str) -> Option<&'static SyntaxReference> {
    let by_name = |name: Option<&std::ffi::OsStr>| {
        name.and_then(|name| SYNTAXES.find_syntax_by_extension(&name.to_string_lossy()))
    };
    by_name(path.file_name())
        .or_else(|| by_name(path.extension()))
        .or_else(|| {
            let first = content.lines().next().filter(|line| !is_too_long(line))?;
            SYNTAXES.find_syntax_by_first_line(first)
        })
        .filter(|syntax| syntax.name != "Plain Text")
}

/// Der innerste Scope mit passender Regel bestimmt die Art, Schlüssel haben Vorrang.
fn token(stack: &ScopeStack) -> Option<Token> {
    let scopes = stack.as_slice();
    if scopes
        .iter()
        .any(|scope| KEYS.iter().any(|key| key.is_prefix_of(*scope)))
    {
        return Some(Token::Name);
    }
    scopes
        .iter()
        .rev()
        .find_map(|scope| {
            RULES
                .iter()
                .find(|(prefix, _)| prefix.is_prefix_of(*scope))
                .map(|(_, token)| *token)
        })
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token_of(path: &str, content: &str, part: &str) -> Option<Token> {
        let mut highlighter = Highlighter::new(Path::new(path), content).unwrap();
        for (index, line) in content.lines().enumerate() {
            let segments = highlighter.line(index, line).unwrap();
            if let Some(start) = line.find(part) {
                return segments.iter().find(|(end, _)| *end > start).unwrap().1;
            }
        }
        panic!("{part} fehlt");
    }

    #[test]
    fn recognizes_tokens() {
        let code = "// Notiz\nfn main() { let x = \"Text\"; foo(42); }\n/* a\nb */ struct Punkt;";
        let of = |part| token_of("a.rs", code, part);
        assert_eq!(of("Notiz"), Some(Token::Comment));
        assert_eq!(of("fn"), Some(Token::Keyword));
        assert_eq!(of("main"), Some(Token::Name));
        assert_eq!(of("Text"), Some(Token::String));
        assert_eq!(of("42"), Some(Token::Constant));
        assert_eq!(of("="), None);
        assert_eq!(of("b */"), Some(Token::Comment));
        assert_eq!(of("Punkt"), Some(Token::Name));
    }

    #[test]
    fn recognizes_headings_keys_and_tags() {
        let name = Some(Token::Name);
        assert_eq!(token_of("a.md", "# Titel **fett**\nText", "fett"), name);
        assert_eq!(token_of("a.md", "# Titel\nText", "Text"), None);
        assert_eq!(token_of("a.md", "Titel\n===", "==="), None);
        assert_eq!(token_of("a.toml", "[paket]\n", "paket"), name);
        assert_eq!(token_of("a.toml", "name = \"ff\"", "name"), name);
        assert_eq!(token_of("a.toml", "\"name\" = \"ff\"", "name"), name);
        assert_eq!(token_of("a.yaml", "name: ff", "name"), name);
        assert_eq!(token_of("a.ini", "name=ff", "name"), name);
        let json = "{\"name\": \"ff\"}";
        assert_eq!(token_of("a.json", json, "name"), name);
        assert_eq!(token_of("a.json", json, "ff"), Some(Token::String));
        assert_eq!(token_of("a.html", "<div>Text</div>", "div"), name);
        assert_eq!(token_of("a.html", "<div>Text</div>", "Text"), None);
    }

    #[test]
    fn detects_language_by_name_extension_or_first_line() {
        let name = |path: &str, content| find_syntax(Path::new(path), content).map(|s| &*s.name);
        assert_eq!(name("Makefile", ""), Some("Makefile"));
        assert_eq!(name("a.toml", ""), Some("TOML"));
        assert_eq!(name("a.json", ""), Some("JSON"));
        assert_eq!(name("README.md", ""), Some("Markdown"));
        assert_eq!(name("skript", "#!/bin/bash\n"), name("skript.bash", ""));
        assert!(name("skript", "#!/bin/bash\n").is_some());
        assert_eq!(name("notiz", "Hallo"), None);
        assert_eq!(name("notiz.txt", "Hallo"), None);
    }

    #[test]
    fn stops_at_overlong_line() {
        let long = format!("let a = {};", "1".repeat(MAX_LINE_CHARS));
        let mut highlighter = Highlighter::new(Path::new("a.js"), "").unwrap();
        assert!(highlighter.line(0, "let a = 1;").is_some());
        assert!(highlighter.line(1, &long).is_none());
        assert!(highlighter.line(1, "let a = 1;").is_none());
        assert!(highlighter.line(0, "let a = 1;").is_some());
    }
}
