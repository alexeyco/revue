//! File-view modes (the `1/2/3` filters). Pure domain.

// `Staged` and `All` are constructed when the mode filters land (next batch);
// the statusline already renders the active mode.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    Unstaged,
    Staged,
    All,
}

impl FilterMode {
    /// Statusline label.
    pub fn label(self) -> &'static str {
        match self {
            FilterMode::Unstaged => "Unstaged",
            FilterMode::Staged => "Staged",
            FilterMode::All => "All",
        }
    }
}
