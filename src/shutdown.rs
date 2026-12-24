//! Beenden durch SIGTERM oder SIGHUP: vorher das Terminal zurückgeben.

use std::{
    io, process,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

use ratatui::crossterm::{cursor::Show, execute};
use signal_hook::{
    consts::{SIGHUP, SIGTERM},
    iterator::Signals,
};

/// Ob `ff` das Terminal gerade selbst nutzt. Während der Editor läuft, gehört es ihm.
static OWNS_TERMINAL: AtomicBool = AtomicBool::new(false);

pub fn set_terminal_owned(owned: bool) {
    OWNS_TERMINAL.store(owned, Ordering::SeqCst);
}

/// Wartet in einem eigenen Thread, damit auch blockierende Vorgänge das Beenden nicht aufhalten.
pub fn watch_signals() -> io::Result<()> {
    let mut signals = Signals::new([SIGTERM, SIGHUP])?;
    thread::spawn(move || {
        if let Some(signal) = signals.forever().next() {
            // Die Sperre verhindert, dass danach noch etwas gezeichnet wird.
            let _stdout = io::stdout().lock();
            if OWNS_TERMINAL.load(Ordering::SeqCst) {
                // Bei SIGHUP kann das Terminal schon weg sein, ein Fehler ist dann ohne Belang.
                let _ = ratatui::try_restore();
                let _ = execute!(io::stdout(), Show);
            }
            process::exit(128 + signal);
        }
    });
    Ok(())
}
