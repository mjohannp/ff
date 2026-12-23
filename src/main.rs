mod archive;
mod browser;
mod delete;
mod details;
mod entry;
mod highlight;
mod preview;
mod search;
mod ui;

use std::{
    env, io,
    path::Path,
    process::{self, Command},
    sync::{Arc, atomic::AtomicBool},
};

use browser::Browser;
use ratatui::{
    DefaultTerminal,
    crossterm::{
        cursor::Show,
        event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
};

const EDITOR: &str = "vi";
const DRY_RUN: &str = "--dry-run";

fn main() -> io::Result<()> {
    let mut dry_run = false;
    for argument in env::args_os().skip(1) {
        // Ein Tippfehler darf nicht unbemerkt zum echten Löschen führen.
        if argument != DRY_RUN {
            eprintln!("Unbekannter Parameter: {}", argument.to_string_lossy());
            eprintln!("Aufruf: ff [{DRY_RUN}]");
            process::exit(2);
        }
        dry_run = true;
    }
    let mut browser = Browser::new(env::current_dir()?, dry_run)?;
    // Ctrl+C in einem aus vi gestarteten Befehl darf den Dateimanager nicht beenden.
    signal_hook::flag::register(
        signal_hook::consts::SIGINT,
        Arc::new(AtomicBool::new(false)),
    )?;
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut browser);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, browser: &mut Browser) -> io::Result<()> {
    loop {
        terminal.draw(|frame| ui::draw(frame, browser))?;
        let Event::Key(key) = event::read()? else {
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
        browser.message = None;
        if !matches!(key.code, KeyCode::PageUp | KeyCode::PageDown) {
            browser.close_dry_run_list();
        }
        match key.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Char('/') => browser.start_search(),
            KeyCode::Char('n') if !ctrl => browser.next_match(),
            KeyCode::Char('x') if !ctrl => browser.request_deletion(),
            KeyCode::Up => browser.move_selection(-1),
            KeyCode::Down => browser.move_selection(1),
            KeyCode::PageUp => browser.scroll_preview(-1),
            KeyCode::PageDown => browser.scroll_preview(1),
            KeyCode::Esc => browser.go_up(),
            KeyCode::Enter => {
                if let Some(path) = browser.open_selected() {
                    let outcome = edit(terminal, &path, &browser.directory)?;
                    browser.reload();
                    if let Err(e) = outcome {
                        browser.message = Some(format!("{EDITOR} startet nicht: {e}"));
                    }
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
    file: &Path,
    directory: &Path,
) -> io::Result<io::Result<()>> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, Show)?;
    let outcome = Command::new(EDITOR)
        .arg(file)
        .current_dir(directory)
        .status()
        .map(|_| ());
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    terminal.clear()?;
    Ok(outcome)
}
