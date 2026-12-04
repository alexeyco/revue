//! Key dispatch: crossterm events -> session use cases and view state.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::core::domain::annotation::Kind;
use crate::core::domain::diff::LineKind;
use crate::core::domain::filter::FilterMode;

use super::popups::Popup;
use super::{Editor, Exit, Pane, Tui};

impl Tui {
    /// Returns Some(exit) when the review should end. A key unbound as typed
    /// retries on the physical key's US command character, so the keymap works
    /// in any keyboard layout; note text is never normalized.
    pub(super) fn on_key(&mut self, key: KeyEvent) -> Option<Exit> {
        let bound = match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => true,
            KeyCode::Char('j')
                if self.editor.is_some() && key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                true
            }
            KeyCode::Char('?') if self.editor.is_none() && self.popup == Popup::Help => true,
            KeyCode::Char(c) if self.editor.is_none() && self.popup == Popup::None => {
                matches!(
                    c,
                    'q' | '?'
                        | '@'
                        | 't'
                        | 'w'
                        | '1'
                        | '2'
                        | 'u'
                        | 'f'
                        | 'F'
                        | 'R'
                        | '<'
                        | '>'
                        | ']'
                        | '['
                        | 'a'
                        | 'A'
                        | 'd'
                        | 'D'
                        | ' '
                ) || (c == 'p' && key.modifiers.contains(KeyModifiers::CONTROL))
            }
            _ => false,
        };
        if let Some(exit) = self.dispatch(key) {
            return Some(exit);
        }
        if !bound
            && (self.editor.is_none() || key.modifiers.contains(KeyModifiers::CONTROL))
            && let KeyCode::Char(c) = key.code
            && let Some(us) = self.layout.command_char(c)
            && us != c
        {
            return self.dispatch(KeyEvent {
                code: KeyCode::Char(us),
                ..key
            });
        }
        None
    }

    fn dispatch(&mut self, key: KeyEvent) -> Option<Exit> {
        // Global quit keys.
        if key.code == KeyCode::Char('q') && self.editor.is_none() && self.popup == Popup::None {
            return Some(Exit {
                send: true,
                message: self.session.delivery(),
            });
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Some(Exit {
                send: false,
                message: String::new(),
            });
        }

        // Editor owns the keyboard.
        if let Some(ed) = self.editor.as_mut() {
            match key.code {
                KeyCode::Esc => self.editor = None,
                // A line break at the caret: shift+enter, ctrl+enter or
                // alt+enter where the terminal reports modifiers (kitty
                // protocol / xterm modifyOtherKeys), ctrl+j (0x0A)
                // everywhere. The set matches pi and opencode.
                KeyCode::Enter
                    if key.modifiers.intersects(
                        KeyModifiers::SHIFT | KeyModifiers::ALT | KeyModifiers::CONTROL,
                    ) =>
                {
                    ed.newline()
                }
                KeyCode::Char('j') if key.modifiers.contains(KeyModifiers::CONTROL) => ed.newline(),
                KeyCode::Enter => {
                    // A terminal that cannot report modifiers (Rex, Apple's
                    // Terminal) sends a plain Return for Shift+Enter; the
                    // locally held Shift key disambiguates it — pi's fallback.
                    if (self.shift_probe)() {
                        ed.newline();
                    } else {
                        self.save_editor_note();
                    }
                }
                KeyCode::Backspace => ed.backspace(),
                KeyCode::Left => ed.left(),
                KeyCode::Right => ed.right(),
                KeyCode::Up => ed.up(),
                KeyCode::Down => ed.down(),
                KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => ed.insert(c),
                _ => {}
            }
            return None;
        }

        // Modal popups.
        match self.popup {
            Popup::List { idx } => {
                let count = self.session.annotations().len();
                match key.code {
                    KeyCode::Esc => self.popup = Popup::None,
                    KeyCode::Down => {
                        self.popup = Popup::List {
                            idx: (idx + 1).min(count.saturating_sub(1)),
                        }
                    }
                    KeyCode::Up => {
                        self.popup = Popup::List {
                            idx: idx.saturating_sub(1),
                        }
                    }
                    KeyCode::Enter => self.jump_to_list_item(idx),
                    _ => {}
                }
                return None;
            }
            Popup::Help => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Char('?')) {
                    self.popup = Popup::None;
                }
                return None;
            }
            Popup::None => {}
        }

        match key.code {
            KeyCode::Char('?') => self.popup = Popup::Help,
            KeyCode::Char('@') => {
                if !self.session.annotations().is_empty() {
                    self.popup = Popup::List { idx: 0 };
                }
            }
            KeyCode::Tab => self.flip_pane(),
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => self.flip_pane(),
            KeyCode::Char('t') => self.show_tree = !self.show_tree,
            KeyCode::Char('w') => self.wrap = !self.wrap,
            KeyCode::Char('1') => {
                self.session.set_mode(FilterMode::Changed);
                self.rebuild_tree();
            }
            KeyCode::Char('2') => {
                self.session.set_mode(FilterMode::All);
                self.rebuild_tree();
            }
            KeyCode::Char('u') => {
                self.session.toggle_untracked();
                self.rebuild_tree();
            }
            KeyCode::Char('f') => {
                self.session.toggle_annotated_only();
                self.rebuild_tree();
            }
            KeyCode::Char('F') => {
                self.session.toggle_hide_reviewed();
                self.rebuild_tree();
            }
            KeyCode::Char('R') => {
                self.session.refresh();
                self.rebuild_tree();
            }
            KeyCode::Char('<') => self.tree_width = self.tree_width.saturating_sub(2).max(16),
            KeyCode::Char('>') => self.tree_width = (self.tree_width + 2).min(60),
            KeyCode::Down => self.move_down(),
            KeyCode::Up => self.move_up(),
            KeyCode::Char(']') => self.jump_hunk(true),
            KeyCode::Char('[') => self.jump_hunk(false),
            KeyCode::Enter => {
                if self.pane == Pane::Tree {
                    self.pane = Pane::Diff;
                    self.cursor = 0;
                } else {
                    self.open_line_editor();
                }
            }
            KeyCode::Char('a') => self.open_line_editor(),
            KeyCode::Char('A') => self.open_file_editor(),
            KeyCode::Char('d') => self.delete_at_cursor(),
            KeyCode::Char('D') => self.delete_file_note(),
            KeyCode::Char(' ') => {
                if let Some(file) = self.tree.selected().map(|s| s.to_string()) {
                    if self.session.is_reviewed(&file) {
                        // Unmark keeps the file selected for another pass.
                        self.session.unmark_reviewed(&file);
                        self.rebuild_tree();
                    } else {
                        let hidden = self.session.hide_reviewed();
                        self.session.mark_reviewed(&file);
                        self.rebuild_tree();
                        // Advance to the next visible file from its top in either
                        // pane; if the mark hid the current one, the next is already
                        // at the same index after the rebuild.
                        if self.tree.len() > 0 {
                            if !hidden {
                                self.tree.next();
                            }
                            self.cursor = 0;
                            self.load_selected();
                        }
                    }
                }
            }
            KeyCode::Esc => {}
            _ => {}
        }
        None
    }

    fn flip_pane(&mut self) {
        self.pane = if self.pane == Pane::Tree {
            Pane::Diff
        } else {
            Pane::Tree
        };
    }

    fn move_down(&mut self) {
        if self.pane == Pane::Tree {
            self.tree.next();
            self.file_switched();
        } else {
            let n = self.diff_lines().count();
            self.cursor = (self.cursor + 1).min(n.saturating_sub(1));
        }
    }

    pub(super) fn move_up(&mut self) {
        if self.pane == Pane::Tree {
            self.tree.prev();
            self.file_switched();
        } else {
            self.cursor = self.cursor.saturating_sub(1);
        }
    }

    /// A file switch (tree move, jump, mode switch): the editor cancels
    /// instead of stranding on a file it no longer names, the diff cursor
    /// resets, and the new selection loads.
    fn file_switched(&mut self) {
        self.editor = None;
        self.cursor = 0;
        self.load_selected();
    }

    /// `]`/`[`: jump to the first line of the next/previous hunk (a run of
    /// added/removed lines). From inside a hunk `[` lands on its start first;
    /// with no hunk in that direction the cursor stays put. Diff pane only.
    fn jump_hunk(&mut self, forward: bool) {
        if self.pane != Pane::Diff {
            return;
        }
        let lines: Vec<_> = self.diff_lines().collect();
        let starts: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(i, l)| {
                l.kind != LineKind::Context && (*i == 0 || lines[*i - 1].kind == LineKind::Context)
            })
            .map(|(i, _)| i)
            .collect();
        let target = if forward {
            starts.iter().find(|&&s| s > self.cursor).copied()
        } else {
            starts.iter().rev().find(|&&s| s < self.cursor).copied()
        };
        if let Some(t) = target {
            self.cursor = t;
        }
    }

    fn cursor_target(&self) -> Option<(String, usize, Kind)> {
        let file = self.tree.selected()?.to_string();
        let line = self.diff_lines().nth(self.cursor)?;
        let (num, kind) = match line.kind {
            LineKind::Removed => (line.old_line?, Kind::Removed),
            LineKind::Added => (line.new_line?, Kind::Added),
            LineKind::Context => (line.new_line?, Kind::Context),
        };
        Some((file, num, kind))
    }

    /// Open the line editor at the diff cursor. Line-scoped keys act from
    /// either pane: from the tree, focus the diff so the line being annotated
    /// is on screen (and a silent no-op never hides behind the pane).
    pub(super) fn open_line_editor(&mut self) {
        self.pane = Pane::Diff;
        if let Some((file, line, kind)) = self.cursor_target() {
            let prefill = self
                .session
                .annotations()
                .get(&file, line, kind)
                .map(|a| a.text.clone())
                .unwrap_or_default();
            self.editor = Some(Editor::open_line(file, line, kind, prefill));
        }
    }

    /// Open the file-level note editor. The note edits in place in the diff
    /// pane, so focus it like `a` — the editor must be visible.
    /// Submit the open editor: store the note and rebuild the rows.
    fn save_editor_note(&mut self) {
        let Some(ed) = self.editor.take() else {
            return;
        };
        if ed.is_file_level() {
            self.session.annotate_file(&ed.file, &ed.text);
        } else {
            self.session
                .annotate_line(&ed.file, ed.line, ed.kind, &ed.text);
        }
        self.rebuild_tree();
    }

    fn open_file_editor(&mut self) {
        self.pane = Pane::Diff;
        if let Some(file) = self.tree.selected() {
            let prefill = self
                .session
                .annotations()
                .get(file, 0, Kind::File)
                .map(|a| a.text.clone())
                .unwrap_or_default();
            self.editor = Some(Editor::open_file(file.to_string(), prefill));
        }
    }

    fn delete_at_cursor(&mut self) {
        // Same rule as `a`: act on the diff-cursor line from either pane,
        // focusing the diff so the deletion is not blind.
        self.pane = Pane::Diff;
        if let Some((file, line, kind)) = self.cursor_target() {
            self.session.delete(&file, line, kind);
            self.rebuild_tree();
        }
    }

    /// `D`: remove the selected file's file-level note (a no-op without
    /// one). Focuses the diff so the removal is visible, like the other
    /// note keys.
    fn delete_file_note(&mut self) {
        self.pane = Pane::Diff;
        if let Some(file) = self.tree.selected().map(|s| s.to_string())
            && self.session.delete(&file, 0, Kind::File)
        {
            self.rebuild_tree();
        }
    }

    /// Jump from the annotation list: select the file, reveal the annotated
    /// line, and close the popup.
    fn jump_to_list_item(&mut self, idx: usize) {
        let target = self
            .session
            .annotations()
            .ordered()
            .nth(idx)
            .map(|a| (a.file.clone(), a.line, a.kind));
        if let Some((file, line, kind)) = target
            && self.tree.select_path(&file)
        {
            self.pane = Pane::Diff;
            self.file_switched();
            self.cursor = self.line_index_of(&file, line, kind).unwrap_or(0);
        }
        self.popup = Popup::None;
    }

    /// The logical line index of (file, line, kind) in the selected file's
    /// diff; file-level notes (line 0) match no line.
    pub(super) fn line_index_of(&self, file: &str, line: usize, kind: Kind) -> Option<usize> {
        if self.tree.selected() != Some(file) {
            return None;
        }
        self.diff_lines().position(|dl| {
            let (num, k) = match dl.kind {
                LineKind::Removed => (dl.old_line, Kind::Removed),
                LineKind::Added => (dl.new_line, Kind::Added),
                LineKind::Context => (dl.new_line, Kind::Context),
            };
            k == kind && num == Some(line)
        })
    }
}
