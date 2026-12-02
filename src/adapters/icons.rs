//! Icon-set detection: the has-nerd-font cascade (env override, bundled
//! terminals, terminal-config font) plus a cursor-position probe for terminals
//! it does not recognize (Rex). Any failure falls back to Unicode — no tofu.

use std::io::{self, Write};

use crossterm::cursor::{MoveToColumn, RestorePosition, SavePosition, position};
use crossterm::execute;

use crate::core::domain::icons::IconSet;

/// Resolve the icon set for this terminal.
pub fn detect_icon_set() -> IconSet {
    let vars: Vec<(String, String)> = std::env::vars().collect();
    // Rex bundles Symbols Nerd Font in its Ghostty-based renderer as a fallback,
    // so nerd glyphs always render regardless of the user's chosen font.
    if vars.iter().any(|(k, v)| k == "TERM_PROGRAM" && v == "rex") {
        return IconSet::Nerd;
    }
    match has_nerd_font::detect(&vars).detected {
        Some(true) => IconSet::Nerd,
        Some(false) => IconSet::Unicode,
        // Unknown terminal (e.g. Rex): probe the actual glyph rendering.
        None => {
            if probe_nerd_glyph() {
                IconSet::Nerd
            } else {
                IconSet::Unicode
            }
        }
    }
}

/// Best-effort probe: write the Powerline triangle U+E0B0 at column 0 and ask
/// the terminal where the cursor landed. A Nerd-patched font draws it in one
/// cell (cursor at column 1); a fallback usually advances two. Runs before the
/// alternate screen; any error or timeout returns false (Unicode).
fn probe_nerd_glyph() -> bool {
    let mut out = io::stdout();
    if execute!(out, SavePosition, MoveToColumn(0)).is_err() {
        return false;
    }
    if out.write_all("\u{E0B0}".as_bytes()).is_err() || out.flush().is_err() {
        let _ = execute!(out, RestorePosition);
        return false;
    }
    let pos = position();
    // Restore the cursor and erase the probe glyph.
    let _ = execute!(out, RestorePosition, MoveToColumn(0));
    let _ = out.write_all(b" ");
    let _ = out.flush();
    let _ = execute!(out, RestorePosition);
    matches!(pos, Ok((1, _)))
}
