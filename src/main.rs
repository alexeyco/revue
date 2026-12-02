//! Composition root: the single wiring location. Builds the git2 adapter,
//! opens the session through the GitPort, runs the terminal adapter, and emits
//! the delivery message on a send-intent exit. No business rules live here.

use std::process::ExitCode;

use anyhow::Context;
use clap::Parser;

use revue::adapters;
use revue::adapters::git::GitAdapter;
use revue::adapters::terminal::{Scheme, Tui};
use revue::core::application::session::Session;

/// Exit codes the wrapper distinguishes: 0 send, 3 discard, 1 error.
fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("revue: {e:#}");
            ExitCode::from(1)
        }
    }
}

#[derive(Parser)]
#[command(
    name = "revue",
    version,
    about = "Review a repository's changes and deliver the notes to the agent"
)]
struct Cli {
    /// Repository directory to review (default: the current directory).
    repo: Option<String>,
    /// Terminal color scheme.
    #[arg(long, value_enum, default_value = "dark", ignore_case = true)]
    scheme: Scheme,
}

fn run() -> anyhow::Result<ExitCode> {
    let cli = Cli::parse();
    let git = GitAdapter::discover(cli.repo.as_deref().unwrap_or("."))?;
    let session = Session::open(Box::new(git))?;

    let icons = adapters::icons::detect_icon_set();
    let mut tui = Tui::new(
        session,
        icons,
        Box::new(adapters::syntax::SyntaxAdapter::new()),
        Box::new(adapters::layout::LayoutAdapter::new()),
        cli.scheme,
    );
    let exit = tui.run()?;
    if exit.send {
        write_message(&exit.message).context("failed to write the delivery message")?;
        return Ok(ExitCode::SUCCESS);
    }
    Ok(ExitCode::from(3))
}

/// Write the delivery message to the file the wrapper named in REVUE_MSG_FILE;
/// fall back to stdout when unset (manual runs). A failed write is an error
/// exit: the wrapper must not mistake a lost message for a clean send.
fn write_message(message: &str) -> std::io::Result<()> {
    use std::io::Write;
    match std::env::var("REVUE_MSG_FILE") {
        Ok(path) => write_file(&path, message),
        Err(_) => {
            let mut stdout = std::io::stdout();
            stdout.write_all(message.as_bytes())?;
            stdout.flush()
        }
    }
}

fn write_file(path: &str, message: &str) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::File::create(path)?.write_all(message.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn scheme_defaults_to_dark_and_repo_to_cwd() {
        let cli = Cli::try_parse_from(["revue"]).unwrap();
        assert_eq!(cli.scheme, Scheme::Dark);
        assert_eq!(cli.repo.as_deref(), None);
    }

    #[test]
    fn scheme_flag_and_positional_repo() {
        let cli = Cli::try_parse_from(["revue", "--scheme", "light", "/repo"]).unwrap();
        assert_eq!(cli.scheme, Scheme::Light);
        assert_eq!(cli.repo.as_deref(), Some("/repo"));
    }

    #[test]
    fn scheme_equals_form_is_case_insensitive() {
        let cli = Cli::try_parse_from(["revue", "--scheme=LIGHT"]).unwrap();
        assert_eq!(cli.scheme, Scheme::Light);
    }

    #[test]
    fn unknown_scheme_is_a_usage_error() {
        assert!(Cli::try_parse_from(["revue", "--scheme", "nope"]).is_err());
        // A missing value errors too instead of silently defaulting.
        assert!(Cli::try_parse_from(["revue", "--scheme"]).is_err());
    }

    #[test]
    fn write_file_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("msg");
        write_file(path.to_str().unwrap(), "hello").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "hello");
    }

    #[test]
    fn write_file_failure_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        // A directory cannot be created as a file.
        assert!(write_file(dir.path().to_str().unwrap(), "x").is_err());
    }
}
