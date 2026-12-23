mod archive;
mod browser;
mod details;
mod entry;
mod highlight;
mod preview;
mod ui;

use std::{
    env, io,
    path::Path,
    process::Command,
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

fn main() -> io::Result<()> {
    let mut browser = Browser::new(env::current_dir()?)?;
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
        browser.message = None;
        match key.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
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
