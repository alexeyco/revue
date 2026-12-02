//! Diff pane: visual-row expansion, caching, and rendering.

use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::core::application::session::Session;
use crate::core::domain::annotation::Kind;
use crate::core::domain::diff::{DiffLine, LineKind};
use crate::core::domain::syntax::Role;

use super::Pane;
use super::Tui;
use super::editor::Editor;
use super::palette::{Palette, role_color};
use super::wrap::wrap_spans;

impl Tui {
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

    /// Cache key for the expanded diff rows (content, layout, notes, editor).
    fn diff_key(&self, width: u16) -> DiffKey {
        let file = self.selected_file().unwrap_or("").to_string();
        let editor = self.editor.as_ref().and_then(|ed| {
            (ed.line != 0 && ed.file == file).then(|| (ed.line, ed.kind, ed.text.clone()))
        });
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

    pub(super) fn draw_diff(&mut self, f: &mut ratatui::Frame, area: Rect) {
        use unicode_width::UnicodeWidthStr;
        let focused = self.pane == Pane::Diff;
        let inner = area;

        if self.diff_lines().next().is_none() {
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
        let ctx = RowsCtx {
            file: self.tree.selected(),
            session: &self.session,
            pal: &self.pal,
            num_width: nw,
            wrap: self.wrap,
            highlighted: &self.highlighted,
            editor: self.editor.as_ref(),
        };
        let (vrows, meta) = self
            .diff_cache
            .rows(key, || build_diff_rows(&ctx, inner.width));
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
                caret: ed_caret,
                spans: content,
            } = vr;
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
    pub(super) num_width: usize,
    pub(super) wrap: bool,
    pub(super) highlighted: &'a [Vec<(Role, String)>],
    pub(super) editor: Option<&'a Editor>,
}

/// Expand logical lines into visual rows (wrap), tagging each with its
/// logical line so scrolling and the cursor operate in visual rows. Note rows
/// follow their annotated line; while the inline editor is open on a line, its
/// text replaces the saved note and carries the caret.
pub(super) fn build_diff_rows(ctx: &RowsCtx, width: u16) -> (Vec<VisualRow>, Vec<DiffMeta>) {
    use unicode_width::UnicodeWidthStr;
    let nw = ctx.num_width;
    let gw = nw + 3;
    let avail = (width as usize).saturating_sub(gw);
    let hook = "\u{21B3}"; // ↳
    let note_pre = gw + hook.width() + 1;
    let note_avail = (width as usize).saturating_sub(note_pre).max(1);
    let mut meta: Vec<DiffMeta> = Vec::new();
    let mut vrows: Vec<VisualRow> = Vec::new();
    let lines = ctx
        .file
        .and_then(|p| ctx.session.file(p))
        .into_iter()
        .flat_map(|f| f.lines());
    for (i, dl) in lines.enumerate() {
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
        let content: Vec<(Color, String)> = match ctx.highlighted.get(i) {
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
        for (r, row) in rows.into_iter().enumerate() {
            vrows.push(VisualRow {
                line: i,
                first: r == 0,
                note: false,
                caret: false,
                spans: row,
            });
        }
        if let Some(text) = &ann {
            let nrows = wrap_spans(vec![(ctx.pal.note, text.clone())], note_avail);
            let n = nrows.len();
            for (r, row) in nrows.into_iter().enumerate() {
                vrows.push(VisualRow {
                    line: i,
                    first: r == 0,
                    note: true,
                    caret: editing && r + 1 == n,
                    spans: row,
                });
            }
        }
        meta.push(DiffMeta {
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
        });
    }
    (vrows, meta)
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
    editor: Option<(usize, Kind, String)>,
}

/// Expanded-rows cache: holds the last key and its rows, so cursor moves
/// reuse them instead of re-wrapping the whole file.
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

    /// The rows for `key`, rebuilding through `build` only when the key changed.
    pub(super) fn rows(
        &mut self,
        key: DiffKey,
        build: impl FnOnce() -> (Vec<VisualRow>, Vec<DiffMeta>),
    ) -> (&[VisualRow], &[DiffMeta]) {
        if self.key.as_ref() != Some(&key) {
            let (rows, meta) = build();
            self.rows = rows;
            self.meta = meta;
            self.key = Some(key);
        }
        (&self.rows, &self.meta)
    }
}

/// A visual diff row: one wrapped row of a logical line (or of its note).
pub(super) struct VisualRow {
    pub(super) line: usize,
    pub(super) first: bool,
    pub(super) note: bool,
    pub(super) caret: bool,
    pub(super) spans: Vec<(Color, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_rebuilds_only_when_the_key_changes() {
        let mut cache = DiffCache::new();
        let key = || DiffKey {
            file: "a.rs".into(),
            version: 1,
            wrap: true,
            width: 40,
            nw: 3,
            anns: 0,
            editor: None,
        };
        let mut builds = 0;
        let rows = cache.rows(key(), || {
            builds += 1;
            (
                vec![VisualRow {
                    line: 0,
                    first: true,
                    note: false,
                    caret: false,
                    spans: Vec::new(),
                }],
                Vec::new(),
            )
        });
        assert_eq!(builds, 1);
        assert_eq!(rows.0.len(), 1);
        // Same key: reused, not rebuilt.
        let rows_again = cache.rows(key(), || {
            builds += 1;
            (Vec::new(), Vec::new())
        });
        assert_eq!(builds, 1);
        assert_eq!(rows_again.0.len(), 1, "the cached rows are reused");
        // A different key rebuilds.
        let changed = DiffKey { width: 80, ..key() };
        cache.rows(changed, || {
            builds += 1;
            (Vec::new(), Vec::new())
        });
        assert_eq!(builds, 2);
    }
}
