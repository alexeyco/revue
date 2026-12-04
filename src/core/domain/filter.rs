//! File-view modes (the `1/2` filters). Pure domain.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    Changed,
    All,
}

impl FilterMode {
    /// Statusline label.
    pub fn label(self) -> &'static str {
        match self {
            FilterMode::Changed => "Changed",
            FilterMode::All => "All",
        }
    }
}
