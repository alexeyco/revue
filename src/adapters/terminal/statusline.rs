//! Transparent statusline: mode, indicators, counts, state.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::core::domain::filter::FilterMode;

use super::Tui;

impl Tui {
    pub(super) fn draw_statusline(&self, f: &mut ratatui::Frame, area: Rect) {
        let mode_color = match self.session.mode() {
            FilterMode::Changed => self.pal.cyan,
            FilterMode::All => self.pal.yellow,
        };
        let mode = Span::styled(
            format!("{} {}  ", self.icons.mode(), self.session.mode().label()),
            Style::default().fg(mode_color).add_modifier(Modifier::BOLD),
        );
        // Toggle indicators: gray when off, their own color + bold when on.
        let mut indicators: Vec<Span> = Vec::new();
        for (icon, on, color) in [
            (
                self.icons.hide_reviewed(),
                self.session.hide_reviewed(),
                self.pal.green,
            ),
            (
                self.icons.annotated(),
                self.session.annotated_only(),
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
            self.session.files().len(),
            self.icons.reviewed(),
            self.session.reviewed_count(),
            self.icons.comment(),
            self.session.annotations().len(),
        );
        // Error / editor state lives in the diff segment; `? help` stays right
        // of the explorer segment.
        let state: Option<Span> = if let Some(err) = self.session.error() {
            Some(Span::styled(
                format!(" {} — R retry", err),
                Style::default().fg(self.pal.red),
            ))
        } else if let Some(ed) = &self.editor {
            let text = if ed.is_file_level() {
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
            self.status_segment(f, cols[0], Line::from(mode), "? help");
            // Diff segment: indicators aligned under the first code column
            // (past the gutter), then editor/error state; counts right.
            let mut diff_left = vec![Span::raw(" ".repeat(self.num_width + 3))];
            diff_left.extend(indicators);
            if let Some(s) = state {
                diff_left.push(s);
            }
            self.status_segment(f, cols[1], Line::from(diff_left), &counts);
        } else {
            let mut left = vec![mode];
            left.extend(indicators);
            left.push(
                state
                    .unwrap_or_else(|| Span::styled(" ? help", Style::default().fg(self.pal.gray))),
            );
            self.status_segment(f, area, Line::from(left), &counts);
        }
    }

    /// One statusline segment: `left` pinned left, `right` pinned right.
    fn status_segment(&self, f: &mut ratatui::Frame, area: Rect, left: Line, right: &str) {
        use unicode_width::UnicodeWidthStr;
        let right_w = (right.width() as u16).saturating_add(1);
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(0), Constraint::Length(right_w)])
            .split(area);
        f.render_widget(Paragraph::new(left), cols[0]);
        f.render_widget(
            Paragraph::new(right.to_string()).style(Style::default().fg(self.pal.gray)),
            cols[1],
        );
    }
}
