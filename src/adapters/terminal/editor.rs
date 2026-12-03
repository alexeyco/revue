//! The inline editor state: one line or file note under edit. The text may
//! span lines (`shift+enter`); the caret moves within it and every edit
//! applies at the caret. Typed as-is and never layout-normalized.

use crate::core::domain::annotation::Kind;

/// An inline note editor. `line == 0` edits the file-level note.
pub(super) struct Editor {
    pub(super) file: String,
    pub(super) line: usize,
    pub(super) kind: Kind,
    pub(super) text: String,
    /// Caret position as a char index into `text` (0..=chars).
    pub(super) caret: usize,
}

impl Editor {
    pub(super) fn open_line(file: String, line: usize, kind: Kind, prefill: String) -> Self {
        let caret = prefill.chars().count();
        Self {
            file,
            line,
            kind,
            text: prefill,
            caret,
        }
    }

    pub(super) fn open_file(file: String, prefill: String) -> Self {
        Self {
            file,
            line: 0,
            kind: Kind::File,
            caret: prefill.chars().count(),
            text: prefill,
        }
    }

    pub(super) fn is_file_level(&self) -> bool {
        self.line == 0
    }

    pub(super) fn insert(&mut self, c: char) {
        let idx = char_to_byte(&self.text, self.caret);
        self.text.insert(idx, c);
        self.caret += 1;
    }

    /// Break the line at the caret (`shift+enter`).
    pub(super) fn newline(&mut self) {
        self.insert('\n');
    }

    /// Delete the char before the caret; at a line start it joins the lines.
    pub(super) fn backspace(&mut self) {
        if self.caret == 0 {
            return;
        }
        self.caret -= 1;
        let idx = char_to_byte(&self.text, self.caret);
        self.text.remove(idx);
    }

    pub(super) fn left(&mut self) {
        self.caret = self.caret.saturating_sub(1);
    }

    pub(super) fn right(&mut self) {
        self.caret = (self.caret + 1).min(self.text.chars().count());
    }

    /// Move the caret one logical line up/down, keeping the column where the
    /// target line is long enough.
    pub(super) fn up(&mut self) {
        self.move_row(-1);
    }

    pub(super) fn down(&mut self) {
        self.move_row(1);
    }

    fn move_row(&mut self, delta: i32) {
        let (row, col) = self.row_col();
        let rows: Vec<&str> = self.text.split('\n').collect();
        let target = row as i64 + delta as i64;
        if target < 0 || target as usize >= rows.len() {
            return;
        }
        let target = target as usize;
        let col = col.min(rows[target].chars().count());
        let mut caret = rows[..target]
            .iter()
            .map(|r| r.chars().count() + 1)
            .sum::<usize>();
        caret += col;
        self.caret = caret;
    }

    /// The caret as (logical line, column in it).
    fn row_col(&self) -> (usize, usize) {
        let mut row = 0;
        let mut col = 0;
        for (i, ch) in self.text.chars().enumerate() {
            if i == self.caret {
                return (row, col);
            }
            if ch == '\n' {
                row += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        (row, col)
    }
}

/// The byte index of the `ci`-th char of `s` (the end when past it).
fn char_to_byte(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(i, _)| i).unwrap_or(s.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn line_editor(prefill: &str) -> Editor {
        Editor::open_line("a.rs".into(), 3, Kind::Added, prefill.into())
    }

    #[test]
    fn line_editor_stores_target_and_prefill() {
        let ed = line_editor("old note");
        assert_eq!(ed.file, "a.rs");
        assert_eq!(ed.line, 3);
        assert_eq!(ed.kind, Kind::Added);
        assert_eq!(ed.text, "old note");
        assert_eq!(ed.caret, 8, "the prefill puts the caret at the end");
        assert!(!ed.is_file_level());
    }

    #[test]
    fn file_editor_targets_line_zero() {
        let ed = Editor::open_file("a.rs".into(), String::new());
        assert!(ed.is_file_level());
        assert_eq!(ed.kind, Kind::File);
        assert_eq!(ed.caret, 0);
    }

    #[test]
    fn insert_appends_and_backspace_removes() {
        let mut ed = line_editor("");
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

    #[test]
    fn caret_edits_in_the_middle() {
        let mut ed = line_editor("hello world");
        for _ in 0..5 {
            ed.right(); // clamped at the end
        }
        assert_eq!(ed.caret, 11);
        for _ in 0..5 {
            ed.left();
        }
        assert_eq!(ed.caret, 6);
        ed.insert('X');
        assert_eq!(ed.text, "hello Xworld");
        assert_eq!(ed.caret, 7);
        ed.backspace();
        assert_eq!(ed.text, "hello world");
        assert_eq!(ed.caret, 6);
    }

    #[test]
    fn newline_breaks_at_the_caret() {
        let mut ed = line_editor("ab");
        ed.left();
        ed.newline();
        assert_eq!(ed.text, "a\nb");
        assert_eq!(ed.caret, 2, "the caret lands at the new line's start");
        ed.insert('c');
        assert_eq!(ed.text, "a\ncb");
    }

    #[test]
    fn backspace_at_a_line_start_joins_the_lines() {
        let mut ed = line_editor("a\nb");
        ed.left(); // caret 2: the start of "b"
        ed.backspace();
        assert_eq!(ed.text, "ab");
        assert_eq!(ed.caret, 1, "the caret sits where the break was");
    }

    #[test]
    fn up_and_down_keep_the_column_where_it_fits() {
        let mut ed = line_editor("one\ntwo\nthree");
        assert_eq!(ed.caret, 13); // the end of "three"
        ed.up();
        assert_eq!(ed.caret, 7, "column 5 clamps to the end of \"two\"");
        ed.up();
        assert_eq!(ed.caret, 3, "column 3 fits at the end of \"one\"");
        ed.up();
        assert_eq!(ed.caret, 3, "already on the first line: stays");
        ed.down();
        assert_eq!(ed.caret, 7);
        ed.down();
        assert_eq!(ed.caret, 11, "the column carries into \"three\"");
        ed.down();
        assert_eq!(ed.caret, 11, "already on the last line: stays");
    }

    #[test]
    fn left_at_the_start_stays() {
        let mut ed = line_editor("ab");
        ed.left();
        ed.left();
        ed.left();
        assert_eq!(ed.caret, 0);
        assert_eq!(ed.text, "ab");
    }
}
