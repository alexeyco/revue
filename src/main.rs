//! Composition root: the single wiring location. Builds the git2 adapter,
//! opens the session through the GitPort, runs the terminal adapter, and emits
//! the delivery message on a send-intent exit. No business rules live here.

mod adapters;
mod core;

use std::process::ExitCode;

use adapters::git::GitAdapter;
use adapters::terminal::{Scheme, Tui};
use core::application::session::Session;

/// Exit codes the wrapper distinguishes: 0 send, 3 discard, 1 error.
fn main() -> ExitCode {
    let mut cwd = ".".to_string();
    let mut scheme = Scheme::Dark;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--scheme" {
            if let Some(v) = args.next() {
                scheme = parse_scheme(&v);
            }
        } else if let Some(v) = arg.strip_prefix("--scheme=") {
            scheme = parse_scheme(v);
        } else {
            cwd = arg;
        }
    }

    let git = match GitAdapter::discover(&cwd) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("revue: {}", e);
            return ExitCode::from(1);
        }
    };
    let session = match Session::open(Box::new(git)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("revue: {}", e);
            return ExitCode::from(1);
        }
    };

    let icons = adapters::icons::detect_icon_set();
    let mut tui = Tui::new(
        session,
        icons,
        Box::new(adapters::syntax::SyntaxAdapter::new()),
        Box::new(adapters::layout::LayoutAdapter::new()),
        scheme,
    );
    match tui.run() {
        Ok(exit) if exit.send => {
            write_message(&exit.message);
            ExitCode::SUCCESS
        }
        Ok(_) => ExitCode::from(3),
        Err(e) => {
            eprintln!("revue: {}", e);
            ExitCode::from(1)
        }
    }
}

fn parse_scheme(v: &str) -> Scheme {
    if v.eq_ignore_ascii_case("light") {
        Scheme::Light
    } else {
        Scheme::Dark
    }
}

/// Write the delivery message to the file the wrapper named in REVUE_MSG_FILE;
/// fall back to stdout when unset (manual runs).
fn write_message(message: &str) {
    use std::io::Write;
    match std::env::var("REVUE_MSG_FILE") {
        Ok(path) => {
            if let Ok(mut f) = std::fs::File::create(&path) {
                let _ = f.write_all(message.as_bytes());
            }
        }
        Err(_) => {
            let mut stdout = std::io::stdout();
            let _ = stdout.write_all(message.as_bytes());
            let _ = stdout.flush();
        }
    }
}
