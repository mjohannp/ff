mod archive;
mod browser;
mod create;
mod delete;
mod details;
mod editor;
mod entry;
mod highlight;
mod picture;
mod preview;
mod reader;
mod search;
mod shutdown;
mod ui;
mod watch;

use std::{
    env,
    ffi::OsStr,
    io::{self, IsTerminal},
    path::{Path, PathBuf},
    process,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};

use browser::Browser;
use create::NewKind;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        cursor::Show,
        event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
};
use reader::Reader;
use watch::Schedule;

fn main() -> io::Result<()> {
    // Ein Parameter wie das frühere --dry-run darf nicht unbemerkt wirkungslos sein.
    if let Some(argument) = env::args_os().nth(1) {
        eprintln!("Unbekannter Parameter: {}", argument.to_string_lossy());
        eprintln!("Aufruf: ff");
        process::exit(2);
    }
    let mut browser = start_browser().unwrap_or_else(|message| fail(&message));
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        fail("ff braucht ein Terminal");
    }
    // Ctrl+C im Editor oder einem daraus gestarteten Befehl darf den Dateimanager nicht beenden.
    signal_hook::flag::register(
        signal_hook::consts::SIGINT,
        Arc::new(AtomicBool::new(false)),
    )?;
    shutdown::watch_signals()?;
    shutdown::set_terminal_owned(true);
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut browser);
    ratatui::restore();
    result
}

/// Öffnet das Startverzeichnis. Die Fehlermeldung nennt dessen Pfad.
fn start_browser() -> Result<Browser, String> {
    let directory = env::current_dir().map_err(|e| {
        // Der Pfad lässt sich nicht ermitteln, die Shell kennt ihn aber meist noch.
        let path = env::var_os("PWD").map_or_else(|| PathBuf::from("."), PathBuf::from);
        format!("{}: {e}", path.display())
    })?;
    Browser::new(directory.clone()).map_err(|e| format!("{}: {e}", directory.display()))
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    process::exit(1);
}

fn run(terminal: &mut DefaultTerminal, browser: &mut Browser) -> io::Result<()> {
    let mut schedule = Schedule::new();
    loop {
        terminal.draw(|frame| ui::draw(frame, browser))?;
        let event = if browser.is_busy() {
            // Die Beobachtung ruht und holt die Prüfung direkt nach der Eingabe nach.
            schedule.check_soon();
            event::read()?
        } else if let Some(event) = schedule.wait()? {
            event
        } else {
            schedule.run(|| browser.refresh(Instant::now()));
            continue;
        };
        let Event::Key(key) = event else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return Ok(());
        }
        if browser.deletion.is_some() {
            match key.code {
                KeyCode::Enter => browser.confirm_deletion(),
                KeyCode::Esc => browser.deletion = None,
                _ => {}
            }
            continue;
        }
        if browser.search.is_some() {
            match key.code {
                KeyCode::Enter => browser.accept_search(),
                KeyCode::Esc => browser.cancel_search(),
                KeyCode::Backspace => browser.edit_search(|text| {
                    text.pop();
                }),
                KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => {
                    browser.edit_search(|text| text.push(c));
                }
                _ => {}
            }
            continue;
        }
        if browser.creation.is_some() {
            match key.code {
                KeyCode::Enter => browser.confirm_creation(),
                KeyCode::Esc => browser.creation = None,
                KeyCode::Backspace => browser.edit_creation(|name| {
                    name.pop();
                }),
                KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => {
                    browser.edit_creation(|name| name.push(c));
                }
                _ => {}
            }
            continue;
        }
        browser.message = None;
        match key.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Char(' ') => {
                if let Some(path) = browser.selected_picture() {
                    match show_picture(terminal, &path)? {
                        Closed::Back => {}
                        Closed::Quit => return Ok(()),
                        Closed::Failed(error) => {
                            browser.message = Some(format!("Bild lässt sich nicht laden: {error}"));
                        }
                    }
                } else {
                    match show_text(terminal, browser, &mut schedule)? {
                        TextClosed::Back => {}
                        TextClosed::Quit => return Ok(()),
                        TextClosed::Edit => open_selected(terminal, browser)?,
                    }
                }
            }
            KeyCode::Char('/') => browser.start_search(),
            KeyCode::Char('s') if !ctrl => browser.next_match(),
            KeyCode::Char('n') if !ctrl => browser.start_creation(NewKind::File),
            KeyCode::Char('N') if !ctrl => browser.start_creation(NewKind::Directory),
            KeyCode::Char('x') if !ctrl => browser.request_deletion(),
            KeyCode::Up => browser.move_selection(-1),
            KeyCode::Down => browser.move_selection(1),
            KeyCode::PageUp => browser.scroll_preview(-1),
            KeyCode::PageDown => browser.scroll_preview(1),
            KeyCode::Esc => browser.go_up(),
            KeyCode::Enter => open_selected(terminal, browser)?,
            _ => {}
        }
    }
}

/// Wechselt in das ausgewählte Verzeichnis oder öffnet die ausgewählte Textdatei im Editor.
fn open_selected(terminal: &mut DefaultTerminal, browser: &mut Browser) -> io::Result<()> {
    let Some(path) = browser.open_selected() else {
        return Ok(());
    };
    let editor = editor::choose(env::var_os("EDITOR"));
    let outcome = edit(terminal, &editor, &path, &browser.directory)?;
    browser.reload();
    if let Err(e) = outcome {
        browser.message = Some(format!(
            "Editor \"{}\" startet nicht: {e}",
            editor.to_string_lossy()
        ));
    }
    Ok(())
}

/// Wie das Vollbild einer Textdatei endete.
enum TextClosed {
    Back,
    Quit,
    Edit,
}

/// Wie das Vollbild eines Bildes endete.
enum Closed {
    Back,
    Quit,
    Failed(String),
}

/// Zeigt ein Bild im Vollbild, bis es geschlossen wird.
fn show_picture(terminal: &mut DefaultTerminal, path: &Path) -> io::Result<Closed> {
    terminal.draw(|frame| ui::draw_picture(frame, None, "Bild wird geladen"))?;
    let picture = match picture::load(path) {
        Ok(picture) => picture,
        Err(e) => return Ok(Closed::Failed(e.to_string())),
    };
    // Fragt das Terminal nach Bildprotokoll und Zeichengröße, die sich seit dem letzten Bild ändern kann.
    let picker = picture::query_terminal();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = format!("{}  {name}", ui::FULLSCREEN_KEYS);

    let closed = loop {
        let [area, _] = ui::split_status(terminal.size()?.into());
        let fitted = if area.is_empty() {
            None
        } else {
            match picture::fit(&picker, &picture, area.as_size()) {
                Ok(fitted) => Some(fitted),
                Err(e) => break Closed::Failed(e.to_string()),
            }
        };
        // Bildreste der vorherigen Größe entfernen.
        terminal.clear()?;
        terminal.draw(|frame| ui::draw_picture(frame, fitted.as_ref(), &text))?;
        if let Some(closed) = wait_for_close()? {
            break closed;
        }
    };
    terminal.clear()?;
    Ok(closed)
}

/// Zeigt die ausgewählte Textdatei im Vollbild, bis es geschlossen wird oder sie verschwindet.
fn show_text(
    terminal: &mut DefaultTerminal,
    browser: &mut Browser,
    schedule: &mut Schedule,
) -> io::Result<TextClosed> {
    let Some((path, name)) = browser.selected().map(|e| (e.path.clone(), e.name.clone())) else {
        return Ok(TextClosed::Back);
    };
    let mut position = None;
    loop {
        let probe = browser.probe();
        let Some(mut reader) = browser.read_selected() else {
            return Ok(TextClosed::Back);
        };
        if let Some(position) = &position {
            reader.restore(position);
        }
        loop {
            terminal.draw(|frame| ui::draw_text(frame, &mut reader, &name))?;
            match schedule.wait()? {
                Some(Event::Key(key)) if key.kind != KeyEventKind::Release => {
                    if let Some(closed) = read_key(&mut reader, key) {
                        return Ok(closed);
                    }
                }
                Some(_) => {}
                None if schedule.run(|| probe.has_changed()) => break,
                None => {}
            }
        }
        position = Some(reader.save());
        browser.refresh(Instant::now());
        // Fehlermeldungen sind nur in der normalen Ansicht sichtbar.
        if browser.message.is_some() || browser.selected().is_none_or(|e| e.path != path) {
            return Ok(TextClosed::Back);
        }
    }
}

/// Verarbeitet eine Taste im Vollbild einer Textdatei.
fn read_key(reader: &mut Reader, key: KeyEvent) -> Option<TextClosed> {
    match closed_by(key) {
        Some(Closed::Quit) => return Some(TextClosed::Quit),
        Some(_) => return Some(TextClosed::Back),
        None => {}
    }
    match key.code {
        KeyCode::Enter => return Some(TextClosed::Edit),
        KeyCode::Up => reader.scroll_lines(-1),
        KeyCode::Down => reader.scroll_lines(1),
        KeyCode::Left => reader.scroll_sideways(-1),
        KeyCode::Right => reader.scroll_sideways(1),
        KeyCode::PageUp => reader.scroll_pages(-1),
        KeyCode::PageDown => reader.scroll_pages(1),
        KeyCode::Home => reader.jump_to_start(),
        KeyCode::End => reader.jump_to_end(),
        KeyCode::Char('u') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            reader.toggle_wrap();
        }
        _ => {}
    }
    None
}

/// Tasten, die jedes Vollbild schließen.
fn closed_by(key: KeyEvent) -> Option<Closed> {
    match key.code {
        KeyCode::Char(' ') | KeyCode::Esc => Some(Closed::Back),
        KeyCode::Char('q') => Some(Closed::Quit),
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(Closed::Quit),
        _ => None,
    }
}

/// Liefert `None`, wenn sich die Fenstergröße geändert hat.
fn wait_for_close() -> io::Result<Option<Closed>> {
    loop {
        match event::read()? {
            Event::Resize(..) => return Ok(None),
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                if let Some(closed) = closed_by(key) {
                    return Ok(Some(closed));
                }
            }
            _ => {}
        }
    }
}

/// Gibt das Terminal an den Editor ab und übernimmt es danach wieder.
/// Äußerer Fehler: Terminal defekt. Innerer Fehler: Editor nicht startbar.
fn edit(
    terminal: &mut DefaultTerminal,
    editor: &OsStr,
    file: &Path,
    directory: &Path,
) -> io::Result<io::Result<()>> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, Show)?;
    shutdown::set_terminal_owned(false);
    let outcome = editor::open(editor, file, directory);
    shutdown::set_terminal_owned(true);
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    terminal.clear()?;
    Ok(outcome)
}
