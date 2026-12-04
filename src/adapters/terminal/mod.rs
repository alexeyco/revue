//! Inbound terminal adapter: crossterm events -> session use cases, ratatui
//! rendering. Holds view state only; business rules live in the session.

mod diff;
mod editor;
mod explorer;
mod keys;
mod palette;
mod popups;
mod statusline;
mod treeview;
mod wrap;

pub use palette::{Palette, Scheme, palette};

use std::io;
use std::time::Duration;

use crossterm::event::{
    self, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
    supports_keyboard_enhancement,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::core::application::ports::{LayoutPort, SyntaxPort};
use crate::core::application::session::Session;
use crate::core::domain::diff::DiffLine;
use crate::core::domain::icons::IconSet;
use crate::core::domain::syntax::Role;
use crate::core::error::Error;

use diff::DiffCache;
use editor::Editor;
use popups::Popup;
use treeview::TreeView;

/// How the review ended.
pub struct Exit {
    pub send: bool,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pane {
    Tree,
    Diff,
}

pub struct Tui {
    session: Session,
    icons: IconSet,
    pal: Palette,
    syntax: Box<dyn SyntaxPort>,
    layout: Box<dyn LayoutPort>,
    highlighted: Vec<Vec<(Role, String)>>,
    hl_key: Option<(String, u64)>,
    tree: TreeView,
    num_width: usize,
    pane: Pane,
    cursor: usize,
    tree_width: u16,
    show_tree: bool,
    wrap: bool,
    editor: Option<Editor>,
    popup: Popup,
    diff_cache: DiffCache,
    /// Probe for the locally held Shift key — the fallback Enter
    /// disambiguation in the editor. A field so tests can pin it.
    shift_probe: fn() -> bool,
}

impl Tui {
    pub fn new(
        session: Session,
        icons: IconSet,
        syntax: Box<dyn SyntaxPort>,
        layout: Box<dyn LayoutPort>,
        scheme: Scheme,
    ) -> Self {
        let mut tui = Self {
            session,
            icons,
            pal: palette(scheme),
            syntax,
            layout,
            highlighted: Vec::new(),
            hl_key: None,
            tree: TreeView::new(),
            num_width: 3,
            pane: Pane::Tree,
            cursor: 0,
            tree_width: 30,
            show_tree: true,
            wrap: true,
            editor: None,
            popup: Popup::None,
            diff_cache: DiffCache::new(),
            shift_probe: crate::adapters::layout::shift_held,
        };
        tui.rebuild_tree();
        tui
    }

    /// Rebuild the tree from the visible files (mode + tree filters), keeping
    /// the cursor on a valid file. A snapshot reload or file change cancels
    /// the editor so it never strands on a file it no longer names.
    fn rebuild_tree(&mut self) {
        self.editor = None;
        let paths: Vec<String> = self
            .session
            .visible_files()
            .iter()
            .map(|f| f.path.clone())
            .collect();
        self.tree.rebuild(paths);
        self.session.ensure_all_loaded();
        self.refresh_num_width();
        self.load_selected();
    }

    /// Gutter width from the longest displayed file (min 3), recomputed at
    /// start / mode switch / refresh so the column is stable across files.
    fn refresh_num_width(&mut self) {
        let max_ln = self
            .session
            .visible_files()
            .iter()
            .flat_map(|f| f.lines())
            .filter_map(|l| l.new_line.or(l.old_line))
            .max()
            .unwrap_or(0);
        self.num_width = max_ln.to_string().len().max(3);
    }

    /// Lazily load the selected file's content (all mode) and highlight it,
    /// caching by (file, snapshot version) so annotations/navigation do not
    /// re-highlight unchanged content.
    fn load_selected(&mut self) {
        if let Some(path) = self.selected_file().map(|s| s.to_string()) {
            self.session.ensure_loaded(&path);
            let key = (path.clone(), self.session.version());
            if self.hl_key.as_ref() != Some(&key) {
                let lines: Vec<&str> = self.diff_lines().map(|l| l.text.as_str()).collect();
                self.highlighted = self.syntax.highlight(&path, &lines);
                self.hl_key = Some(key);
            }
        } else {
            self.highlighted.clear();
            self.hl_key = None;
        }
    }

    fn selected_file(&self) -> Option<&str> {
        self.tree.selected()
    }

    fn diff_lines(&self) -> impl Iterator<Item = &DiffLine> {
        self.selected_file()
            .and_then(|p| self.session.file(p))
            .into_iter()
            .flat_map(|f| f.lines())
    }

    pub fn run(&mut self) -> Result<Exit, Error> {
        enable_raw_mode().map_err(|e| Error::Terminal(e.to_string()))?;
        let mut stdout = io::stdout();
        // Modified-key disambiguation the way opencode does it: query the
        // terminal for the kitty keyboard protocol (the spec's detection
        // handshake — a flags query raced against a DA1 request) and push it
        // where confirmed. The xterm modifyOtherKeys fallback is deliberately
        // not pushed: crossterm cannot parse its `CSI 27;<mods>;<code>~`
        // reports, so pushing it would swallow modified keys — ctrl+j
        // included — in every terminal that honors it. ctrl+j (0x0A) stays
        // the universal line-break key, as in opencode.
        let kitty = supports_keyboard_enhancement().unwrap_or(false);
        execute!(stdout, EnterAlternateScreen).map_err(|e| Error::Terminal(e.to_string()))?;
        // The push must follow the alternate-screen switch: Ghostty (Rex's
        // engine) resets the kitty flags when the alternate screen is entered,
        // so a push sent before it is silently dropped and modified keys keep
        // arriving as xterm modifyOtherKeys reports that crossterm rejects.
        if kitty {
            execute!(
                stdout,
                PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
            )
            .map_err(|e| Error::Terminal(e.to_string()))?;
        }
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).map_err(|e| Error::Terminal(e.to_string()))?;

        let result = self.event_loop(&mut terminal);

        disable_raw_mode().ok();
        if kitty {
            execute!(terminal.backend_mut(), PopKeyboardEnhancementFlags).ok();
        }
        execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
        result
    }

    fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<Exit, Error> {
        terminal
            .draw(|f| self.draw(f))
            .map_err(|e| Error::Terminal(e.to_string()))?;
        loop {
            // Idle: no redraw. Only key/resize events trigger a redraw.
            if !event::poll(Duration::from_millis(500))
                .map_err(|e| Error::Terminal(e.to_string()))?
            {
                continue;
            }
            match event::read().map_err(|e| Error::Terminal(e.to_string()))? {
                Event::Key(key) => {
                    if let Some(exit) = self.on_key(key) {
                        return Ok(exit);
                    }
                    terminal
                        .draw(|f| self.draw(f))
                        .map_err(|e| Error::Terminal(e.to_string()))?;
                }
                Event::Resize(_, _) => {
                    terminal
                        .draw(|f| self.draw(f))
                        .map_err(|e| Error::Terminal(e.to_string()))?;
                }
                _ => {}
            }
        }
    }

    fn draw(&mut self, f: &mut ratatui::Frame) {
        let area = f.area();
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(1),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(area);
        let (main, sep, status) = (rows[0], rows[1], rows[2]);
        if self.show_tree {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(self.tree_width), Constraint::Min(10)])
                .split(main);
            self.draw_tree(f, cols[0]);
            self.draw_diff(f, cols[1]);
        } else {
            self.draw_diff(f, main);
        }
        // A thin horizontal rule separates the transparent statusline.
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "\u{2500}".repeat(sep.width as usize),
                Style::default().fg(self.pal.gray),
            ))),
            sep,
        );
        self.draw_statusline(f, status);
        if let Popup::List { idx } = self.popup {
            self.draw_list(f, area, idx);
        }
        if self.popup == Popup::Help {
            self.draw_help(f, area);
        }
    }

    /// Every file is reviewed and hidden by `F`: nothing left to review.
    fn done_reviewing(&self) -> bool {
        self.session.hide_reviewed()
            && !self.session.files().is_empty()
            && !self.session.has_visible_files()
    }

    /// A clean snapshot: nothing changed and nothing untracked.
    fn nothing_to_review(&self) -> bool {
        self.session.files().is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::diff::{RowsCtx, build_diff_rows};
    use super::popups::Popup;
    use super::*;
    use crate::core::application::ports::{MockGitPort, MockLayoutPort, MockSyntaxPort};
    use crate::core::domain::annotation::Kind;
    use crate::core::domain::filter::FilterMode;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use pretty_assertions::{assert_eq, assert_ne};
    use ratatui::backend::TestBackend;
    use ratatui::style::{Color, Modifier};

    /// A layout that normalizes nothing (US-layout behavior).
    fn passthrough_layout() -> MockLayoutPort {
        let mut layout = MockLayoutPort::new();
        layout.expect_command_char().returning(|_| None);
        layout
    }

    /// A Tui over one untracked (all-added) file with a note on line 2.
    fn tui_with_note(scheme: Scheme) -> Tui {
        tui_with_note_layout(scheme, Box::new(passthrough_layout()))
    }

    fn tui_with_note_layout(scheme: Scheme, layout: Box<dyn LayoutPort>) -> Tui {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into()]));
        git.expect_read_file()
            .returning(|_| Ok(Some("alpha\nbeta\ngamma".into())));
        let mut session = Session::open(Box::new(git)).unwrap();
        session.annotate_line("a.txt", 2, Kind::Added, "note");
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(session, IconSet::Unicode, Box::new(syntax), layout, scheme);
        // Tests pin the Shift probe: the real one reads the live keyboard.
        tui.shift_probe = || false;
        tui.show_tree = false;
        tui.pane = Pane::Diff;
        tui.cursor = 0;
        tui
    }

    fn buffer_text(terminal: &Terminal<TestBackend>) -> String {
        (0..terminal.size().unwrap().height)
            .map(|y| {
                (0..terminal.size().unwrap().width)
                    .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The diff gutter width of a built Tui: number + pads + separator.
    fn gw_of(tui: &Tui) -> u16 {
        (tui.num_width + 3) as u16
    }

    #[test]
    fn note_card_mirrors_the_line_tint_structure() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut tui = tui_with_note(scheme);
            let pal = palette(scheme);
            let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
            terminal.draw(|f| tui.draw(f)).unwrap();
            let buf = terminal.backend().buffer();
            // Visual rows: line1 y=0, line2 y=1, its note y=2, line3 y=3.
            // The card mirrors the line tints' structure: an accent strip
            // over the gutter columns, the soft wash over the rest.
            let gw = gw_of(&tui);
            let gut = (tui.num_width + 2) as u16;
            for x in 0..gut {
                assert_eq!(
                    buf[(x, 2)].bg,
                    pal.note_gut,
                    "strip column {x} ({scheme:?})"
                );
            }
            for x in gut..40 {
                assert_eq!(buf[(x, 2)].bg, pal.note_bg, "wash column {x} ({scheme:?})");
            }
            assert_eq!(buf[(gw, 2)].fg, pal.note);
            // No italic: the wash marks the note, not the letterform.
            assert!(!buf[(gw, 2)].modifier.contains(Modifier::ITALIC));
            // Blank cells carry an explicit fg: Rex drops a truecolor bg when
            // the SGR resets the foreground (39;48;2;...).
            assert_eq!(buf[(1, 2)].fg, pal.gray);
            assert_ne!(buf[(1, 2)].fg, Color::Reset);
            // The code line above keeps its own tints: its gutter strip in
            // the added hue, plain code text in the scheme base color.
            assert_eq!(buf[(0, 1)].bg, pal.added_gut);
            assert_eq!(buf[(gw, 1)].fg, pal.text);
        }
    }

    #[test]
    fn editor_note_row_is_a_card() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut tui = tui_with_note(scheme);
            // Cursor on the annotated line, inline editor open (as when typing).
            tui.cursor = 1;
            tui.open_line_editor();
            tui.editor.as_mut().unwrap().text = "Нет".into();
            let pal = palette(scheme);
            let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
            terminal.draw(|f| tui.draw(f)).unwrap();
            let buf = terminal.backend().buffer();
            // The live input renders in the same card: strip and wash.
            let gut = (tui.num_width + 2) as u16;
            for x in 0..gut {
                assert_eq!(
                    buf[(x, 2)].bg,
                    pal.note_gut,
                    "editor strip column {x} ({scheme:?})"
                );
            }
            for x in gut..40u16 {
                assert_eq!(
                    buf[(x, 2)].bg,
                    pal.note_bg,
                    "editor wash column {x} ({scheme:?})"
                );
            }
            let text: String = (0..40).map(|x| buf[(x, 2)].symbol()).collect();
            assert!(text.contains("Нет"));
        }
    }

    #[test]
    fn context_note_is_a_card_too() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut git = MockGitPort::new();
            git.expect_root().returning(|| Ok("/repo".into()));
            git.expect_changed_diff().returning(|| {
                Ok("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n fn main() {\n-    old();\n+    new();\n".into())
            });
            git.expect_tracked_files()
                .returning(|| Ok(vec!["a.rs".into()]));
            git.expect_untracked().returning(|| Ok(vec![]));
            git.expect_read_file().returning(|_| Ok(None));
            let mut session = Session::open(Box::new(git)).unwrap();
            // Line 1 is the untouched context line ` fn main() {`.
            session.annotate_line("a.rs", 1, Kind::Context, "note");
            let mut syntax = MockSyntaxPort::new();
            syntax.expect_highlight().returning(|_, _| vec![]);
            let mut tui = Tui::new(
                session,
                IconSet::Unicode,
                Box::new(syntax),
                Box::new(passthrough_layout()),
                scheme,
            );
            tui.show_tree = false;
            tui.pane = Pane::Diff;
            tui.cursor = 1;
            let pal = palette(scheme);
            let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
            terminal.draw(|f| tui.draw(f)).unwrap();
            let buf = terminal.backend().buffer();
            let gw = gw_of(&tui);
            // Context code line y=0 stays transparent; its note y=1 is a
            // card regardless of the line kind — number columns included.
            assert_eq!(buf[(gw, 0)].bg, Color::Reset);
            assert_eq!(buf[(gw, 1)].bg, pal.note_bg, "the content keeps the wash");
            assert_eq!(buf[(1, 1)].bg, pal.note_gut, "the strip covers the gutter");
            assert_eq!(buf[(0, 1)].bg, pal.note_gut);
        }
    }

    #[test]
    fn statusline_mode_help_explorer_indicators_diff() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.show_tree = true;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        // Cell positions (symbols may be multi-char, so scan cells, not a string).
        let help_x = (0..80)
            .find(|&x| buf[(x, 23)].symbol() == "?")
            .expect("help hint");
        assert!(
            help_x < 30,
            "help at cell {help_x}, expected inside explorer"
        );
        let mode_x = (0..80)
            .find(|&x| buf[(x, 23)].symbol() == "C")
            .expect("mode label");
        assert!(mode_x < 10);
        // Indicators sit under the first code column (tree width + gutter),
        // right of help — not under the gutter itself.
        let wrap_x = (0..80)
            .find(|&x| buf[(x, 23)].symbol() == "↩")
            .expect("wrap indicator");
        let gutter = (tui.num_width + 3) as u16;
        assert!(
            wrap_x >= 30 + gutter,
            "wrap at cell {wrap_x}, expected past the gutter"
        );
        assert!(wrap_x > help_x);
    }

    #[test]
    fn done_reviewing_shows_centered_prompt_and_empty_tree() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.show_tree = true;
        tui.session.mark_reviewed("a.txt");
        tui.session.toggle_hide_reviewed();
        tui.rebuild_tree();
        assert!(tui.done_reviewing());
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("Time to send your comments to the agent"));
        assert!(text.contains("Press q"));
        // Explorer stays empty (no "No files" placeholder).
        let tree: String = (0..22)
            .map(|y| {
                (0..30)
                    .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("");
        assert!(!tree.contains("No files"));
    }

    #[test]
    fn clean_branch_shows_the_centered_nothing_to_review_prompt() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_read_file().returning(|_| Ok(None));
        let session = Session::open(Box::new(git)).unwrap();
        assert!(session.files().is_empty());
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        assert!(tui.nothing_to_review());
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        // Same treatment as the exhausted review, different text.
        assert!(text.contains("No changes to review"));
        assert!(text.contains("Press q"));
        assert!(!text.contains("No files"));
        assert!(!text.contains("No changes in this mode"));
    }

    #[test]
    fn long_tree_scrolls_to_keep_the_selection_visible() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked()
            .returning(|| Ok((1..=30).map(|i| format!("a{i:02}.txt")).collect()));
        git.expect_read_file().returning(|_| Ok(Some("x\n".into())));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.pane = Pane::Tree;
        // 30 files in an 8-row pane: the last selection stays on screen.
        tui.tree.set_idx(29);
        let mut terminal = Terminal::new(TestBackend::new(30, 10)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let tree = |t: &Terminal<TestBackend>| -> String {
            (0..8)
                .map(|y| {
                    (0..30)
                        .map(|x| t.backend().buffer()[(x, y)].symbol())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let bottom = tree(&terminal);
        assert!(
            bottom.contains("a30.txt"),
            "the selected file must stay visible at the end of a long list"
        );
        assert!(
            !bottom.contains("a01.txt"),
            "the top scrolled away with the selection"
        );
        // Back at the top: the first file is visible again.
        tui.tree.set_idx(0);
        terminal.draw(|f| tui.draw(f)).unwrap();
        assert!(tree(&terminal).contains("a01.txt"));
    }

    #[test]
    fn annotation_count_right_aligned_in_tree() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.show_tree = true;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        let row_y = (0..22)
            .find(|&y| {
                let s: String = (0..30).map(|x| buf[(x, y)].symbol()).collect();
                s.contains("a.txt")
            })
            .expect("a.txt row");
        // The arrow and its trailing space occupy the last two columns.
        assert_eq!(buf[(27, row_y)].symbol(), "1");
        assert_eq!(buf[(28, row_y)].symbol(), tui.icons.arrow_right());
        assert_eq!(buf[(29, row_y)].symbol(), " ");
    }

    #[test]
    fn opening_editor_does_not_jump_scroll() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked()
            .returning(|| Ok(vec!["long.txt".into()]));
        let text: String = (1..=60).map(|i| format!("line {i}\n")).collect();
        git.expect_read_file()
            .returning(move |_| Ok(Some(text.clone())));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.show_tree = false;
        tui.pane = Pane::Diff;
        tui.cursor = 40; // scrolled well past the first screen
        let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let top = |t: &Terminal<TestBackend>| -> String {
            (0..40)
                .map(|x| t.backend().buffer()[(x, 0)].symbol())
                .collect()
        };
        let before = top(&terminal);
        tui.open_line_editor();
        terminal.draw(|f| tui.draw(f)).unwrap();
        assert_eq!(before, top(&terminal), "opening the editor must not scroll");
    }

    #[test]
    fn gutter_width_stable_across_files_in_all_mode() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_tracked_files()
            .returning(|| Ok(vec!["big.rs".into(), "small.rs".into()]));
        git.expect_read_file().returning(|p| {
            if p == "big.rs" {
                Ok(Some((1..=1500).map(|i| format!("line {i}\n")).collect()))
            } else {
                Ok(Some("a\nb\nc\n".into()))
            }
        });
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.session.set_mode(FilterMode::All);
        tui.rebuild_tree();
        // Width accounts for the 1500-line file up front, not lazily on selection.
        assert_eq!(tui.num_width, 4);
        // Selecting the small file must not shrink the gutter.
        tui.tree.set_idx(1);
        tui.load_selected();
        assert_eq!(tui.num_width, 4);
    }

    #[test]
    fn space_advances_file_in_tree_pane() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into(), "b.txt".into()]));
        git.expect_read_file().returning(|_| Ok(Some("x\n".into())));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.pane = Pane::Tree;
        tui.tree.set_idx(0);
        assert_eq!(tui.selected_file(), Some("a.txt"));
        tui.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        assert_eq!(tui.selected_file(), Some("b.txt"));
    }

    #[test]
    fn space_unmarks_reviewed_file_in_place() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into(), "b.txt".into()]));
        git.expect_read_file().returning(|_| Ok(Some("x\n".into())));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.pane = Pane::Tree;
        tui.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        assert_eq!(tui.selected_file(), Some("b.txt"));
        assert!(tui.session.is_reviewed("a.txt"));
        // Back onto the reviewed file: Space unmarks it and stays put.
        tui.tree.set_idx(0);
        tui.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        assert_eq!(tui.selected_file(), Some("a.txt"));
        assert!(!tui.session.is_reviewed("a.txt"));
    }

    #[test]
    fn bracket_keys_jump_between_hunks() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| {
            Ok("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,6 +1,6 @@\n ctx1\n-old1\n+new1\n ctx2\n ctx3\n-old2\n+new2\n ctx4\n".into())
        });
        git.expect_tracked_files()
            .returning(|| Ok(vec!["a.rs".into()]));
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_read_file().returning(|_| Ok(None));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.pane = Pane::Diff;
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        // Two hunks start at rows 1 and 5.
        tui.cursor = 0;
        tui.on_key(key(']'));
        assert_eq!(tui.cursor, 1);
        tui.on_key(key(']'));
        assert_eq!(tui.cursor, 5);
        tui.on_key(key(']'));
        assert_eq!(tui.cursor, 5, "no next hunk: stay put");
        tui.on_key(key('['));
        assert_eq!(tui.cursor, 1);
        tui.on_key(key('['));
        assert_eq!(tui.cursor, 1, "no previous hunk: stay put");
        // From inside a hunk, `[` lands on its start first.
        tui.cursor = 6;
        tui.on_key(key('['));
        assert_eq!(tui.cursor, 5);
        // The tree pane ignores hunk jumps.
        tui.pane = Pane::Tree;
        tui.cursor = 0;
        tui.on_key(key(']'));
        assert_eq!(tui.cursor, 0);
    }

    #[test]
    fn help_popup_is_grouped_and_uncolored() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.popup = Popup::Help;
        let mut terminal = Terminal::new(TestBackend::new(80, 32)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        let text: String = (0..32)
            .map(|y| (0..80).map(|x| buf[(x, y)].symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        for header in [
            "Navigation",
            "Modes & filters",
            "Annotations",
            "View & help",
            "Leaving",
        ] {
            assert!(text.contains(header), "missing section {header}");
        }
        // The popup (50x27 centered in 80x32) carries no color coding:
        // keys are dimmed gray, descriptions plain text.
        let pal = palette(Scheme::Light);
        for y in 2..29 {
            for x in 15..65 {
                assert_ne!(buf[(x, y)].fg, pal.cyan, "help popup must stay plain");
            }
        }
        // First key row ("Up / Down") sits under the Navigation header.
        assert_eq!(buf[(17, 4)].fg, pal.gray);
        assert_eq!(buf[(27, 4)].fg, pal.text);
    }

    /// A Cyrillic (ЙЦУКЕН) layout: physical-key equivalents as TIS resolves them.
    fn cyrillic_layout() -> MockLayoutPort {
        let mut layout = MockLayoutPort::new();
        layout.expect_command_char().returning(|c| match c {
            'ф' => Some('a'),
            'й' => Some('q'),
            'Б' => Some('<'),
            '"' => Some('@'),
            _ => None,
        });
        layout
    }

    #[test]
    fn commands_work_in_other_layouts() {
        let mut tui = tui_with_note_layout(Scheme::Light, Box::new(cyrillic_layout()));
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        // ф is the physical `a` key: the line editor opens.
        tui.on_key(key('ф'));
        assert!(tui.editor.is_some());
        // Note text stays as typed: Cyrillic is not normalized.
        tui.on_key(key('й'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "й");
        tui.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        // " is the physical shift+2 (@) key: the annotation list opens.
        tui.on_key(key('"'));
        assert!(matches!(tui.popup, Popup::List { .. }));
        tui.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        // Б is the physical shift+, (<) key: the explorer narrows.
        let width = tui.tree_width;
        tui.on_key(key('Б'));
        assert_eq!(tui.tree_width, width - 2);
        // й is the physical `q` key: quit and send.
        assert!(tui.on_key(key('й')).unwrap().send);
    }

    #[test]
    fn bound_ascii_keys_dispatch_as_typed_in_any_layout() {
        // '?' stays help even when the layout places it on another physical key.
        let mut layout = MockLayoutPort::new();
        layout
            .expect_command_char()
            .returning(|c| (c == '?').then_some('&'));
        let mut tui = tui_with_note_layout(Scheme::Light, Box::new(layout));
        tui.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
        assert!(tui.popup == Popup::Help);
    }

    #[test]
    fn bound_commands_do_not_dispatch_a_second_layout_command() {
        let mut layout = MockLayoutPort::new();
        layout
            .expect_command_char()
            .returning(|c| (c == 'f').then_some('w'));
        let mut tui = tui_with_note_layout(Scheme::Light, Box::new(layout));
        let wrap = tui.wrap;
        tui.on_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE));
        assert_eq!(tui.wrap, wrap);
    }

    #[test]
    fn ctrl_c_discards_in_other_layouts() {
        let mut layout = MockLayoutPort::new();
        layout
            .expect_command_char()
            .returning(|c| (c == 'с').then_some('c'));
        let mut tui = tui_with_note_layout(Scheme::Light, Box::new(layout));
        let exit = tui
            .on_key(KeyEvent::new(KeyCode::Char('с'), KeyModifiers::CONTROL))
            .unwrap();
        assert!(!exit.send);
    }

    #[test]
    fn editor_enter_saves_and_esc_cancels() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 1; // on `beta`, the annotated line
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        // Opening the editor prefills the existing note.
        tui.on_key(key('a'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "note");
        // Esc cancels: the stored note is untouched.
        tui.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(tui.editor.is_none());
        assert_eq!(
            tui.session
                .annotations()
                .get("a.txt", 2, Kind::Added)
                .unwrap()
                .text,
            "note"
        );
        // Edit and save with Enter.
        tui.on_key(key('a'));
        tui.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        tui.on_key(key('!'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(tui.editor.is_none());
        assert_eq!(
            tui.session
                .annotations()
                .get("a.txt", 2, Kind::Added)
                .unwrap()
                .text,
            "not!"
        );
    }

    #[test]
    fn editor_empty_submit_removes_the_note() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 1;
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        for _ in 0..5 {
            tui.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        }
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(tui.session.annotations().is_empty());
    }

    #[test]
    fn file_editor_saves_a_file_level_note() {
        let mut tui = tui_with_note(Scheme::Light);
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('A'));
        let ed = tui.editor.as_ref().unwrap();
        assert!(ed.is_file_level());
        assert_eq!(ed.file, "a.txt");
        tui.on_key(key('f'));
        tui.on_key(key('n'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            tui.session
                .annotations()
                .get("a.txt", 0, Kind::File)
                .unwrap()
                .text,
            "fn"
        );
    }

    #[test]
    fn file_note_renders_above_the_first_line() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut tui = tui_with_note(scheme);
            tui.session.annotate_file("a.txt", "whole file note");
            let pal = palette(scheme);
            let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
            terminal.draw(|f| tui.draw(f)).unwrap();
            let buf = terminal.backend().buffer();
            // Row 0 is the file note: the same card as a line note — the
            // accent strip over the gutter columns, the wash over the rest.
            let gw = gw_of(&tui);
            let gut = (tui.num_width + 2) as u16;
            for x in 0..gut {
                assert_eq!(buf[(x, 0)].bg, pal.note_gut, "strip col {x} ({scheme:?})");
            }
            for x in gut..40 {
                assert_eq!(buf[(x, 0)].bg, pal.note_bg, "wash col {x} ({scheme:?})");
            }
            assert_eq!(buf[(gw, 0)].fg, pal.note);
            let text: String = (0..40).map(|x| buf[(x, 0)].symbol()).collect();
            assert!(text.contains("whole file note"));
            // The code starts below the note row.
            let row1: String = (0..40).map(|x| buf[(x, 1)].symbol()).collect();
            assert!(row1.contains("alpha"));
        }
    }

    #[test]
    fn shift_a_edits_the_file_note_in_place() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.session.annotate_file("a.txt", "file note");
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        // From the tree: A focuses the diff and opens the in-place editor,
        // prefilled with the saved note.
        tui.show_tree = true;
        tui.pane = Pane::Tree;
        tui.on_key(key('A'));
        assert_eq!(tui.pane, Pane::Diff);
        assert!(tui.editor.as_ref().unwrap().is_file_level());
        assert_eq!(tui.editor.as_ref().unwrap().text, "file note");
        // Typing shows the live text in the note row, not the statusline.
        tui.on_key(key('!'));
        let mut terminal = Terminal::new(TestBackend::new(60, 10)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("file note!"));
        assert!(!text.contains("> file note!"));
        // Enter saves.
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            tui.session
                .annotations()
                .get("a.txt", 0, Kind::File)
                .unwrap()
                .text,
            "file note!"
        );
    }

    #[test]
    fn shift_d_deletes_the_file_note() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.session.annotate_file("a.txt", "file note");
        tui.show_tree = true;
        tui.pane = Pane::Tree;
        tui.on_key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::NONE));
        assert_eq!(tui.pane, Pane::Diff);
        assert!(
            tui.session
                .annotations()
                .get("a.txt", 0, Kind::File)
                .is_none()
        );
        // The line note on line 2 survives.
        assert!(
            tui.session
                .annotations()
                .get("a.txt", 2, Kind::Added)
                .is_some()
        );
    }

    #[test]
    fn shift_d_without_a_file_note_is_a_noop() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.pane = Pane::Tree;
        tui.on_key(KeyEvent::new(KeyCode::Char('D'), KeyModifiers::NONE));
        assert!(
            tui.session
                .annotations()
                .get("a.txt", 0, Kind::File)
                .is_none()
        );
        assert!(
            tui.session
                .annotations()
                .get("a.txt", 2, Kind::Added)
                .is_some()
        );
    }

    #[test]
    fn arrow_keys_move_the_caret_in_the_editor() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0; // on `alpha`, no note: a fresh editor
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(key('b'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "ab");
        tui.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        tui.on_key(key('X'));
        // The insert landed at the caret, not at the end.
        assert_eq!(tui.editor.as_ref().unwrap().text, "aXb");
        tui.on_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
        assert_eq!(tui.editor.as_ref().unwrap().text, "ab");
    }

    #[test]
    fn shift_enter_breaks_the_line() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0;
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(key('b'));
        tui.on_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT));
        tui.on_key(key('c'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\ncb");
        // Enter (unmodified) still saves, newline included.
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(
            tui.session
                .annotations()
                .get("a.txt", 1, Kind::Added)
                .unwrap()
                .text,
            "a\ncb"
        );
    }

    #[test]
    fn ctrl_j_breaks_the_line_too() {
        // The universal fallback: legacy terminals cannot tell shift+enter
        // from enter, but ctrl+j (0x0A) always arrives.
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0;
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
        tui.on_key(key('b'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\nb");
    }

    #[test]
    fn alt_enter_breaks_the_line_too() {
        // Terminals that send alt+enter as an ESC prefix arrive as
        // Enter with the ALT modifier.
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0;
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT));
        tui.on_key(key('b'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\nb");
    }

    #[test]
    fn ctrl_enter_breaks_the_line_too() {
        // opencode binds ctrl+return as well; modifier-aware terminals
        // report it as Enter with the CONTROL modifier.
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0;
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL));
        tui.on_key(key('b'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\nb");
    }

    #[test]
    fn plain_enter_with_shift_held_breaks_the_line() {
        // Terminals that cannot report modifiers (Rex, Apple's Terminal)
        // send a plain Return for Shift+Enter; the locally held Shift key
        // disambiguates it — pi's fallback.
        let mut tui = tui_with_note(Scheme::Light);
        tui.shift_probe = || true;
        tui.cursor = 0;
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\n");
        tui.on_key(key('b'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\nb");
        // Without Shift held the same key submits.
        tui.shift_probe = || false;
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(tui.editor.is_none());
        assert_eq!(
            tui.session
                .annotations()
                .get("a.txt", 1, Kind::Added)
                .unwrap()
                .text,
            "a\nb"
        );
    }

    #[test]
    fn empty_editor_shows_the_placeholder() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0; // on `alpha`, no note
        tui.on_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        let pal = palette(Scheme::Light);
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        // The input row is the card under the line: the accent strip, then
        // the dim placeholder on the content column.
        assert_eq!(buf[(0, 1)].bg, pal.note_gut);
        assert_eq!(buf[(5, 1)].bg, pal.note_bg);
        let text: String = (0..40).map(|x| buf[(x, 1)].symbol()).collect();
        assert!(text.contains("note…"), "placeholder row: {text}");
        assert_eq!(buf[(gw_of(&tui), 1)].fg, pal.gray);
        for x in 0..40u16 {
            assert!(
                buf[(x, 1)].bg == pal.note_bg || buf[(x, 1)].bg == pal.note_gut,
                "card column {x}"
            );
        }
    }

    #[test]
    fn multiline_note_renders_as_one_card() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.session
            .annotate_line("a.txt", 2, Kind::Added, "first\nsecond");
        let pal = palette(Scheme::Light);
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        // Visual rows: alpha y=0, beta y=1, its note lines y=2 and y=3,
        // gamma y=4 — the whole note one washed card.
        let row = |y: u16| -> String { (0..40u16).map(|x| buf[(x, y)].symbol()).collect() };
        assert!(row(2).contains("first"));
        assert!(row(3).contains("second"));
        let gut = (tui.num_width + 2) as u16;
        for y in [2u16, 3] {
            for x in 0..gut {
                assert_eq!(buf[(x, y)].bg, pal.note_gut, "strip ({x},{y})");
            }
            for x in gut..40u16 {
                assert_eq!(buf[(x, y)].bg, pal.note_bg, "wash ({x},{y})");
            }
        }
        assert!(row(4).contains("gamma"), "the code follows the card");
    }

    #[test]
    fn multiline_editor_caret_lands_on_its_own_line() {
        // Regression: the caret row was counted within the logical line,
        // not across the note's rows, so the cursor stayed on the first row.
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 0;
        tui.open_line_editor();
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT));
        tui.on_key(key('b'));
        assert_eq!(tui.editor.as_ref().unwrap().text, "a\nb");
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        // Rows: alpha y=0, note line "a" y=1, note line "b" y=2, beta y=3.
        let row = |y: u16| -> String { (0..40u16).map(|x| buf[(x, y)].symbol()).collect() };
        assert!(row(1).trim().ends_with('a'));
        assert!(row(2).trim().ends_with('b'));
        // The backend cursor sits on the second note row (y=2), not the first.
        assert_eq!(terminal.backend().cursor_position().y, 2);
    }

    #[test]
    fn file_editor_scrolls_into_view() {
        // The file editor opens at the top of the diff; with the cursor deep
        // in the file the view must scroll to it, not leave it off-screen.
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked()
            .returning(|| Ok(vec!["long.txt".into()]));
        let text: String = (1..=60).map(|i| format!("line {i}\n")).collect();
        git.expect_read_file()
            .returning(move |_| Ok(Some(text.clone())));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.show_tree = false;
        tui.pane = Pane::Diff;
        tui.cursor = 40; // scrolled well past the first screen
        tui.on_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::NONE));
        assert!(tui.editor.is_some());
        let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        // The viewport starts at the editor card, not at the scrolled line.
        let text = buffer_text(&terminal);
        assert!(text.contains("note…"), "the file editor is on screen");
        assert!(
            !text.contains("line 41"),
            "the view scrolled up to the editor"
        );
    }

    #[test]
    fn file_note_renders_above_the_empty_diff_placeholder() {
        // An untracked file over the read cap: no lines, but the file note
        // still shows, above the placeholder.
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked()
            .returning(|| Ok(vec!["big.txt".into()]));
        git.expect_read_file().returning(|_| Ok(None));
        let mut session = Session::open(Box::new(git)).unwrap();
        session.annotate_file("big.txt", "about the whole file");
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.show_tree = false;
        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        assert!(text.contains("about the whole file"));
        assert!(text.contains("No changes in this mode"));
    }

    #[test]
    fn d_deletes_the_note_at_the_cursor() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.pane = Pane::Diff;
        tui.cursor = 1;
        tui.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
        assert!(tui.session.annotations().is_empty());
    }

    #[test]
    fn a_from_the_tree_focuses_the_diff_and_annotates() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.show_tree = true;
        tui.pane = Pane::Tree;
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        tui.on_key(key('a'));
        // The line editor opens on the selected file, never a silent no-op.
        assert_eq!(tui.pane, Pane::Diff);
        let ed = tui.editor.as_ref().unwrap();
        assert!(!ed.is_file_level());
        assert_eq!(ed.file, "a.txt");
        tui.on_key(key('n'));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(
            tui.session
                .annotations()
                .get("a.txt", 1, Kind::Added)
                .is_some()
        );
    }

    #[test]
    fn d_from_the_tree_focuses_the_diff_and_deletes() {
        let mut tui = tui_with_note(Scheme::Light);
        tui.show_tree = true;
        tui.pane = Pane::Tree;
        tui.cursor = 1; // the annotated line, as Tab from the diff leaves it
        tui.on_key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE));
        assert_eq!(tui.pane, Pane::Diff);
        assert!(tui.session.annotations().is_empty());
    }

    #[test]
    fn w_toggles_word_wrap() {
        let mut tui = tui_with_note(Scheme::Light);
        assert!(tui.wrap);
        tui.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert!(!tui.wrap);
        tui.on_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE));
        assert!(tui.wrap);
    }

    #[test]
    fn tree_width_keys_clamp() {
        let mut tui = tui_with_note(Scheme::Light);
        let key = |c: char| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        for _ in 0..20 {
            tui.on_key(key('<'));
        }
        assert_eq!(tui.tree_width, 16);
        for _ in 0..30 {
            tui.on_key(key('>'));
        }
        assert_eq!(tui.tree_width, 60);
    }

    #[test]
    fn at_with_no_annotations_does_nothing() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into()]));
        git.expect_read_file()
            .returning(|_| Ok(Some("alpha\n".into())));
        let session = Session::open(Box::new(git)).unwrap();
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.on_key(KeyEvent::new(KeyCode::Char('@'), KeyModifiers::NONE));
        assert_eq!(tui.popup, Popup::None);
    }

    #[test]
    fn annotation_list_scrolls_beyond_twelve_rows() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into()]));
        git.expect_read_file()
            .returning(|_| Ok(Some((1..=15).map(|i| format!("line {i}\n")).collect())));
        let mut session = Session::open(Box::new(git)).unwrap();
        for line in 1..=15 {
            session.annotate_line("a.txt", line, Kind::Added, &format!("n{line}"));
        }
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.show_tree = false;
        // Open the list and walk the selection to the last row.
        tui.on_key(KeyEvent::new(KeyCode::Char('@'), KeyModifiers::NONE));
        for _ in 0..14 {
            tui.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        }
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| tui.draw(f)).unwrap();
        let text = buffer_text(&terminal);
        // The chosen last row is visible; the first row scrolled away.
        assert!(text.contains("a.txt:15 n15"), "selection must stay visible");
        assert!(
            !text.contains("a.txt:1 n1"),
            "the window must follow the cursor"
        );
    }

    #[test]
    fn list_enter_reveals_the_annotated_line() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into()]));
        git.expect_read_file()
            .returning(|_| Ok(Some((1..=5).map(|i| format!("line {i}\n")).collect())));
        let mut session = Session::open(Box::new(git)).unwrap();
        session.annotate_line("a.txt", 4, Kind::Added, "here");
        let mut syntax = MockSyntaxPort::new();
        syntax.expect_highlight().returning(|_, _| vec![]);
        let mut tui = Tui::new(
            session,
            IconSet::Unicode,
            Box::new(syntax),
            Box::new(passthrough_layout()),
            Scheme::Light,
        );
        tui.show_tree = false;
        tui.pane = Pane::Diff;
        tui.cursor = 0;
        tui.on_key(KeyEvent::new(KeyCode::Char('@'), KeyModifiers::NONE));
        tui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert_eq!(tui.popup, Popup::None);
        assert_eq!(tui.pane, Pane::Diff);
        assert_eq!(tui.cursor, 3, "the cursor lands on the annotated line");
        assert_eq!(tui.selected_file(), Some("a.txt"));
    }

    #[test]
    fn typing_renders_identically_to_a_full_rebuild() {
        // The splice path (a draw per keystroke) must land on exactly the
        // cells a single full rebuild of the same final editor text produces.
        let text = " a note long enough to wrap across several rows here";
        let mut typing = tui_with_note(Scheme::Light);
        typing.cursor = 1;
        typing.open_line_editor();
        let mut typed = Terminal::new(TestBackend::new(40, 12)).unwrap();
        for ch in text.chars() {
            typing.on_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
            typed.draw(|f| typing.draw(f)).unwrap();
        }
        let mut fresh = tui_with_note(Scheme::Light);
        fresh.cursor = 1;
        fresh.open_line_editor();
        for ch in text.chars() {
            fresh.editor.as_mut().unwrap().insert(ch);
        }
        let mut whole = Terminal::new(TestBackend::new(40, 12)).unwrap();
        whole.draw(|f| fresh.draw(f)).unwrap();
        assert_eq!(
            typed.backend().buffer(),
            whole.backend().buffer(),
            "the spliced rendering must equal a full rebuild"
        );
    }

    #[test]
    fn tree_move_cancels_the_editor() {
        // The editor owns the keyboard, so no key path reaches a file switch
        // while it is open; the invariant still holds structurally.
        let mut tui = tui_with_note(Scheme::Light);
        tui.cursor = 1;
        tui.open_line_editor();
        assert!(tui.editor.is_some());
        tui.pane = Pane::Tree;
        tui.move_up();
        assert!(tui.editor.is_none(), "a file switch cancels the editor");
    }

    #[test]
    fn wrapped_note_rows_build_from_the_context() {
        // The row builder runs without the Tui: a long note wraps, its rows
        // follow the annotated line, and the editor note replaces the saved one.
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        git.expect_untracked()
            .returning(|| Ok(vec!["a.txt".into()]));
        git.expect_read_file()
            .returning(|_| Ok(Some("alpha\nbeta\ngamma".into())));
        let mut session = Session::open(Box::new(git)).unwrap();
        session.annotate_line("a.txt", 2, Kind::Added, "note");
        let pal = palette(Scheme::Dark);
        let ctx = RowsCtx {
            file: Some("a.txt"),
            session: &session,
            pal: &pal,
            num_width: 3,
            wrap: true,
            highlighted: &[],
            editor: None,
        };
        let (rows, _meta) = build_diff_rows(&ctx, 40);
        // Three code rows; the note row follows its annotated line (index 1).
        assert_eq!(rows.len(), 4);
        assert!(rows[2].note);
        assert_eq!(rows[2].line, 1);
        assert!(rows[2].first);
        assert!(rows[2].caret.is_none(), "a saved note has no caret");
        // With the editor open on line 2, its text replaces the saved note.
        let ed = super::Editor::open_line("a.txt".into(), 2, Kind::Added, "edited".into());
        let ctx = RowsCtx {
            file: Some("a.txt"),
            session: &session,
            pal: &pal,
            num_width: 3,
            wrap: true,
            highlighted: &[],
            editor: Some(&ed),
        };
        let (rows, _) = build_diff_rows(&ctx, 40);
        let note_row = rows.iter().find(|r| r.note).unwrap();
        let text: String = note_row
            .spans
            .iter()
            .map(|(_, t)| t.as_str())
            .filter(|t| !t.trim().is_empty())
            .collect();
        assert!(text.contains("edited"));
        // The caret sits after the 6-char text, on the content column (gw=6).
        assert_eq!(
            note_row.caret,
            Some(12),
            "the editor note carries the caret"
        );
    }
}
