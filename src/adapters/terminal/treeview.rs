//! The explorer's navigation state: the rendered tree rows and the cursor
//! over the navigable files in visual order. Pure view state; directories
//! are never selectable.

use crate::core::domain::tree::{self, TreeRow};

/// Cursor over the file tree. `order` holds only file paths, in visual
/// (top-to-bottom) order, which is the navigation order.
pub(super) struct TreeView {
    rows: Vec<TreeRow>,
    order: Vec<String>,
    idx: usize,
}

impl TreeView {
    pub(super) fn new() -> Self {
        Self {
            rows: Vec::new(),
            order: Vec::new(),
            idx: 0,
        }
    }

    /// Rebuild from the visible file paths, keeping the cursor on a valid file.
    pub(super) fn rebuild(&mut self, paths: Vec<String>) {
        self.rows = tree::build_tree(&paths);
        self.order = tree::file_order(&self.rows);
        if self.idx >= self.order.len() {
            self.idx = self.order.len().saturating_sub(1);
        }
    }

    pub(super) fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    pub(super) fn len(&self) -> usize {
        self.order.len()
    }

    /// Jump straight to a file by index (test seam for direct selection).
    #[cfg(test)]
    pub(super) fn set_idx(&mut self, idx: usize) {
        if !self.order.is_empty() {
            self.idx = idx.min(self.order.len() - 1);
        }
    }

    pub(super) fn selected(&self) -> Option<&str> {
        self.order.get(self.idx).map(|s| s.as_str())
    }

    /// Advance to the next file in visual order, clamped at the end.
    pub(super) fn next(&mut self) {
        if !self.order.is_empty() {
            self.idx = (self.idx + 1).min(self.order.len() - 1);
        }
    }

    pub(super) fn prev(&mut self) {
        self.idx = self.idx.saturating_sub(1);
    }

    /// The row index (directories included) of the selected file.
    pub(super) fn selected_row(&self) -> Option<usize> {
        let path = self.selected()?;
        self.rows.iter().position(|r| !r.is_dir && r.path == path)
    }

    /// Select the file with the given path; true when it is present.
    pub(super) fn select_path(&mut self, path: &str) -> bool {
        match self.order.iter().position(|p| p == path) {
            Some(idx) => {
                self.idx = idx;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rebuild_clamps_the_cursor_to_a_valid_file() {
        let mut view = TreeView::new();
        view.rebuild(paths(&["a.rs", "b.rs", "c.rs"]));
        view.set_idx(2);
        view.rebuild(paths(&["a.rs"]));
        assert_eq!(view.selected(), Some("a.rs"));
        view.rebuild(Vec::new());
        assert_eq!(view.selected(), None);
    }

    #[test]
    fn next_and_prev_clamp_at_the_ends() {
        let mut view = TreeView::new();
        view.rebuild(paths(&["a.rs", "b.rs"]));
        view.next();
        view.next(); // clamped at the last file
        assert_eq!(view.selected(), Some("b.rs"));
        view.prev();
        view.prev(); // clamped at the first file
        assert_eq!(view.selected(), Some("a.rs"));
    }

    #[test]
    fn select_path_finds_and_rejects() {
        let mut view = TreeView::new();
        view.rebuild(paths(&["src/a.rs", "b.rs"]));
        assert!(view.select_path("b.rs"));
        assert_eq!(view.selected(), Some("b.rs"));
        assert!(!view.select_path("missing.rs"));
        assert_eq!(view.selected(), Some("b.rs"));
    }

    #[test]
    fn selected_row_locates_the_file_among_directories() {
        let mut view = TreeView::new();
        view.rebuild(paths(&["src/a.rs", "src/b.rs", "top.rs"]));
        // Rows: src, a.rs, b.rs, top.rs — directories included in the count.
        assert!(view.select_path("top.rs"));
        assert_eq!(view.selected_row(), Some(3));
        assert!(view.select_path("src/a.rs"));
        assert_eq!(view.selected_row(), Some(1));
        view.rebuild(Vec::new());
        assert_eq!(view.selected_row(), None);
    }
}
