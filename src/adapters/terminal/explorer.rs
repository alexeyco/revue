//! Explorer pane rendering.

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::core::domain::filetype;

use super::Pane;
use super::Tui;
use super::palette::file_icon_color;

impl Tui {
    pub(super) fn draw_tree(&self, f: &mut ratatui::Frame, area: Rect) {
        use unicode_width::UnicodeWidthStr;
        let focused = self.pane == Pane::Tree;
        let width = area.width.saturating_sub(1) as usize;
        let selected = self.selected_file();
        // Scroll like the diff pane: the selected row stays centered in view,
        // so the cursor never walks off-screen in long listings.
        let height = area.height as usize;
        let total = self.tree.rows().len();
        let sel_row = self.tree.selected_row().unwrap_or(0);
        let start = sel_row
            .saturating_sub(height / 2)
            .min(total.saturating_sub(height));
        let mut lines: Vec<Line> = Vec::new();
        for row in self.tree.rows().iter().skip(start) {
            let is_sel = !row.is_dir && selected == Some(row.path.as_str());
            let reviewed = !row.is_dir && self.session.is_reviewed(&row.path);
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
                    file_icon_color(filetype::from_path(&row.path)),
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
                let count = self.session.annotations().count_for(&row.path);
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
        if self.tree.rows().is_empty() && !self.done_reviewing() && !self.nothing_to_review() {
            lines.push(Line::from("No files"));
        }
        f.render_widget(
            Paragraph::new(lines).style(Style::default().fg(self.pal.gray)),
            area,
        );
    }
}
