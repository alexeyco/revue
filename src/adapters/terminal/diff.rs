//! Diff pane: visual-row expansion, caching, and rendering.

use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::core::application::session::Session;
use crate::core::domain::annotation::Kind;
use crate::core::domain::diff::{DiffLine, LineKind};
use crate::core::domain::icons::IconSet;
use crate::core::domain::syntax::Role;

use super::Pane;
use super::Tui;
use super::editor::Editor;
use super::palette::{Palette, role_color};
use super::wrap::wrap_spans;

impl Tui {
    /// A faint (dim gray), vertically and horizontally centered prompt.
    fn draw_centered_prompt(&self, f: &mut ratatui::Frame, area: Rect, msg: &[&str]) {
        let style = Style::default()
            .fg(self.pal.gray)
            .add_modifier(Modifier::DIM);
        let top = area.height.saturating_sub(msg.len() as u16) / 2;
        let mut lines: Vec<Line> = (0..top).map(|_| Line::raw("")).collect();
        for m in msg {
            lines.push(Line::styled(*m, style));
        }
        f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), area);
    }

    /// Cache key for the expanded diff rows (content, layout, notes, editor).
    /// The editor enters as its target plus text — a line's logical index or
    /// the file note — so a pure text change reads as "same target, new
    /// text": the splice case.
    fn diff_key(&self, width: u16) -> DiffKey {
        let file = self.selected_file().unwrap_or("").to_string();
        let editor = match self.editor.as_ref() {
            Some(ed) if ed.file == file && ed.is_file_level() => Some(EditorRef::File {
                text: ed.text.clone(),
            }),
            Some(ed) if ed.file == file => {
                self.line_index_of(&ed.file, ed.line, ed.kind)
                    .map(|li| EditorRef::Line {
                        li,
                        text: ed.text.clone(),
                    })
            }
            _ => None,
        };
        DiffKey {
            file,
            version: self.session.version(),
            wrap: self.wrap,
            width,
            nw: self.num_width,
            anns: self.session.annotations().revision(),
            editor,
        }
    }

    /// The selected file carries a file-level note, or its editor is open:
    /// file-note rows exist — even for a file with no lines.
    fn has_file_note(&self) -> bool {
        let Some(file) = self.selected_file() else {
            return false;
        };
        if let Some(ed) = &self.editor
            && ed.is_file_level()
            && ed.file == file
        {
            return true;
        }
        self.session
            .annotations()
            .get(file, 0, Kind::File)
            .is_some()
    }

    pub(super) fn draw_diff(&mut self, f: &mut ratatui::Frame, area: Rect) {
        use unicode_width::UnicodeWidthStr;
        let focused = self.pane == Pane::Diff;
        let inner = area;

        // A file with no lines still shows its file-level note rows; only a
        // file with neither goes straight to the placeholder.
        let empty = self.diff_lines().next().is_none();
        if empty && !self.has_file_note() {
            if self.done_reviewing() {
                self.draw_centered_prompt(
                    f,
                    inner,
                    &["Time to send your comments to the agent", "", "Press q"],
                );
            } else if self.nothing_to_review() {
                self.draw_centered_prompt(f, inner, &["No changes to review", "", "Press q"]);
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
        // The file-level note leads its rows with the file-type icon.
        let file_icon = self
            .selected_file()
            .map(|p| self.icons.file(p))
            .unwrap_or("");
        // Rebuild the expanded rows only when content/layout/notes change;
        // cursor moves reuse the cache so scrolling large files stays cheap.
        let key = self.diff_key(inner.width);
        let ctx = RowsCtx {
            file: self.tree.selected(),
            session: &self.session,
            pal: &self.pal,
            icons: self.icons,
            num_width: nw,
            wrap: self.wrap,
            highlighted: &self.highlighted,
            editor: self.editor.as_ref(),
        };
        let (vrows, meta) = self.diff_cache.rows(
            key,
            || build_diff_rows(&ctx, inner.width),
            |li| build_line_by_index(&ctx, inner.width, li),
            || file_note_rows(&ctx, inner.width),
        );
        // Copies so the render loop below never borrows `self` while the
        // cached rows are alive.
        let cursor = self.cursor;
        let pal = self.pal;

        let cursor_v = vrows
            .iter()
            .position(|vr| vr.line == cursor && vr.first && !vr.note)
            .unwrap_or(0);
        let total = vrows.len();
        let mut start = cursor_v
            .saturating_sub(height / 2)
            .min(total.saturating_sub(height));
        // Only scroll when the editor's caret row would fall below the viewport;
        // a short note keeps the cursor exactly where it was (no jump on `a`).
        if let Some(last) = vrows.iter().rposition(|vr| vr.note && vr.caret)
            && last >= start + height
        {
            start = last.saturating_sub(height.saturating_sub(1));
        }
        let mut out: Vec<Line> = Vec::new();
        let mut caret_pos: Option<(u16, u16)> = None;
        for (row_idx, vr) in vrows[start..(start + height).min(total)].iter().enumerate() {
            let VisualRow {
                line: li,
                first,
                note,
                file: file_row,
                caret: ed_caret,
                spans: content,
            } = vr;
            if *note && *file_row {
                // A file-level note row: no code row to mirror, so only the
                // thread column carries a tint (the note color) while the
                // number, pad and separator columns stay transparent; the
                // file-type icon in the note color leads the first row where
                // a line note carries its hook.
                // Rex drops a truecolor background when the SGR also resets
                // the foreground (39;48;2;...), so the thread span carries an
                // explicit foreground.
                let shade = |s: Style, b: Option<Color>| match b {
                    Some(b) => {
                        let s = s.bg(b);
                        match s.fg {
                            None | Some(Color::Reset) => s.fg(pal.gray),
                            _ => s,
                        }
                    }
                    None => s,
                };
                let mut spans = Vec::new();
                let mut w = gw;
                spans.push(Span::styled(" ", shade(Style::default(), Some(pal.note))));
                spans.push(Span::styled(" ".repeat(nw), Style::default()));
                spans.push(Span::styled(" ", Style::default()));
                spans.push(Span::styled(" ", Style::default()));
                let pad = file_icon.width() + 1;
                if *first {
                    spans.push(Span::styled(file_icon, Style::default().fg(pal.note)));
                    spans.push(Span::styled(" ", Style::default()));
                } else {
                    spans.push(Span::styled(" ".repeat(pad), Style::default()));
                }
                w += pad;
                for (c, t) in content {
                    w += t.width();
                    spans.push(Span::styled(
                        t.as_str(),
                        Style::default().fg(*c).add_modifier(Modifier::ITALIC),
                    ));
                }
                if *ed_caret {
                    // The terminal's own cursor marks the input position.
                    let x = inner.x + (w as u16).min(inner.width.saturating_sub(1));
                    caret_pos = Some((x, inner.y + row_idx as u16));
                }
                out.push(Line::from(spans));
                continue;
            }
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
                            None | Some(Color::Reset) => s.fg(pal.gray),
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
                spans.push(Span::styled(" ", shade(Style::default(), Some(pal.note))));
                spans.push(Span::styled(" ".repeat(nw), gbg(Style::default())));
                spans.push(Span::styled(" ", gbg(Style::default())));
                spans.push(Span::styled(" ", nbg(Style::default())));
                let pad = hook.width() + 1;
                if *first {
                    spans.push(Span::styled(
                        hook,
                        nbg(Style::default().fg(pal.note).add_modifier(Modifier::BOLD)),
                    ));
                    spans.push(Span::styled(" ", nbg(Style::default())));
                } else {
                    spans.push(Span::styled(" ".repeat(pad), nbg(Style::default())));
                }
                w += pad;
                for (c, t) in content {
                    w += t.width();
                    spans.push(Span::styled(
                        t.as_str(),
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
            let is_cursor = *li == cursor && focused;
            // As in the note row, blank spans need an explicit fg so Rex keeps
            // the truecolor background (it drops bg on a 39;48;2;... SGR).
            let apply = |s: Style, b: Option<Color>| match b {
                Some(b) => {
                    let s = s.bg(b);
                    match s.fg {
                        None => s.fg(pal.gray),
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
                    apply(s, Some(pal.note))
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
                    m.num_s.as_str(),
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
                spans.push(Span::styled(t.as_str(), bg(st)));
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
        if empty {
            // The file has no lines: the placeholder sits under the note rows.
            let rendered = (start + height).min(total) - start;
            let below = Rect {
                x: inner.x,
                y: inner.y + rendered as u16,
                width: inner.width,
                height: inner.height.saturating_sub(rendered as u16),
            };
            if below.height > 0 {
                f.render_widget(Paragraph::new("No changes in this mode"), below);
            }
        }
        if let Some(pos) = caret_pos {
            f.set_cursor_position(pos);
        }
    }
}

/// Immutable inputs to row expansion, so the builder runs without the Tui
/// (and stays unit-testable on its own).
pub(super) struct RowsCtx<'a> {
    pub(super) file: Option<&'a str>,
    pub(super) session: &'a Session,
    pub(super) pal: &'a Palette,
    pub(super) icons: IconSet,
    pub(super) num_width: usize,
    pub(super) wrap: bool,
    pub(super) highlighted: &'a [Vec<(Role, String)>],
    pub(super) editor: Option<&'a Editor>,
}

/// Expand logical lines into visual rows (wrap), tagging each with its
/// logical line so scrolling and the cursor operate in visual rows. The
/// file-level note's rows come first, above the first line; note rows follow
/// their annotated line; while the inline editor is open on a line, its text
/// replaces the saved note and carries the caret.
pub(super) fn build_diff_rows(ctx: &RowsCtx, width: u16) -> (Vec<VisualRow>, Vec<DiffMeta>) {
    let mut vrows: Vec<VisualRow> = file_note_rows(ctx, width);
    let mut meta: Vec<DiffMeta> = Vec::new();
    if let Some(f) = ctx.file.and_then(|p| ctx.session.file(p)) {
        for (li, dl) in f.lines().enumerate() {
            let (rows, m) = build_line_rows(ctx, width, li, dl);
            vrows.extend(rows);
            meta.push(m);
        }
    }
    (vrows, meta)
}

/// The file-level note rows, above the first line. While the file editor is
/// open on this file, its text replaces the saved note and carries the caret.
fn file_note_rows(ctx: &RowsCtx, width: u16) -> Vec<VisualRow> {
    use unicode_width::UnicodeWidthStr;
    let Some(file) = ctx.file else {
        return Vec::new();
    };
    let editing = match ctx.editor {
        Some(ed) => ed.is_file_level() && ed.file == file,
        None => false,
    };
    let text: Option<String> = if editing {
        ctx.editor.map(|ed| ed.text.clone())
    } else {
        ctx.session
            .annotations()
            .get(file, 0, Kind::File)
            .map(|a| a.text.clone())
    };
    let Some(text) = text else {
        return Vec::new();
    };
    let icon = ctx.icons.file(file);
    let note_pre = ctx.num_width + 3 + icon.width() + 1;
    let note_avail = (width as usize).saturating_sub(note_pre).max(1);
    let rows = wrap_spans(vec![(ctx.pal.note, text)], note_avail);
    let n = rows.len();
    rows.into_iter()
        .enumerate()
        .map(|(r, row)| VisualRow {
            // Not a logical line: `usize::MAX` can never index `meta`.
            line: usize::MAX,
            first: r == 0,
            note: true,
            file: true,
            caret: editing && r + 1 == n,
            spans: row,
        })
        .collect()
}

/// The visual rows and metadata of one logical line: its wrapped code rows,
/// then the note rows for its annotation. The single-line builder the cache
/// splices in when only the editor's text changed.
fn build_line_by_index(ctx: &RowsCtx, width: u16, li: usize) -> Option<(Vec<VisualRow>, DiffMeta)> {
    let dl = ctx
        .file
        .and_then(|p| ctx.session.file(p))
        .and_then(|f| f.lines().nth(li))?;
    Some(build_line_rows(ctx, width, li, dl))
}

/// The per-logical-line body of the row expansion: target lookup, note rows,
/// wrap, and render metadata.
fn build_line_rows(
    ctx: &RowsCtx,
    width: u16,
    li: usize,
    dl: &DiffLine,
) -> (Vec<VisualRow>, DiffMeta) {
    use unicode_width::UnicodeWidthStr;
    let nw = ctx.num_width;
    let gw = nw + 3;
    let avail = (width as usize).saturating_sub(gw);
    let hook = "\u{21B3}"; // ↳
    let note_pre = gw + hook.width() + 1;
    let note_avail = (width as usize).saturating_sub(note_pre).max(1);

    let target = line_target(ctx.file, dl);
    let saved = target
        .and_then(|(file, line, kind)| ctx.session.annotations().get(file, line, kind))
        .map(|a| a.text.clone());
    // While the inline editor is open on this line, it replaces the
    // saved note and renders in place with a caret.
    let editing = match (ctx.editor, target) {
        (Some(ed), Some((file, line, kind))) => {
            ed.line != 0 && ed.file == file && ed.line == line && ed.kind == kind
        }
        _ => false,
    };
    let ann: Option<String> = if editing {
        ctx.editor.map(|ed| ed.text.clone())
    } else {
        saved
    };
    let has_ann = ann.is_some();
    let (line_bg, gut_bg) = match dl.kind {
        LineKind::Added => (Some(ctx.pal.added_bg), Some(ctx.pal.added_gut)),
        LineKind::Removed => (Some(ctx.pal.removed_bg), Some(ctx.pal.removed_gut)),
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
        LineKind::Added => ctx.pal.num_added,
        LineKind::Removed => ctx.pal.num_removed,
        LineKind::Context => ctx.pal.num_context,
    };
    let content: Vec<(Color, String)> = match ctx.highlighted.get(li) {
        Some(hl) => hl
            .iter()
            .map(|(r, t)| (role_color(*r, ctx.pal.text), t.clone()))
            .collect(),
        None => vec![(ctx.pal.text, dl.text.clone())],
    };
    let rows = if ctx.wrap && avail > 0 {
        wrap_spans(content, avail)
    } else {
        vec![content]
    };
    let mut line_rows: Vec<VisualRow> = rows
        .into_iter()
        .enumerate()
        .map(|(r, row)| VisualRow {
            line: li,
            first: r == 0,
            note: false,
            file: false,
            caret: false,
            spans: row,
        })
        .collect();
    if let Some(text) = &ann {
        let nrows = wrap_spans(vec![(ctx.pal.note, text.clone())], note_avail);
        let n = nrows.len();
        for (r, row) in nrows.into_iter().enumerate() {
            line_rows.push(VisualRow {
                line: li,
                first: r == 0,
                note: true,
                file: false,
                caret: editing && r + 1 == n,
                spans: row,
            });
        }
    }
    let meta = DiffMeta {
        line_bg,
        gut_bg,
        sel: match dl.kind {
            LineKind::Added => ctx.pal.sel_added,
            LineKind::Removed => ctx.pal.sel_removed,
            LineKind::Context => ctx.pal.sel_active,
        },
        num_s,
        num_color,
        thread: has_ann,
        dim: dl.kind == LineKind::Removed,
    };
    (line_rows, meta)
}

/// The annotation target a diff line names: (file, line, side).
fn line_target<'a>(file: Option<&'a str>, dl: &DiffLine) -> Option<(&'a str, usize, Kind)> {
    let (num, kind) = match dl.kind {
        LineKind::Removed => (dl.old_line?, Kind::Removed),
        LineKind::Added => (dl.new_line?, Kind::Added),
        LineKind::Context => (dl.new_line?, Kind::Context),
    };
    Some((file?, num, kind))
}

/// Per-logical-line rendering metadata for the diff pane.
#[derive(PartialEq, Debug)]
pub(super) struct DiffMeta {
    pub(super) line_bg: Option<Color>,
    pub(super) gut_bg: Option<Color>,
    pub(super) sel: Color,
    pub(super) num_s: String,
    pub(super) num_color: Color,
    pub(super) thread: bool,
    pub(super) dim: bool,
}

/// Cache key for the expanded diff rows: rebuild only when these change, so
/// navigating (cursor moves) reuses the rows instead of re-wrapping the file.
#[derive(PartialEq)]
pub(super) struct DiffKey {
    file: String,
    version: u64,
    wrap: bool,
    width: u16,
    nw: usize,
    anns: u64,
    /// The open editor: its target and text.
    editor: Option<EditorRef>,
}

/// The open editor's target: a line note's logical line, or the file note.
#[derive(PartialEq)]
enum EditorRef {
    Line { li: usize, text: String },
    File { text: String },
}

/// What a text-only editor change touches: the logical line whose rows are
/// rebuilt, or the file-note block.
enum EditorChange {
    Line(usize),
    File,
}

/// Expanded-rows cache: holds the last key and its rows, so cursor moves
/// reuse them instead of re-wrapping the whole file. A change confined to
/// the editor's text rebuilds only the touched block — that logical line's
/// rows, or the file-note rows — and splices it in: the per-keystroke path
/// while typing a note.
#[derive(Default)]
pub(super) struct DiffCache {
    key: Option<DiffKey>,
    rows: Vec<VisualRow>,
    meta: Vec<DiffMeta>,
}

impl DiffCache {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// The rows for `key`. An identical key reuses the cache; a change
    /// confined to the editor's text rebuilds only the touched block
    /// (`build_line` for a line, `build_file` for the file note) and splices
    /// it in; anything else rebuilds through `build_all`.
    pub(super) fn rows(
        &mut self,
        key: DiffKey,
        build_all: impl FnOnce() -> (Vec<VisualRow>, Vec<DiffMeta>),
        build_line: impl FnOnce(usize) -> Option<(Vec<VisualRow>, DiffMeta)>,
        build_file: impl FnOnce() -> Vec<VisualRow>,
    ) -> (&[VisualRow], &[DiffMeta]) {
        if self.key.as_ref() == Some(&key) {
            return (&self.rows, &self.meta);
        }
        match self.editor_change(&key) {
            Some(EditorChange::File) => {
                if let Some(start) = self.rows.iter().position(|r| r.file) {
                    let end = start
                        + self.rows[start..]
                            .iter()
                            .position(|r| !r.file)
                            .unwrap_or(self.rows.len() - start);
                    let file_rows = build_file();
                    self.rows.splice(start..end, file_rows);
                    self.key = Some(key);
                    return (&self.rows, &self.meta);
                }
            }
            Some(EditorChange::Line(li)) => {
                if li < self.meta.len()
                    && let Some(start) = self.rows.iter().position(|r| r.line == li)
                    && let Some((line_rows, m)) = build_line(li)
                {
                    // Rows are ordered by logical line: cut the old block and
                    // stitch the rebuilt one in. Rows of other lines keep
                    // their identity and only shift position.
                    let block = start
                        + self.rows[start..]
                            .iter()
                            .position(|r| r.line != li)
                            .unwrap_or(self.rows.len() - start);
                    self.rows.splice(start..block, line_rows);
                    self.meta[li] = m;
                    self.key = Some(key);
                    return (&self.rows, &self.meta);
                }
            }
            None => {}
        }
        let (rows, meta) = build_all();
        self.rows = rows;
        self.meta = meta;
        self.key = Some(key);
        (&self.rows, &self.meta)
    }

    /// What a text-only editor change touches: the key matches the cached one
    /// everywhere except the editor text, on the same target. `None` for
    /// every other change — note presence, layout, or snapshot state moved,
    /// so a full rebuild is required.
    fn editor_change(&self, key: &DiffKey) -> Option<EditorChange> {
        let old = self.key.as_ref()?;
        if old.file != key.file
            || old.version != key.version
            || old.wrap != key.wrap
            || old.width != key.width
            || old.nw != key.nw
            || old.anns != key.anns
        {
            return None;
        }
        match (old.editor.as_ref(), key.editor.as_ref()) {
            (Some(EditorRef::Line { li, .. }), Some(EditorRef::Line { li: next, .. }))
                if li == next =>
            {
                Some(EditorChange::Line(*li))
            }
            (Some(EditorRef::File { .. }), Some(EditorRef::File { .. })) => {
                Some(EditorChange::File)
            }
            _ => None,
        }
    }
}

/// A visual diff row: one wrapped row of a logical line, of its note, or of
/// the file-level note (`file`; `line` is then `usize::MAX`, never a `meta`
/// index).
#[derive(PartialEq, Debug)]
pub(super) struct VisualRow {
    pub(super) line: usize,
    pub(super) first: bool,
    pub(super) note: bool,
    pub(super) file: bool,
    pub(super) caret: bool,
    pub(super) spans: Vec<(Color, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn row(li: usize) -> VisualRow {
        VisualRow {
            line: li,
            first: true,
            note: false,
            file: false,
            caret: false,
            spans: Vec::new(),
        }
    }

    fn note_row(li: usize) -> VisualRow {
        VisualRow {
            line: li,
            first: true,
            note: true,
            file: false,
            caret: false,
            spans: Vec::new(),
        }
    }

    fn file_row() -> VisualRow {
        VisualRow {
            line: usize::MAX,
            first: true,
            note: true,
            file: true,
            caret: false,
            spans: Vec::new(),
        }
    }

    fn meta() -> DiffMeta {
        DiffMeta {
            line_bg: None,
            gut_bg: None,
            sel: Color::Reset,
            num_s: String::new(),
            num_color: Color::Reset,
            thread: false,
            dim: false,
        }
    }

    fn key(editor: Option<EditorRef>) -> DiffKey {
        DiffKey {
            file: "a.rs".into(),
            version: 1,
            wrap: true,
            width: 40,
            nw: 3,
            anns: 0,
            editor,
        }
    }

    fn line_key(li: usize, text: &str) -> DiffKey {
        key(Some(EditorRef::Line {
            li,
            text: text.into(),
        }))
    }

    fn file_key(text: &str) -> DiffKey {
        key(Some(EditorRef::File { text: text.into() }))
    }

    #[test]
    fn cache_rebuilds_only_when_the_key_changes() {
        let mut cache = DiffCache::new();
        let mut builds = 0;
        let (rows, _) = cache.rows(
            key(None),
            || {
                builds += 1;
                (vec![row(0)], vec![meta()])
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(builds, 1);
        assert_eq!(rows.len(), 1);
        // Same key: reused, not rebuilt.
        let (rows, _) = cache.rows(
            key(None),
            || {
                builds += 1;
                (Vec::new(), Vec::new())
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(builds, 1);
        assert_eq!(rows.len(), 1, "the cached rows are reused");
        // A different key rebuilds.
        let changed = DiffKey {
            width: 80,
            ..key(None)
        };
        cache.rows(
            changed,
            || {
                builds += 1;
                (Vec::new(), Vec::new())
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(builds, 2);
    }

    #[test]
    fn editor_text_change_splices_without_a_full_rebuild() {
        let mut cache = DiffCache::new();
        let mut full = 0;
        let mut spliced = 0;
        // Lines 0, 1, 2; the editor's note row sits under line 1.
        cache.rows(
            line_key(1, "x"),
            || {
                full += 1;
                (
                    vec![row(0), note_row(1), row(2)],
                    vec![meta(), meta(), meta()],
                )
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(full, 1);
        // Typing only changes the text: one line rebuilt, nothing else.
        let (rows, meta) = cache.rows(
            line_key(1, "xy"),
            || {
                full += 1;
                panic!("a text-only change must not rebuild the whole file")
            },
            |li| {
                spliced += 1;
                assert_eq!(li, 1);
                Some((vec![note_row(1), note_row(1)], meta()))
            },
            || panic!("the file builder must not run"),
        );
        assert_eq!(full, 1);
        assert_eq!(spliced, 1);
        // The note grew to two rows; line 2 shifted down, its identity intact.
        let lines: Vec<usize> = rows.iter().map(|r| r.line).collect();
        assert_eq!(lines, vec![0, 1, 1, 2]);
        assert_eq!(meta.len(), 3);
    }

    #[test]
    fn file_editor_text_change_splices_the_file_block() {
        let mut cache = DiffCache::new();
        let mut full = 0;
        // The file-note block sits above the code rows.
        cache.rows(
            file_key("x"),
            || {
                full += 1;
                (vec![file_row(), row(0), row(1)], vec![meta(), meta()])
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(full, 1);
        // Typing changes only the file-note text: the block is rebuilt and
        // spliced, the code rows are not touched.
        let (rows, meta) = cache.rows(
            file_key("xy"),
            || {
                full += 1;
                panic!("a text-only file-note change must not rebuild everything")
            },
            |_| panic!("the line builder must not run"),
            || vec![file_row(), file_row()],
        );
        assert_eq!(full, 1);
        let is_file: Vec<bool> = rows.iter().map(|r| r.file).collect();
        assert_eq!(is_file, vec![true, true, false, false]);
        assert_eq!(meta.len(), 2);
    }

    #[test]
    fn other_editor_changes_rebuild_everything() {
        let mut cache = DiffCache::new();
        cache.rows(
            key(None),
            || (vec![row(0)], vec![meta()]),
            |_| None,
            Vec::new,
        );
        // Opening (None -> Some), switching targets (line <-> line, line <->
        // file), and closing (Some -> None) change note presence or the
        // target. All rebuild.
        let mut full = 0;
        cache.rows(
            line_key(0, "x"),
            || {
                full += 1;
                (vec![row(0)], vec![meta()])
            },
            |_| None,
            Vec::new,
        );
        cache.rows(
            line_key(1, "x"),
            || {
                full += 1;
                (vec![row(0)], vec![meta()])
            },
            |_| None,
            Vec::new,
        );
        cache.rows(
            file_key("x"),
            || {
                full += 1;
                (vec![row(0)], vec![meta()])
            },
            |_| None,
            Vec::new,
        );
        cache.rows(
            key(None),
            || {
                full += 1;
                (vec![row(0)], vec![meta()])
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(full, 4);
    }

    #[test]
    fn splice_falls_back_to_a_full_rebuild_when_inconsistent() {
        // The target line lies beyond the cached logical lines.
        let mut cache = DiffCache::new();
        cache.rows(
            line_key(5, "x"),
            || (vec![row(0), row(1)], vec![meta(), meta()]),
            |_| None,
            Vec::new,
        );
        let mut full = 0;
        cache.rows(
            line_key(5, "y"),
            || {
                full += 1;
                (vec![row(0), row(1)], vec![meta(), meta()])
            },
            |_| panic!("out-of-bounds splice must not call the line builder"),
            Vec::new,
        );
        assert_eq!(full, 1);

        // The single-line builder cannot resolve the line: full rebuild.
        let mut cache = DiffCache::new();
        cache.rows(
            line_key(1, "x"),
            || (vec![row(0), row(1)], vec![meta(), meta()]),
            |_| None,
            Vec::new,
        );
        cache.rows(
            line_key(1, "y"),
            || {
                full += 1;
                (vec![row(0), row(1)], vec![meta(), meta()])
            },
            |_| None,
            Vec::new,
        );
        assert_eq!(full, 2);

        // The file-note block is missing from the cached rows: full rebuild.
        let mut cache = DiffCache::new();
        cache.rows(
            file_key("x"),
            || (vec![row(0)], vec![meta()]),
            |_| None,
            Vec::new,
        );
        cache.rows(
            file_key("y"),
            || {
                full += 1;
                (vec![row(0)], vec![meta()])
            },
            |_| None,
            || panic!("no file block to splice"),
        );
        assert_eq!(full, 3);
    }
}
