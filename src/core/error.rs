//! Typed errors crossing the port boundaries. Adapters construct them; the
//! application stores them; the binary renders them.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Not a git repository: {0}")]
    NotARepo(String),
    #[error("bare repository has no workdir")]
    BareRepo,
    #[error("git diff failed: {0}")]
    Diff(String),
    #[error("diff exceeds the 8 MiB limit — narrow the filter, or commit or stash some changes")]
    DiffTooLarge,
    #[error("git index failed: {0}")]
    Index(String),
    #[error("git status failed: {0}")]
    Status(String),
    #[error("terminal: {0}")]
    Terminal(String),
}
