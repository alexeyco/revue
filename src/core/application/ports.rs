//! Outbound ports: capabilities the application needs, not technologies.
//! Adapters (git2, the line lexer) implement these; the core never imports them.

use crate::core::domain::syntax::Role;
use crate::core::error::Error;

/// Read-only access to the repository snapshot.
#[cfg_attr(test, mockall::automock)]
pub trait GitPort {
    /// Repository root (absolute path).
    fn root(&self) -> Result<String, Error>;
    /// Full-context unified diff of the working tree vs HEAD (staged + unstaged).
    fn changed_diff(&self) -> Result<String, Error>;
    /// All tracked file paths (relative to the root), sorted.
    fn tracked_files(&self) -> Result<Vec<String>, Error>;
    /// Untracked, non-ignored file paths (relative to the root).
    fn untracked(&self) -> Result<Vec<String>, Error>;
    /// Read a file's text; `Ok(None)` when missing or over the read limit.
    fn read_file(&self, path: &str) -> Result<Option<String>, Error>;
}

/// Syntax highlighting: turn a file's lines into per-line role-colored spans.
#[cfg_attr(test, mockall::automock)]
pub trait SyntaxPort {
    /// Highlight `lines` for the file at `path`. Returns one span list per line;
    /// unknown extensions use a generic lexer; oversized files yield `Plain`.
    // mockall's automock needs a named lifetime for the nested reference.
    #[expect(clippy::needless_lifetimes)]
    fn highlight<'a>(&self, path: &str, lines: &[&'a str]) -> Vec<Vec<(Role, String)>>;
}

/// Keyboard-layout normalization: the command character on the same physical
/// key in the US layout, for a character typed in the active layout.
#[cfg_attr(test, mockall::automock)]
pub trait LayoutPort {
    /// `None` when the active layout gives no physical-key equivalent.
    fn command_char(&mut self, typed: char) -> Option<char>;
}
