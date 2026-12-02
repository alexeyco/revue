//! Inbound terminal adapter: crossterm events -> session use cases, ratatui
//! rendering. Holds view state only; business rules live in the session.
//! Renders to stderr so stdout stays free for the delivery message.

use std::io;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::core::application::ports::{LayoutPort, SyntaxPort};
use crate::core::application::session::Session;
use crate::core::domain::annotation::Kind;
use crate::core::domain::diff::LineKind;
use crate::core::domain::filter::FilterMode;
use crate::core::domain::icons::IconSet;
use crate::core::domain::syntax::Role;
use crate::core::domain::tree::{self, TreeRow};

/// Terminal appearance scheme (detected by the wrapper, passed via --scheme).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Light,
    Dark,
}

/// Scheme-dependent accent colors + explorer backing. Base text, syntax and
/// gutters use terminal colors (Reset/ANSI) and adapt on their own.
#[derive(Clone, Copy)]
pub struct Palette {
    pub green: Color,
    pub red: Color,
    pub yellow: Color,
    pub cyan: Color,
    pub gray: Color,
    pub text: Color,
    pub sel_active: Color,
    pub sel_inactive: Color,
    pub sel_added: Color,
    pub sel_removed: Color,
    pub dir: Color,
    pub added_bg: Color,
    pub removed_bg: Color,
    pub added_gut: Color,
    pub removed_gut: Color,
    pub num_added: Color,
    pub num_removed: Color,
    pub num_context: Color,
    pub note: Color,
}

pub fn palette(scheme: Scheme) -> Palette {
    match scheme {
        // Soft muted red/green tints, pleasant on dark.
        Scheme::Dark => Palette {
            green: Color::Rgb(63, 185, 80),
            red: Color::Rgb(248, 81, 73),
            yellow: Color::Rgb(210, 153, 34),
            cyan: Color::Rgb(57, 197, 207),
            gray: Color::Rgb(110, 118, 129),
            text: Color::Rgb(230, 237, 243),
            sel_active: Color::Rgb(33, 38, 45),
            sel_inactive: Color::Rgb(26, 31, 38),
            sel_added: Color::Rgb(40, 92, 58),
            sel_removed: Color::Rgb(98, 48, 44),
            dir: Color::Rgb(88, 166, 255),
            added_bg: Color::Rgb(22, 48, 36),
            removed_bg: Color::Rgb(48, 26, 24),
            added_gut: Color::Rgb(32, 72, 46),
            removed_gut: Color::Rgb(76, 38, 36),
            num_added: Color::Rgb(74, 124, 89),
            num_removed: Color::Rgb(134, 89, 85),
            num_context: Color::Rgb(88, 94, 102),
            note: Color::Rgb(227, 179, 65),
        },
        // Light pastels.
        Scheme::Light => Palette {
            green: Color::Rgb(26, 127, 55),
            red: Color::Rgb(207, 34, 46),
            yellow: Color::Rgb(154, 103, 0),
            cyan: Color::Rgb(27, 124, 131),
            gray: Color::Rgb(110, 119, 129),
            text: Color::Rgb(31, 35, 40),
            sel_active: Color::Rgb(221, 225, 230),
            sel_inactive: Color::Rgb(234, 238, 242),
            sel_added: Color::Rgb(186, 208, 186),
            sel_removed: Color::Rgb(226, 196, 192),
            dir: Color::Rgb(9, 105, 218),
            added_bg: Color::Rgb(220, 232, 220),
            removed_bg: Color::Rgb(242, 226, 223),
            added_gut: Color::Rgb(205, 222, 205),
            removed_gut: Color::Rgb(232, 210, 207),
            num_added: Color::Rgb(108, 148, 118),
            num_removed: Color::Rgb(172, 120, 114),
            num_context: Color::Rgb(148, 153, 159),
            note: Color::Rgb(164, 126, 0),
        },
    }
}

/// File-icon color by type.
fn file_icon_color(path: &str) -> Color {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if name == "dockerfile" {
        return Color::Rgb(69, 150, 206);
    }
    if name == "makefile" || name == "gnumakefile" {
        return Color::Rgb(160, 116, 196);
    }
    if name.starts_with(".git") {
        return Color::Rgb(232, 77, 49);
    }
    let ext = name.rsplit('.').next().unwrap_or("");
    let rgb = match ext {
        "rs" => (222, 165, 132),
        "lua" => (81, 160, 207),
        "js" | "mjs" | "cjs" | "json" => (203, 203, 65),
        "jsx" | "tsx" => (97, 218, 251),
        "ts" => (81, 154, 186),
        "vue" => (66, 184, 131),
        "css" | "scss" | "less" => (86, 182, 194),
        "html" | "xml" | "svg" => (227, 76, 38),
        "md" | "markdown" => (81, 154, 186),
        "py" => (53, 114, 165),
        "go" => (0, 173, 216),
        "sh" | "bash" | "zsh" | "fish" => (137, 224, 81),
        "toml" => (156, 66, 33),
        "yaml" | "yml" => (203, 23, 30),
        "c" | "h" | "cpp" | "cc" | "hpp" | "cs" | "java" | "kt" | "swift" | "php" | "scala" => {
            (81, 154, 186)
        }
        "sql" => (218, 216, 216),
        "lock" => (125, 137, 145),
        _ => (109, 128, 134),
    };
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// How the review ended.
pub struct Exit {
    pub send: bool,
    pub message: String,
}

#[derive(PartialEq)]
enum Pane {
    Tree,
    Diff,
}

/// A single-line inline editor.
struct Editor {
    file: String,
    line: usize,
    kind: Kind,
    text: String,
}

pub struct Tui {
    session: Session,
    icons: IconSet,
    pal: Palette,
    syntax: Box<dyn SyntaxPort>,
    layout: Box<dyn LayoutPort>,
    highlighted: Vec<Vec<(Role, String)>>,
    hl_key: Option<(String, u64)>,
    tree_rows: Vec<TreeRow>,
    file_order: Vec<String>,
    num_width: usize,
    pane: Pane,
    file_idx: usize,
    cursor: usize,
    tree_width: u16,
    show_tree: bool,
    wrap: bool,
    editor: Option<Editor>,
    list_open: bool,
    list_idx: usize,
    help_open: bool,
    diff_cache: Option<(DiffKey, Vec<VisualRow>, Vec<DiffMeta>)>,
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
            tree_rows: Vec::new(),
            file_order: Vec::new(),
            num_width: 3,
            pane: Pane::Tree,
            file_idx: 0,
            cursor: 0,
            tree_width: 30,
            show_tree: true,
            wrap: true,
            editor: None,
            list_open: false,
            list_idx: 0,
            help_open: false,
            diff_cache: None,
        };
        tui.rebuild_tree();
        tui
    }

    /// Rebuild the tree from the visible files (mode + tree filters), keeping
    /// the cursor on a valid file.
    fn rebuild_tree(&mut self) {
        let paths: Vec<String> = self
            .session
            .visible_files()
            .iter()
            .map(|f| f.path.clone())
            .collect();
        self.tree_rows = tree::build_tree(&paths);
        self.file_order = tree::file_order(&self.tree_rows);
        if self.file_idx >= self.file_order.len() {
            self.file_idx = self.file_order.len().saturating_sub(1);
        }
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
            let key = (path.clone(), self.session.version);
            if self.hl_key.as_ref() != Some(&key) {
                let lines: Vec<String> = self.diff_lines().iter().map(|l| l.text.clone()).collect();
                self.highlighted = self.syntax.highlight(&path, &lines);
                self.hl_key = Some(key);
            }
        } else {
            self.highlighted.clear();
            self.hl_key = None;
        }
    }

    fn files(&self) -> Vec<&str> {
        self.file_order.iter().map(|s| s.as_str()).collect()
    }

    fn selected_file(&self) -> Option<&str> {
        self.files().get(self.file_idx).copied()
    }

    fn diff_lines(&self) -> Vec<&crate::core::domain::diff::DiffLine> {
        match self.selected_file().and_then(|p| self.session.file(p)) {
            Some(f) => f.lines().collect(),
            None => vec![],
        }
    }

    pub fn run(&mut self) -> Result<Exit, String> {
        enable_raw_mode().map_err(|e| e.to_string())?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen).map_err(|e| e.to_string())?;
        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;

        let result = self.event_loop(&mut terminal);

        disable_raw_mode().ok();
        execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
        result
    }

    fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<Exit, String> {
        terminal.draw(|f| self.draw(f)).map_err(|e| e.to_string())?;
        loop {
            // Idle: no redraw. Only key/resize events trigger a redraw.
            if !event::poll(Duration::from_millis(500)).map_err(|e| e.to_string())? {
                continue;
            }
            match event::read().map_err(|e| e.to_string())? {
                Event::Key(key) => {
                    if let Some(exit) = self.on_key(key) {
                        return Ok(exit);
                    }
                    terminal.draw(|f| self.draw(f)).map_err(|e| e.to_string())?;
                }
                Event::Resize(_, _) => {
                    terminal.draw(|f| self.draw(f)).map_err(|e| e.to_string())?;
                }
                _ => {}
            }
        }
    }

    /// Returns Some(exit) when the review should end. A key unbound as typed
    /// retries on the physical key's US command character, so the keymap works
    /// in any keyboard layout; note text is never normalized.
    fn on_key(&mut self, key: KeyEvent) -> Option<Exit> {
        if let Some(exit) = self.dispatch(key) {
            return Some(exit);
        }
        if (self.editor.is_none() || key.modifiers.contains(KeyModifiers::CONTROL))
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
        if key.code == KeyCode::Char('q')
            && self.editor.is_none()
            && !self.list_open
            && !self.help_open
        {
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
                KeyCode::Enter => {
                    let ed = self.editor.take().unwrap();
                    if ed.line == 0 {
                        self.session.annotate_file(&ed.file, &ed.text);
                    } else {
                        self.session
                            .annotate_line(&ed.file, ed.line, ed.kind, &ed.text);
                    }
                    self.rebuild_tree();
                }
                KeyCode::Backspace => {
                    ed.text.pop();
                }
                KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    ed.text.push(c);
                }
                _ => {}
            }
            return None;
        }

        // Annotation list popup.
        if self.list_open {
            let count = self.session.annotations.len();
            match key.code {
                KeyCode::Esc => self.list_open = false,
                KeyCode::Down => self.list_idx = (self.list_idx + 1).min(count.saturating_sub(1)),
                KeyCode::Up => self.list_idx = self.list_idx.saturating_sub(1),
                KeyCode::Enter => self.jump_to_list_item(),
                _ => {}
            }
            return None;
        }

        // Help cheat sheet popup.
        if self.help_open {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('?')) {
                self.help_open = false;
            }
            return None;
        }

        match key.code {
            KeyCode::Char('?') => self.help_open = true,
            KeyCode::Char('@') => {
                if !self.session.annotations.is_empty() {
                    self.list_open = true;
                    self.list_idx = 0;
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
            KeyCode::Char(' ') => {
                if let Some(file) = self.selected_file().map(|s| s.to_string()) {
                    if self.session.reviewed.contains(&file) {
                        // Unmark keeps the file selected for another pass.
                        self.session.unmark_reviewed(&file);
                        self.rebuild_tree();
                    } else {
                        let hidden = self.session.hide_reviewed;
                        self.session.mark_reviewed(&file);
                        self.rebuild_tree();
                        // Advance to the next visible file from its top in either
                        // pane; if the mark hid the current one, the next is already
                        // at the same index after the rebuild.
                        if !self.files().is_empty() {
                            if !hidden {
                                let n = self.files().len();
                                self.file_idx = (self.file_idx + 1).min(n - 1);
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
            self.file_idx = (self.file_idx + 1).min(self.files().len().saturating_sub(1));
            self.cursor = 0;
            self.load_selected();
        } else {
            let n = self.diff_lines().len();
            self.cursor = (self.cursor + 1).min(n.saturating_sub(1));
        }
    }

    fn move_up(&mut self) {
        if self.pane == Pane::Tree {
            self.file_idx = self.file_idx.saturating_sub(1);
            self.cursor = 0;
            self.load_selected();
        } else {
            self.cursor = self.cursor.saturating_sub(1);
        }
    }

    /// `]`/`[`: jump to the first line of the next/previous hunk (a run of
    /// added/removed lines). From inside a hunk `[` lands on its start first;
    /// with no hunk in that direction the cursor stays put. Diff pane only.
    fn jump_hunk(&mut self, forward: bool) {
        if self.pane != Pane::Diff {
            return;
        }
        let lines = self.diff_lines();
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
        let file = self.selected_file()?.to_string();
        let lines = self.diff_lines();
        let line = lines.get(self.cursor)?;
        let (num, kind) = match line.kind {
            LineKind::Removed => (line.old_line?, Kind::Removed),
            LineKind::Added => (line.new_line?, Kind::Added),
            LineKind::Context => (line.new_line?, Kind::Context),
        };
        Some((file, num, kind))
    }

    fn open_line_editor(&mut self) {
        if self.pane != Pane::Diff {
            return;
        }
        if let Some((file, line, kind)) = self.cursor_target() {
            let prefill = self
                .session
                .annotations
                .get(&file, line, kind)
                .map(|a| a.text.clone())
                .unwrap_or_default();
            self.editor = Some(Editor {
                file,
                line,
                kind,
                text: prefill,
            });
        }
    }

    fn open_file_editor(&mut self) {
        if let Some(file) = self.selected_file() {
            let prefill = self
                .session
                .annotations
                .get(file, 0, Kind::File)
                .map(|a| a.text.clone())
                .unwrap_or_default();
            self.editor = Some(Editor {
                file: file.into(),
                line: 0,
                kind: Kind::File,
                text: prefill,
            });
        }
    }

    fn delete_at_cursor(&mut self) {
        if let Some((file, line, kind)) = self.cursor_target() {
            self.session.delete(&file, line, kind);
            self.rebuild_tree();
        }
    }

    fn jump_to_list_item(&mut self) {
        let ordered = self.session.annotations.ordered();
        if let Some(ann) = ordered.get(self.list_idx)
            && let Some(idx) = self.files().iter().position(|p| *p == ann.file)
        {
            self.file_idx = idx;
            self.pane = Pane::Diff;
            self.load_selected();
        }
        self.list_open = false;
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
        if self.list_open {
            self.draw_list(f, area);
        }
        if self.help_open {
            self.draw_help(f, area);
        }
    }

    /// Every file is reviewed and hidden by `F`: nothing left to review.
    fn done_reviewing(&self) -> bool {
        self.session.hide_reviewed
            && !self.session.files.is_empty()
            && self.session.visible_files().is_empty()
    }

    /// A faint, centered prompt to send the notes once everything is reviewed.
    fn draw_done(&self, f: &mut ratatui::Frame, area: Rect) {
        let msg = ["Time to send your comments to the agent", "", "Press q"];
        let style = Style::default()
            .fg(self.pal.gray)
            .add_modifier(Modifier::DIM);
        let top = area.height.saturating_sub(msg.len() as u16) / 2;
        let mut lines: Vec<Line> = (0..top).map(|_| Line::raw("")).collect();
        for m in msg {
            lines.push(Line::styled(m, style));
        }
        f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), area);
    }

    fn draw_tree(&self, f: &mut ratatui::Frame, area: Rect) {
        use unicode_width::UnicodeWidthStr;
        let focused = self.pane == Pane::Tree;
        let width = area.width as usize;
        let selected = self.selected_file();
        let mut lines: Vec<Line> = Vec::new();
        for row in &self.tree_rows {
            let is_sel = !row.is_dir && selected == Some(row.path.as_str());
            let reviewed = !row.is_dir && self.session.reviewed.contains(&row.path);
            // Cursor: a selection strip whose right end is a right-pointing arrow.
            let sel_bg = if is_sel {
                Some(if focused {
                    self.pal.sel_active
                } else {
                    self.pal.sel_inactive
                })
            } else {
                None
            };
            let bg = |s: Style| match sel_bg {
                Some(b) => {
                    let s = s.bg(b);
                    match s.fg {
                        None => s.fg(self.pal.gray),
                        _ => s,
                    }
                }
                None => s,
            };
            let (icon, icon_color, name_color) = if row.is_dir {
                (self.icons.folder(), self.pal.dir, self.pal.dir)
            } else if reviewed {
                (self.icons.reviewed(), self.pal.gray, self.pal.gray)
            } else {
                (
                    self.icons.file(&row.path),
                    file_icon_color(&row.path),
                    self.pal.text,
                )
            };
            let mut spans = vec![
                Span::styled(row.prefix.clone(), bg(Style::default())),
                Span::styled(icon, bg(Style::default().fg(icon_color))),
                Span::styled(" ", bg(Style::default())),
                Span::styled(row.name.clone(), bg(Style::default().fg(name_color))),
            ];
            let left_w = row.prefix.width() + icon.width() + 1 + row.name.width();
            // Annotation count, right-aligned one column short of the cursor arrow.
            let tail = if !row.is_dir {
                let count = self.session.annotations.count_for(&row.path);
                (count > 0).then(|| format!("{} {}", self.icons.comment(), count))
            } else {
                None
            };
            let mut cur_w = left_w;
            if let Some(tail) = tail {
                let tail_w = tail.width();
                let tail_start = width.saturating_sub(1 + tail_w);
                if tail_start > left_w {
                    spans.push(Span::styled(
                        " ".repeat(tail_start - left_w),
                        bg(Style::default()),
                    ));
                    spans.push(Span::styled(tail, bg(Style::default().fg(self.pal.cyan))));
                    cur_w = tail_start + tail_w;
                } else {
                    spans.push(Span::styled(
                        format!(" {tail}"),
                        bg(Style::default().fg(self.pal.cyan)),
                    ));
                    cur_w = left_w + 1 + tail_w;
                }
            }
            if is_sel {
                if cur_w < width.saturating_sub(1) {
                    spans.push(Span::styled(
                        " ".repeat(width - 1 - cur_w),
                        bg(Style::default()),
                    ));
                }
                // The strip itself tapers into a right-pointing arrow head:
                // a triangle in the strip's own color over the transparent pane.
                let sel_color = if focused {
                    self.pal.sel_active
                } else {
                    self.pal.sel_inactive
                };
                spans.push(Span::styled(
                    self.icons.arrow_right(),
                    Style::default().fg(sel_color),
                ));
            }
            lines.push(Line::from(spans));
        }
        if self.tree_rows.is_empty() && !self.done_reviewing() {
            lines.push(Line::from("No files"));
        }
        f.render_widget(
            Paragraph::new(lines).style(Style::default().fg(self.pal.gray)),
            area,
        );
    }

    /// Cache key for the expanded diff rows (content, layout, notes, editor).
    fn diff_key(&self, width: u16) -> DiffKey {
        let file = self.selected_file().unwrap_or("").to_string();
        let notes = self
            .session
            .annotations
            .ordered()
            .iter()
            .filter(|a| a.file == file && a.line != 0)
            .map(|a| (a.line, a.kind, a.text.clone()))
            .collect();
        let editor = self.editor.as_ref().and_then(|ed| {
            (ed.line != 0 && ed.file == file).then(|| (ed.line, ed.kind, ed.text.clone()))
        });
        DiffKey {
            file,
            version: self.session.version,
            wrap: self.wrap,
            width,
            nw: self.num_width,
            notes,
            editor,
        }
    }

    /// Expand logical lines into visual rows (wrap), tagging each with its
    /// logical line so scrolling and the cursor operate in visual rows.
    fn build_diff_rows(&self, width: u16) -> (Vec<VisualRow>, Vec<DiffMeta>) {
        use unicode_width::UnicodeWidthStr;
        let lines = self.diff_lines();
        let nw = self.num_width;
        let gw = nw + 3;
        let avail = (width as usize).saturating_sub(gw);
        let hook = "\u{21B3}"; // ↳
        let note_pre = gw + hook.width() + 1;
        let note_avail = (width as usize).saturating_sub(note_pre).max(1);
        let mut meta: Vec<DiffMeta> = Vec::new();
        let mut vrows: Vec<VisualRow> = Vec::new();
        for (i, dl) in lines.iter().enumerate() {
            let target = self.line_target(dl);
            let saved = target.as_ref().and_then(|(file, line, kind)| {
                self.session
                    .annotations
                    .get(file, *line, *kind)
                    .map(|a| a.text.clone())
            });
            // While the inline editor is open on this line, it replaces the
            // saved note and renders in place with a caret.
            let editing = match (&self.editor, &target) {
                (Some(ed), Some((file, line, kind))) => {
                    ed.line != 0 && ed.file == *file && ed.line == *line && ed.kind == *kind
                }
                _ => false,
            };
            let ann = if editing {
                Some(self.editor.as_ref().unwrap().text.clone())
            } else {
                saved
            };
            let has_ann = ann.is_some();
            let (line_bg, gut_bg) = match dl.kind {
                LineKind::Added => (Some(self.pal.added_bg), Some(self.pal.added_gut)),
                LineKind::Removed => (Some(self.pal.removed_bg), Some(self.pal.removed_gut)),
                LineKind::Context => (None, None),
            };
            let num = match dl.kind {
                LineKind::Removed => dl.old_line.or(dl.new_line),
                _ => dl.new_line.or(dl.old_line),
            };
            let num_s = num
                .map(|n| format!("{:>nw$}", n))
                .unwrap_or_else(|| " ".repeat(nw));
            let num_color = match dl.kind {
                LineKind::Added => self.pal.num_added,
                LineKind::Removed => self.pal.num_removed,
                LineKind::Context => self.pal.num_context,
            };
            let content: Vec<(Color, String)> = match self.highlighted.get(i) {
                Some(hl) => hl
                    .iter()
                    .map(|(r, t)| (role_color(*r, self.pal.text), t.clone()))
                    .collect(),
                None => vec![(self.pal.text, dl.text.clone())],
            };
            let rows = if self.wrap && avail > 0 {
                wrap_spans(content, avail)
            } else {
                vec![content]
            };
            for (r, row) in rows.into_iter().enumerate() {
                vrows.push((i, r == 0, false, false, row));
            }
            if let Some(text) = &ann {
                let nrows = wrap_spans(vec![(self.pal.note, text.clone())], note_avail);
                let n = nrows.len();
                for (r, row) in nrows.into_iter().enumerate() {
                    vrows.push((i, r == 0, true, editing && r + 1 == n, row));
                }
            }
            meta.push(DiffMeta {
                line_bg,
                gut_bg,
                sel: match dl.kind {
                    LineKind::Added => self.pal.sel_added,
                    LineKind::Removed => self.pal.sel_removed,
                    LineKind::Context => self.pal.sel_active,
                },
                num_s,
                num_color,
                thread: has_ann,
                dim: dl.kind == LineKind::Removed,
            });
        }
        (vrows, meta)
    }

    fn draw_diff(&mut self, f: &mut ratatui::Frame, area: Rect) {
        use unicode_width::UnicodeWidthStr;
        let focused = self.pane == Pane::Diff;
        let inner = area;

        let lines = self.diff_lines();
        if lines.is_empty() {
            if self.done_reviewing() {
                self.draw_done(f, inner);
            } else {
                f.render_widget(Paragraph::new("No changes in this mode"), inner);
            }
            return;
        }
        let height = inner.height as usize;
        let nw = self.num_width;
        let gw = nw + 3; // left thread + number + visual pad + separator
        // Notes hang off the code text's left edge via a hook-arrow glyph.
        let hook = "\u{21B3}"; // ↳
        // Rebuild the expanded rows only when content/layout/notes change;
        // cursor moves reuse the cache so scrolling large files stays cheap.
        let key = self.diff_key(inner.width);
        if self
            .diff_cache
            .as_ref()
            .map(|(k, _, _)| k != &key)
            .unwrap_or(true)
        {
            let (vrows, meta) = self.build_diff_rows(inner.width);
            self.diff_cache = Some((key, vrows, meta));
        }
        let (_, vrows, meta) = self.diff_cache.as_ref().unwrap();

        let cursor_v = vrows
            .iter()
            .position(|(li, first, note, _, _)| *li == self.cursor && *first && !*note)
            .unwrap_or(0);
        let total = vrows.len();
        let mut start = cursor_v
            .saturating_sub(height / 2)
            .min(total.saturating_sub(height));
        // Only scroll when the editor's caret row would fall below the viewport;
        // a short note keeps the cursor exactly where it was (no jump on `a`).
        if let Some(last) = vrows.iter().rposition(|(_, _, note, cur, _)| *note && *cur)
            && last >= start + height
        {
            start = last.saturating_sub(height.saturating_sub(1));
        }
        let mut out: Vec<Line> = Vec::new();
        let mut caret_pos: Option<(u16, u16)> = None;
        for (row_idx, (li, first, note, ed_caret, content)) in
            vrows[start..(start + height).min(total)].iter().enumerate()
        {
            let m = &meta[*li];
            if *note {
                // The note row mirrors the code row: number columns keep the
                // gutter tint, the content keeps the line tint — transparent for
                // context lines, just like the untouched code line itself.
                let tint = m.line_bg;
                // Rex drops a truecolor background when the SGR resets the
                // foreground (39;48;2;...), so blank spans carry an explicit fg.
                let shade = |s: Style, b: Option<Color>| match b {
                    Some(b) => {
                        let s = s.bg(b);
                        match s.fg {
                            None | Some(Color::Reset) => s.fg(self.pal.gray),
                            _ => s,
                        }
                    }
                    None => s,
                };
                let nbg = |s: Style| shade(s, tint);
                let gbg = |s: Style| shade(s, m.gut_bg);
                let mut spans = Vec::new();
                let mut w = gw;
                // Column 0 is the note-color thread; number columns and the
                // visual pad keep the gutter tint, the separator (before the
                // hook) the line tint.
                spans.push(Span::styled(
                    " ",
                    shade(Style::default(), Some(self.pal.note)),
                ));
                spans.push(Span::styled(" ".repeat(nw), gbg(Style::default())));
                spans.push(Span::styled(" ", gbg(Style::default())));
                spans.push(Span::styled(" ", nbg(Style::default())));
                let pad = hook.width() + 1;
                if *first {
                    spans.push(Span::styled(
                        hook,
                        nbg(Style::default()
                            .fg(self.pal.note)
                            .add_modifier(Modifier::BOLD)),
                    ));
                    spans.push(Span::styled(" ", nbg(Style::default())));
                } else {
                    spans.push(Span::styled(" ".repeat(pad), nbg(Style::default())));
                }
                w += pad;
                for (c, t) in content {
                    w += t.width();
                    spans.push(Span::styled(
                        t.clone(),
                        nbg(Style::default().fg(*c).add_modifier(Modifier::ITALIC)),
                    ));
                }
                if *ed_caret {
                    // The terminal's own cursor marks the input position.
                    let x = inner.x + (w as u16).min(inner.width.saturating_sub(1));
                    caret_pos = Some((x, inner.y + row_idx as u16));
                }
                if w < inner.width as usize {
                    spans.push(Span::styled(
                        " ".repeat(inner.width as usize - w),
                        nbg(Style::default()),
                    ));
                }
                out.push(Line::from(spans));
                continue;
            }
            let is_cursor = *li == self.cursor && focused;
            // As in the note row, blank spans need an explicit fg so Rex keeps
            // the truecolor background (it drops bg on a 39;48;2;... SGR).
            let apply = |s: Style, b: Option<Color>| match b {
                Some(b) => {
                    let s = s.bg(b);
                    match s.fg {
                        None => s.fg(self.pal.gray),
                        _ => s,
                    }
                }
                None => s,
            };
            let bg = |s: Style| apply(s, if is_cursor { Some(m.sel) } else { m.line_bg });
            let gbg = |s: Style| apply(s, if is_cursor { Some(m.sel) } else { m.gut_bg });
            // Column 0: a blue thread marks the annotated line and its note rows.
            let mbg = |s: Style| {
                if m.thread {
                    apply(s, Some(self.pal.note))
                } else {
                    gbg(s)
                }
            };
            let mut spans = Vec::new();
            let mut w = 0;
            if *first {
                spans.push(Span::styled(" ", mbg(Style::default())));
                w += 1;
                spans.push(Span::styled(
                    m.num_s.clone(),
                    gbg(Style::default().fg(m.num_color)),
                ));
                w += m.num_s.width();
                // A purely visual pad column in the gutter tint, then the separator.
                spans.push(Span::styled(" ", gbg(Style::default())));
                w += 1;
                spans.push(Span::styled(" ", bg(Style::default())));
                w += 1;
            } else {
                spans.push(Span::styled(" ", mbg(Style::default())));
                spans.push(Span::styled(" ".repeat(nw), gbg(Style::default())));
                spans.push(Span::styled(" ", gbg(Style::default())));
                spans.push(Span::styled(" ", bg(Style::default())));
                w = gw;
            }
            for (c, t) in content {
                w += t.width();
                let mut st = Style::default().fg(*c);
                if m.dim {
                    st = st.add_modifier(Modifier::DIM);
                }
                spans.push(Span::styled(t.clone(), bg(st)));
            }
            if (is_cursor || m.line_bg.is_some()) && w < inner.width as usize {
                spans.push(Span::styled(
                    " ".repeat(inner.width as usize - w),
                    bg(Style::default()),
                ));
            }
            out.push(Line::from(spans));
        }
        f.render_widget(Paragraph::new(out), inner);
        if let Some(pos) = caret_pos {
            f.set_cursor_position(pos);
        }
    }

    fn line_target(
        &self,
        dl: &crate::core::domain::diff::DiffLine,
    ) -> Option<(String, usize, Kind)> {
        let file = self.selected_file()?.to_string();
        let (num, kind) = match dl.kind {
            LineKind::Removed => (dl.old_line?, Kind::Removed),
            LineKind::Added => (dl.new_line?, Kind::Added),
            LineKind::Context => (dl.new_line?, Kind::Context),
        };
        Some((file, num, kind))
    }

    fn draw_statusline(&self, f: &mut ratatui::Frame, area: Rect) {
        let mode_color = match self.session.mode {
            FilterMode::Changed => self.pal.cyan,
            FilterMode::All => self.pal.yellow,
        };
        let mode = Span::styled(
            format!("{} {}  ", self.icons.mode(), self.session.mode.label()),
            Style::default().fg(mode_color).add_modifier(Modifier::BOLD),
        );
        // Toggle indicators: gray when off, their own color + bold when on.
        let mut indicators: Vec<Span> = Vec::new();
        for (icon, on, color) in [
            (
                self.icons.hide_reviewed(),
                self.session.hide_reviewed,
                self.pal.green,
            ),
            (
                self.icons.annotated(),
                self.session.annotated_only,
                self.pal.note,
            ),
            (self.icons.wrap(), self.wrap, self.pal.cyan),
        ] {
            let style = if on {
                Style::default().fg(color).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(self.pal.gray)
            };
            indicators.push(Span::styled(format!("{icon} "), style));
        }
        let counts = format!(
            "{} {}  {} {}  {} {}",
            self.icons.file(""),
            self.session.files.len(),
            self.icons.reviewed(),
            self.session.reviewed.len(),
            self.icons.comment(),
            self.session.annotations.len(),
        );
        // Error / editor state lives in the diff segment; `? help` stays right
        // of the explorer segment.
        let state: Option<Span> = if let Some(err) = &self.session.error {
            Some(Span::styled(
                format!(" {} — R retry", err),
                Style::default().fg(self.pal.red),
            ))
        } else if let Some(ed) = &self.editor {
            let text = if ed.line == 0 {
                format!(" > {}_", ed.text)
            } else {
                " Enter save · Esc cancel".to_string()
            };
            Some(Span::styled(text, Style::default().fg(self.pal.yellow)))
        } else {
            None
        };
        if self.show_tree {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(self.tree_width), Constraint::Min(0)])
                .split(area);
            // Explorer segment: mode left, `? help` right.
            self.status_segment(f, cols[0], Line::from(mode), "? help", None);
            // Diff segment: indicators aligned under the first code column
            // (past the gutter), then editor/error state; counts right.
            let mut diff_left = vec![Span::raw(" ".repeat(self.num_width + 3))];
            diff_left.extend(indicators);
            if let Some(s) = state {
                diff_left.push(s);
            }
            self.status_segment(f, cols[1], Line::from(diff_left), &counts, None);
        } else {
            let mut left = vec![mode];
            left.extend(indicators);
            left.push(
                state
                    .unwrap_or_else(|| Span::styled(" ? help", Style::default().fg(self.pal.gray))),
            );
            self.status_segment(f, area, Line::from(left), &counts, None);
        }
    }

    /// One statusline segment: `left` pinned left, `right` pinned right.
    fn status_segment(
        &self,
        f: &mut ratatui::Frame,
        area: Rect,
        left: Line,
        right: &str,
        bg: Option<Color>,
    ) {
        use unicode_width::UnicodeWidthStr;
        let right_w = (right.width() as u16).saturating_add(1);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(0), Constraint::Length(right_w)])
            .split(area);
        let mut left_style = Style::default();
        let mut right_style = Style::default().fg(self.pal.gray);
        if let Some(bg) = bg {
            left_style = left_style.bg(bg).fg(self.pal.gray);
            right_style = right_style.bg(bg);
        }
        f.render_widget(Paragraph::new(left).style(left_style), cols[0]);
        f.render_widget(
            Paragraph::new(right.to_string()).style(right_style),
            cols[1],
        );
    }

    fn draw_list(&self, f: &mut ratatui::Frame, area: Rect) {
        let w = 60.min(area.width.saturating_sub(4));
        let h = 14.min(area.height.saturating_sub(4));
        let popup = Rect {
            x: area.x + (area.width.saturating_sub(w)) / 2,
            y: area.y + (area.height.saturating_sub(h)) / 2,
            width: w,
            height: h,
        };
        f.render_widget(Clear, popup);
        let ordered = self.session.annotations.ordered();
        let mut lines: Vec<Line> = Vec::new();
        for (i, ann) in ordered.iter().enumerate().take(12) {
            let style = if i == self.list_idx {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            let loc = if ann.line == 0 {
                "file".to_string()
            } else {
                ann.line.to_string()
            };
            lines.push(Line::from(Span::styled(
                format!("{}:{} {}", ann.file, loc, ann.text),
                style,
            )));
        }
        let block = Block::default()
            .borders(Borders::ALL)
            .title("Annotations (Esc close)");
        f.render_widget(Paragraph::new(lines).block(block), popup);
    }

    fn draw_help(&self, f: &mut ratatui::Frame, area: Rect) {
        // Grouped like docs/keys.md; plain text, no color coding.
        let sections: [(&str, &[(&str, &str)]); 5] = [
            (
                "Navigation",
                &[
                    ("Up / Down", "move cursor"),
                    ("[ / ]", "previous / next hunk"),
                    ("Tab / C-p", "switch pane"),
                    ("Enter", "open file / comment line"),
                    ("< / >", "explorer width"),
                    ("t", "toggle explorer"),
                ],
            ),
            (
                "Modes & filters",
                &[
                    ("1 / 2", "changed / all"),
                    ("u", "toggle untracked"),
                    ("f", "annotated only"),
                    ("F", "hide reviewed"),
                    ("R", "refresh"),
                ],
            ),
            (
                "Annotations",
                &[
                    ("a / A", "comment line / file"),
                    ("d", "delete comment"),
                    ("@", "comment list"),
                    ("Space", "toggle reviewed; mark advances"),
                ],
            ),
            ("View & help", &[("w", "word wrap"), ("?", "this help")]),
            (
                "Leaving",
                &[
                    ("q", "quit & send"),
                    ("C-c", "discard"),
                    ("Esc", "close popup / cancel edit"),
                ],
            ),
        ];
        let row_count: usize = sections.iter().map(|(_, rows)| rows.len() + 1).sum();
        let w = 50.min(area.width.saturating_sub(4));
        let h = (row_count as u16 + 2).min(area.height.saturating_sub(4));
        let popup = Rect {
            x: area.x + (area.width.saturating_sub(w)) / 2,
            y: area.y + (area.height.saturating_sub(h)) / 2,
            width: w,
            height: h,
        };
        f.render_widget(Clear, popup);
        let mut lines: Vec<Line> = Vec::new();
        for (title, rows) in sections {
            lines.push(Line::from(Span::styled(
                format!(" {title}"),
                Style::default()
                    .fg(self.pal.text)
                    .add_modifier(Modifier::BOLD),
            )));
            for (k, d) in rows {
                lines.push(Line::from(vec![
                    Span::styled(format!(" {k:<10}"), Style::default().fg(self.pal.gray)),
                    Span::styled(*d, Style::default().fg(self.pal.text)),
                ]));
            }
        }
        let block = Block::default()
            .borders(Borders::ALL)
            .title("Keys (Esc close)");
        f.render_widget(Paragraph::new(lines).block(block), popup);
    }
}

/// Per-logical-line rendering metadata for the diff pane.
struct DiffMeta {
    line_bg: Option<Color>,
    gut_bg: Option<Color>,
    sel: Color,
    num_s: String,
    num_color: Color,
    thread: bool,
    dim: bool,
}

/// Cache key for the expanded diff rows: rebuild only when these change, so
/// navigating (cursor moves) reuses the rows instead of re-wrapping the file.
#[derive(PartialEq)]
struct DiffKey {
    file: String,
    version: u64,
    wrap: bool,
    width: u16,
    nw: usize,
    notes: Vec<(usize, Kind, String)>,
    editor: Option<(usize, Kind, String)>,
}

/// A visual diff row: (logical line, first row of line, is note, shows the
/// editor caret, content spans).
type VisualRow = (usize, bool, bool, bool, Vec<(Color, String)>);

/// Word-wrap colored spans into visual rows of at most `width` display columns,
/// preserving each span's color. Breaks at spaces; over-long words hard-split.
fn wrap_spans(spans: Vec<(Color, String)>, width: usize) -> Vec<Vec<(Color, String)>> {
    use unicode_width::UnicodeWidthChar;
    let w_of = |s: &str| s.chars().map(|c| c.width().unwrap_or(0)).sum::<usize>();
    // Tokenize into words and space-runs, preserving color.
    let mut tokens: Vec<(Color, String)> = Vec::new();
    for (c, text) in spans {
        let mut cur = String::new();
        let mut cur_space: Option<bool> = None;
        for ch in text.chars() {
            let is_sp = ch == ' ' || ch == '\t';
            match cur_space {
                Some(s) if s == is_sp => cur.push(ch),
                _ => {
                    if !cur.is_empty() {
                        tokens.push((c, std::mem::take(&mut cur)));
                    }
                    cur_space = Some(is_sp);
                    cur.push(ch);
                }
            }
        }
        if !cur.is_empty() {
            tokens.push((c, cur));
        }
    }
    let mut rows: Vec<Vec<(Color, String)>> = Vec::new();
    let mut cur: Vec<(Color, String)> = Vec::new();
    let mut cur_w = 0;
    for (c, tok) in tokens {
        let tw = w_of(&tok);
        let is_sp = tok.starts_with(' ') || tok.starts_with('\t');
        if is_sp {
            if cur_w + tw <= width {
                cur.push((c, tok));
                cur_w += tw;
            } else if cur_w > 0 {
                rows.push(std::mem::take(&mut cur));
                cur_w = 0;
            }
            continue;
        }
        if cur_w + tw > width && cur_w > 0 {
            rows.push(std::mem::take(&mut cur));
            cur_w = 0;
        }
        if tw > width {
            let mut chunk = String::new();
            let mut cw = 0;
            for ch in tok.chars() {
                let chw = ch.width().unwrap_or(0);
                if cw + chw > width && cw > 0 {
                    cur.push((c, std::mem::take(&mut chunk)));
                    rows.push(std::mem::take(&mut cur));
                    cur_w = 0;
                    cw = 0;
                }
                chunk.push(ch);
                cw += chw;
            }
            if !chunk.is_empty() {
                cur.push((c, chunk));
                cur_w += cw;
            }
        } else {
            cur.push((c, tok));
            cur_w += tw;
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    if rows.is_empty() {
        rows.push(Vec::new());
    }
    rows
}

/// Map a syntax role to a terminal-friendly ANSI foreground. Plain text uses
/// the scheme's base text color: an explicit foreground keeps the line tint in
/// Rex, which drops a truecolor background on a foreground-reset SGR.
fn role_color(role: Role, text: Color) -> Color {
    match role {
        Role::Keyword => Color::Red,
        Role::Str => Color::Green,
        Role::Comment => Color::DarkGray,
        Role::Number => Color::Yellow,
        Role::Key => Color::Blue,
        Role::Plain => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::application::ports::{MockGitPort, MockLayoutPort, MockSyntaxPort};
    use ratatui::backend::TestBackend;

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
        tui.show_tree = false;
        tui.pane = Pane::Diff;
        tui.cursor = 0;
        tui
    }

    #[test]
    fn note_row_mirrors_code_row_tints() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let mut tui = tui_with_note(scheme);
            let pal = palette(scheme);
            let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
            terminal.draw(|f| tui.draw(f)).unwrap();
            let buf = terminal.backend().buffer();
            // Visual rows: line1 y=0, line2 y=1, its note y=2, line3 y=3.
            let gw = tui.num_width + 3;
            // Column 0 is the blue thread on the annotated line and its note rows.
            assert_eq!(buf[(0, 2)].bg, pal.note);
            assert_eq!(buf[(0, 1)].bg, pal.note);
            // Number and visual pad columns (1..gw-1) keep the gutter tint.
            for x in 1..(gw - 1) as u16 {
                assert_eq!(
                    buf[(x, 2)].bg,
                    pal.added_gut,
                    "note number column {x} must match the code gutter ({scheme:?})"
                );
            }
            assert_eq!(buf[(1, 2)].bg, buf[(1, 1)].bg);
            // Separator and note content keep the line tint, like the code row.
            assert_eq!(buf[((gw - 1) as u16, 2)].bg, pal.added_bg);
            assert_eq!(buf[((gw - 1) as u16, 2)].bg, buf[((gw - 1) as u16, 1)].bg);
            assert_eq!(buf[(gw as u16, 2)].bg, pal.added_bg);
            assert_eq!(buf[(gw as u16, 2)].bg, buf[(gw as u16, 1)].bg);
            // Blank cells must carry an explicit fg: Rex drops a truecolor bg
            // when the SGR resets the foreground (39;48;2;...).
            assert_eq!(buf[(0, 2)].fg, pal.gray);
            assert_ne!(buf[(0, 2)].fg, Color::Reset);
            // Plain code text also carries an explicit fg (scheme base text).
            assert_eq!(buf[(gw as u16, 1)].fg, pal.text);
        }
    }

    #[test]
    fn open_editor_note_row_stays_tinted() {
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
            let gw = tui.num_width + 3;
            assert_eq!(buf[(0, 2)].bg, pal.note);
            for x in 1..(gw - 1) as u16 {
                assert_eq!(
                    buf[(x, 2)].bg,
                    pal.added_gut,
                    "editor note number column {x} must match the code gutter ({scheme:?})"
                );
            }
            assert_eq!(buf[((gw - 1) as u16, 2)].bg, pal.added_bg);
            assert_eq!(buf[(gw as u16, 2)].bg, pal.added_bg);
        }
    }

    #[test]
    fn context_note_content_is_transparent() {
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
            let gw = tui.num_width + 3;
            // Context code line y=0, its note y=1: content stays transparent.
            assert_eq!(buf[(gw as u16, 1)].bg, Color::Reset);
            assert_eq!(buf[(gw as u16, 1)].bg, buf[(gw as u16, 0)].bg);
            // Number columns of a context note are transparent too; thread stays note color.
            assert_eq!(buf[(1, 1)].bg, Color::Reset);
            assert_eq!(buf[(0, 1)].bg, pal.note);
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
        let buf = terminal.backend().buffer();
        let row = |y: u16, x0: u16, x1: u16| -> String {
            (x0..x1).map(|x| buf[(x, y)].symbol()).collect()
        };
        let screen: String = (0..22)
            .map(|y| row(y, 0, 80))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(screen.contains("Time to send your comments to the agent"));
        assert!(screen.contains("Press q"));
        // Explorer stays empty (no "No files" placeholder).
        let tree: String = (0..22).map(|y| row(y, 0, 30)).collect::<Vec<_>>().join("");
        assert!(!tree.contains("No files"));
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
        let row: String = (0..30).map(|x| buf[(x, row_y)].symbol()).collect();
        // Count sits one column short of the right edge (arrow column).
        let one = row.rfind('1').expect("annotation count");
        assert!(one >= 27, "count at {one}, expected near the right edge");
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
        tui.file_idx = 1;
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
        tui.file_idx = 0;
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
        assert!(tui.session.reviewed.contains("a.txt"));
        // Back onto the reviewed file: Space unmarks it and stays put.
        tui.file_idx = 0;
        tui.on_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
        assert_eq!(tui.selected_file(), Some("a.txt"));
        assert!(!tui.session.reviewed.contains("a.txt"));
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
        tui.help_open = true;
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
        assert!(tui.list_open);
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
        assert!(tui.help_open);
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
}
