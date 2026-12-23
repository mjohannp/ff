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
    delete::Deletion,
    details::ROW_COUNT,
    entry::sanitize,
    highlight::Token,
    preview::{PICTURE_HINT, Row, RowStyle},
};

/// Lässt der Verzeichnisliste mindestens sechs sichtbare Einträge.
const MIN_HEIGHT_FOR_DETAILS: u16 = 14;

const DRY_RUN_MODE: &str = " Testlauf ";

const HELP: &str = " Enter Öffnen  Esc Zurück  Bild↑↓ Vorschau  / Suchen  x Löschen  q Beenden";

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
pub fn draw_picture(frame: &mut Frame, picture: Option<&Protocol>, text: &str, dry_run: bool) {
    let [main, status] = split_status(frame.area());
    if let Some(picture) = picture {
        let size = picture.size();
        let area = main.centered(
            Constraint::Length(size.width),
            Constraint::Length(size.height),
        );
        frame.render_widget(Image::new(picture), area);
    }
    let mode = if dry_run { DRY_RUN_MODE } else { "" };
    let [mode_area, text_area] =
        Layout::horizontal([Constraint::Length(mode.width() as u16), Constraint::Fill(1)])
            .areas(status);
    frame.render_widget(
        Paragraph::new(mode).style(Style::new().bold().reversed()),
        mode_area,
    );
    frame.render_widget(
        Paragraph::new(format!(" {}", sanitize(text))).style(Style::new().dim()),
        text_area,
    );
}

/// Teilt die unterste Zeile ab.
pub fn split_status(area: Rect) -> [Rect; 2] {
    Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area)
}

fn draw_status(frame: &mut Frame, browser: &Browser, area: Rect) {
    let alert = Style::new().bold().reversed();
    let mode = if browser.dry_run { DRY_RUN_MODE } else { "" };
    let suffix = if browser.deletion.is_some() {
        "  Enter Ja  Esc Nein "
    } else if browser.search.as_ref().is_some_and(|search| !search.found) {
        "  Kein Treffer "
    } else {
        ""
    };
    // Tasten der Rückfrage und "Kein Treffer" bleiben auch in schmalen Fenstern sichtbar.
    let [mode_area, text_area, suffix_area] = Layout::horizontal([
        Constraint::Length(mode.width() as u16),
        Constraint::Fill(1),
        Constraint::Length(suffix.width() as u16),
    ])
    .areas(area);

    frame.render_widget(Paragraph::new(mode).style(alert), mode_area);
    frame.render_widget(Paragraph::new(suffix).style(alert), suffix_area);

    if let Some(search) = &browser.search {
        // Zwei Spalten für den Rand und "/", eine für die Schreibmarke.
        let width = (text_area.width as usize).saturating_sub(3);
        let input = format!(" /{}", shorten_left(&search.text, width));
        frame.set_cursor_position((text_area.x + input.width() as u16, text_area.y));
        frame.render_widget(Paragraph::new(input), text_area);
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
    let items: Vec<ListItem> = browser
        .entries
        .iter()
        .map(|e| {
            let style = match (e.is_hidden(), e.is_dir()) {
                (true, _) => RowStyle::Hidden,
                (_, true) => RowStyle::Directory,
                _ => RowStyle::Text,
            };
            ListItem::new(e.label()).style(text_style(style))
        })
        .collect();
    let list = List::new(items)
        .block(block)
        .highlight_style(Style::new().not_dim().reversed());
    frame.render_stateful_widget(list, area, &mut browser.list);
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

    if browser.is_svg_selected() {
        block = block.title_bottom(format!(" {PICTURE_HINT} "));
    }
    if total > height {
        let percent = (scroll + height) * 100 / total;
        block = block.title_bottom(Line::from(format!(" {percent} % ")).right_aligned());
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
