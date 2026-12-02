//! The single-line inline editor state: one line or file note under edit.

use crate::core::domain::annotation::Kind;

/// A single-line inline editor. `line == 0` edits the file-level note; the
/// text is typed as-is and never layout-normalized.
pub(super) struct Editor {
    pub(super) file: String,
    pub(super) line: usize,
    pub(super) kind: Kind,
    pub(super) text: String,
}

impl Editor {
    pub(super) fn open_line(file: String, line: usize, kind: Kind, prefill: String) -> Self {
        Self {
            file,
            line,
            kind,
            text: prefill,
        }
    }

    pub(super) fn open_file(file: String, prefill: String) -> Self {
        Self {
            file,
            line: 0,
            kind: Kind::File,
            text: prefill,
        }
    }

    pub(super) fn is_file_level(&self) -> bool {
        self.line == 0
    }

    pub(super) fn insert(&mut self, c: char) {
        self.text.push(c);
    }

    pub(super) fn backspace(&mut self) {
        self.text.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_editor_stores_target_and_prefill() {
        let ed = Editor::open_line("a.rs".into(), 3, Kind::Added, "old note".into());
        assert_eq!(ed.file, "a.rs");
        assert_eq!(ed.line, 3);
        assert_eq!(ed.kind, Kind::Added);
        assert_eq!(ed.text, "old note");
        assert!(!ed.is_file_level());
    }

    #[test]
    fn file_editor_targets_line_zero() {
        let ed = Editor::open_file("a.rs".into(), String::new());
        assert!(ed.is_file_level());
        assert_eq!(ed.kind, Kind::File);
    }

    #[test]
    fn insert_appends_and_backspace_removes() {
        let mut ed = Editor::open_line("a.rs".into(), 1, Kind::Added, String::new());
        ed.insert('h');
        ed.insert('i');
        assert_eq!(ed.text, "hi");
        ed.backspace();
        assert_eq!(ed.text, "h");
        // Backspace on empty text is a no-op, not a panic.
        ed.backspace();
        ed.backspace();
        assert_eq!(ed.text, "");
    }
}
