//! Outbound ports: capabilities the application needs, not technologies.
//! Adapters (git2, syntect) implement these; the core never imports them.

use crate::core::domain::syntax::Role;

/// Read-only access to the repository snapshot.
#[cfg_attr(test, mockall::automock)]
pub trait GitPort {
    /// Repository root (absolute path).
    fn root(&self) -> Result<String, String>;
    /// Full-context unified diff of the working tree vs the index.
    fn unstaged_diff(&self) -> Result<String, String>;
    /// Full-context unified diff of the index vs HEAD (staged changes).
    fn staged_diff(&self) -> Result<String, String>;
    /// All tracked file paths (relative to the root), sorted.
    fn tracked_files(&self) -> Result<Vec<String>, String>;
    /// Untracked, non-ignored file paths (relative to the root).
    fn untracked(&self) -> Result<Vec<String>, String>;
    /// Read a file's text; `Ok(None)` when missing or over the read limit.
    fn read_file(&self, path: &str) -> Result<Option<String>, String>;
}

/// Syntax highlighting: turn a file's lines into per-line role-colored spans.
#[cfg_attr(test, mockall::automock)]
pub trait SyntaxPort {
    /// Highlight `lines` for the file at `path`. Returns one span list per line;
    /// unknown extensions use a generic lexer; oversized files yield `Plain`.
    fn highlight(&self, path: &str, lines: &[String]) -> Vec<Vec<(Role, String)>>;
}
