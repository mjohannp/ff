//! Darstellung im Stil des Norton Commander.
//! Nutzt die Standardfarben des Terminals, Hervorhebung über fett, matt und invertiert.
//! Nur das Syntax-Highlighting verwendet zusätzlich die ANSI-Farben des Terminals.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, Paragraph},
};
use ratatui_image::{Image, protocol::Protocol};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    browser::Browser,
    create::NewKind,
    delete::Deletion,
    details::ROW_COUNT,
    entry::sanitize,
    highlight::Token,
    preview::{FULLSCREEN_HINT, Row, RowStyle},
    reader::Reader,
};

/// Lässt der Verzeichnisliste mindestens sechs sichtbare Einträge.
const MIN_HEIGHT_FOR_DETAILS: u16 = 14;

pub const FULLSCREEN_KEYS: &str = "Leertaste Zurück  q Beenden";
const TEXT_KEYS: &str = "Leertaste Zurück  Enter Editor  u Umbruch  q Beenden";

const HELP: &str = " Enter Öffnen  Esc Zurück  / Suchen  n/N Neu  x Löschen  q Beenden";

pub fn draw(frame: &mut Frame, browser: &mut Browser) {
    let [main, status] = split_status(frame.area());
    let [left, right] =
        Layout::horizontal([Constraint::Ratio(1, 3), Constraint::Ratio(2, 3)]).areas(main);

    // In sehr niedrigen Fenstern hat die Verzeichnisliste Vorrang.
    let details_height = if left.height >= MIN_HEIGHT_FOR_DETAILS {
        ROW_COUNT as u16 + 2
    } else {
        0
    };
    let [list, details] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(details_height)]).areas(left);

    draw_directory(frame, browser, list);
    draw_details(frame, browser, details);
    draw_preview(frame, browser, right);

    draw_status(frame, browser, status);
}

/// Vollbild mit zentriertem Bild. Ohne Bild erscheint nur die unterste Zeile mit `text`.
pub fn draw_picture(frame: &mut Frame, picture: Option<&Protocol>, text: &str) {
    let [main, status] = split_status(frame.area());
    if let Some(picture) = picture {
        let size = picture.size();
        let area = main.centered(
            Constraint::Length(size.width),
            Constraint::Length(size.height),
        );
        frame.render_widget(Image::new(picture), area);
    }
    frame.render_widget(
        Paragraph::new(format!(" {}", sanitize(text))).style(Style::new().dim()),
        status,
    );
}

/// Vollbild mit dem sichtbaren Ausschnitt einer Textdatei.
pub fn draw_text(frame: &mut Frame, reader: &mut Reader, name: &str) {
    let [main, status] = split_status(frame.area());
    let rows = reader.visible(main.width as usize, main.height as usize);
    let lines: Vec<Line> = rows.iter().map(preview_line).collect();
    frame.render_widget(Paragraph::new(lines), main);

    // Die Position bleibt auch in schmalen Fenstern sichtbar, gekürzt wird zuerst der Name.
    let position = format!("  {} ", reader.position());
    let [text_area, position_area] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(position.width() as u16),
    ])
    .areas(status);
    let keys = format!(" {TEXT_KEYS}  ");
    let name_width = (text_area.width as usize).saturating_sub(keys.width());
    let text = format!("{keys}{}", shorten_left(&sanitize(name), name_width));
    let dim = Style::new().dim();
    frame.render_widget(Paragraph::new(text).style(dim), text_area);
    frame.render_widget(Paragraph::new(position).style(dim), position_area);
}

/// Teilt die unterste Zeile ab.
pub fn split_status(area: Rect) -> [Rect; 2] {
    Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area)
}

fn draw_status(frame: &mut Frame, browser: &Browser, area: Rect) {
    let alert = Style::new().bold().reversed();
    let suffix = if browser.deletion.is_some() {
        "  Enter Ja  Esc Nein ".into()
    } else if browser.search.as_ref().is_some_and(|search| !search.found) {
        "  Kein Treffer ".into()
    } else if let Some(problem) = browser.creation.as_ref().and_then(|new| new.problem) {
        format!("  {problem} ")
    } else {
        String::new()
    };
    // Tasten der Rückfrage und Hinweise zur Eingabe bleiben auch in schmalen Fenstern sichtbar.
    let [text_area, suffix_area] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(suffix.width() as u16),
    ])
    .areas(area);

    frame.render_widget(Paragraph::new(suffix).style(alert), suffix_area);

    if let Some(search) = &browser.search {
        draw_input(frame, " /", &search.text, text_area);
        return;
    }
    if let Some(creation) = &browser.creation {
        let label = match creation.kind {
            NewKind::File => " Neue Datei: ",
            NewKind::Directory => " Neues Verzeichnis: ",
        };
        draw_input(frame, label, &creation.name, text_area);
        return;
    }
    let text = match (&browser.deletion, &browser.message) {
        (Some(deletion), _) => {
            Paragraph::new(question(deletion, text_area.width as usize)).style(alert)
        }
        (None, Some(message)) => Paragraph::new(format!(" {}", sanitize(message))).style(alert),
        (None, None) => Paragraph::new(HELP).style(Style::new().dim()),
    };
    frame.render_widget(text, text_area);
}

/// Eingabezeile, gekürzt wird nur der eingegebene Text.
fn draw_input(frame: &mut Frame, label: &str, text: &str, area: Rect) {
    // Eine Spalte bleibt für die Schreibmarke.
    let width = (area.width as usize).saturating_sub(label.width() + 1);
    let input = format!("{label}{}", shorten_left(text, width));
    let column = (input.width() as u16).min(area.width.saturating_sub(1));
    frame.set_cursor_position((area.x + column, area.y));
    frame.render_widget(Paragraph::new(input), area);
}

/// Rückfrage vor dem Löschen, gekürzt wird nur der Name.
fn question(deletion: &Deletion, width: usize) -> String {
    let content = match deletion.content_count() {
        None => String::new(),
        Some(1) => " mit 1 Eintrag".into(),
        Some(n) => format!(" mit {n} Einträgen"),
    };
    let rest = format!("\"{content} endgültig löschen?");
    let name = shorten_left(&deletion.name, width.saturating_sub(rest.width() + 2));
    format!(" \"{name}{rest}")
}

fn draw_directory(frame: &mut Frame, browser: &mut Browser, area: Rect) {
    let title = sanitize(&browser.directory.to_string_lossy());
    let block = panel(title, area);
    let width = block.inner(area).width as usize;
    let items: Vec<ListItem> = browser
        .entries
        .iter()
        .map(|e| {
            let style = match (e.is_hidden(), e.is_dir()) {
                (true, _) => RowStyle::Hidden,
                (_, true) => RowStyle::Directory,
                _ => RowStyle::Text,
            };
            let label = if browser.is_marked(e) {
                with_mark(&e.label(), width)
            } else {
                e.label()
            };
            ListItem::new(label).style(text_style(style))
        })
        .collect();
    let list = List::new(items)
        .block(block)
        .highlight_style(Style::new().not_dim().reversed());
    frame.render_stateful_widget(list, area, &mut browser.list);
}

/// Setzt die Markierung für neue und geänderte Einträge an den rechten Rand.
fn with_mark(label: &str, width: usize) -> String {
    let available = width.saturating_sub(2);
    let mut used = 0;
    let mut text: String = label
        .chars()
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= available
        })
        .collect();
    text.push_str(&" ".repeat(available.saturating_sub(text.width())));
    text + " ●"
}

fn draw_details(frame: &mut Frame, browser: &Browser, area: Rect) {
    let lines: Vec<Line> = browser
        .details
        .iter()
        .flatten()
        .map(|(label, value)| Line::from(format!("{label:<9}{value}")))
        .collect();
    let block = panel("Metadaten".into(), area);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_preview(frame: &mut Frame, browser: &mut Browser, area: Rect) {
    let title = browser.selected().map_or(String::new(), |e| e.name.clone());
    let mut block = panel(title, area);
    let inner = block.inner(area);
    let height = inner.height as usize;

    let total = browser.preview_rows(inner.width as usize, height).len();
    let scroll = browser.scroll;
    let lines: Vec<Line> = browser
        .preview_rows(inner.width as usize, height)
        .iter()
        .skip(scroll)
        .take(height)
        .map(preview_line)
        .collect();

    let percent = if total > height {
        format!(" {} % ", (scroll + height) * 100 / total)
    } else {
        String::new()
    };
    let hint = format!(" {FULLSCREEN_HINT} ");
    // Die Prozentangabe hat Vorrang vor dem Hinweis.
    if browser.is_text_selected() && hint.width() + percent.width() <= inner.width as usize {
        block = block.title_bottom(hint);
    }
    if !percent.is_empty() {
        block = block.title_bottom(Line::from(percent).right_aligned());
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn panel(title: String, area: Rect) -> Block<'static> {
    let title = shorten_left(&title, area.width.saturating_sub(4) as usize);
    let block = Block::bordered().border_type(BorderType::Double);
    if title.is_empty() {
        block
    } else {
        block.title(Line::from(format!(" {title} ")).centered())
    }
}

/// Kürzt vorne, denn das Pfadende ist der aussagekräftige Teil.
fn shorten_left(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut used = 1;
    let mut tail: Vec<char> = text
        .chars()
        .rev()
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect();
    tail.reverse();
    format!("…{}", tail.into_iter().collect::<String>())
}

fn preview_line(row: &Row) -> Line<'static> {
    if row.segments.is_empty() {
        return Line::styled(row.text.clone(), text_style(row.style));
    }
    let mut start = 0;
    let spans = row.segments.iter().map(|&(end, token)| {
        let text = row.text[start..end].to_owned();
        start = end;
        Span::styled(text, token.map_or(Style::new(), token_style))
    });
    Line::from_iter(spans)
}

fn token_style(token: Token) -> Style {
    match token {
        // Das normale Blau ist auf schwarzem Hintergrund kaum lesbar.
        Token::Keyword => Style::new().light_blue(),
        Token::String => Style::new().green(),
        Token::Constant => Style::new().magenta(),
        Token::Name => Style::new().cyan(),
        Token::Comment => Style::new().dim(),
    }
}

fn text_style(style: RowStyle) -> Style {
    match style {
        RowStyle::Text => Style::new(),
        RowStyle::Directory => Style::new().bold(),
        RowStyle::Hidden => Style::new().dim(),
        RowStyle::Notice => Style::new().italic(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    use std::fs;

    fn screen(width: u16, draw: impl FnOnce(&mut Frame)) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, 20)).unwrap();
        terminal.draw(draw).unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect()
    }

    fn browser(root: &tempfile::TempDir) -> Browser {
        fs::write(root.path().join("notizen.txt"), "Zeile\n".repeat(50)).unwrap();
        Browser::new(root.path().to_path_buf()).unwrap()
    }

    #[test]
    fn preview_offers_fullscreen_if_there_is_room() {
        let root = tempfile::tempdir().unwrap();
        let mut browser = browser(&root);
        let wide = screen(80, |frame| draw(frame, &mut browser));
        assert!(wide[18].contains("Leertaste: Vollbild-Vorschau"));
        assert!(wide[18].contains("34 %"));
        let narrow = screen(50, |frame| draw(frame, &mut browser));
        assert!(!narrow[18].contains("Leertaste"));
        assert!(narrow[18].contains("34 %"));
    }

    #[test]
    fn mark_stays_visible_next_to_long_names() {
        assert_eq!(with_mark(" a", 6), " a   ●");
        assert_eq!(with_mark(" abcdefgh", 6), " abc ●");
        assert_eq!(with_mark(" 日本語", 6), " 日  ●");
    }

    #[test]
    fn text_fullscreen_shortens_the_name_before_the_position() {
        let root = tempfile::tempdir().unwrap();
        let mut browser = browser(&root);
        let mut reader = browser.read_selected().unwrap();
        let wide = screen(100, |frame| {
            draw_text(frame, &mut reader, "notizen.txt");
        });
        assert!(wide[0].starts_with("Zeile "));
        assert!(wide[19].contains("notizen.txt"));
        let narrow = screen(80, |frame| {
            draw_text(frame, &mut reader, "notizen.txt");
        });
        assert!(narrow[19].contains("q Beenden  …"));
        assert!(narrow[19].ends_with("Zeile 1-19 von 50 "));
    }
}
