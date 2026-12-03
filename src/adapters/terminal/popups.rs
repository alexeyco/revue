//! Annotation list and key cheat sheet popups, and their modal state.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use super::Tui;

/// The modal popup state: at most one popup can be open at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Popup {
    None,
    /// The annotation list; `idx` is the chosen row.
    List {
        idx: usize,
    },
    Help,
}

/// Rows the annotation list shows before it starts scrolling.
const LIST_ROWS: usize = 12;

impl Tui {
    pub(super) fn draw_list(&self, f: &mut ratatui::Frame, area: Rect, idx: usize) {
        let w = 60.min(area.width.saturating_sub(4));
        let h = 14.min(area.height.saturating_sub(4));
        let popup = Rect {
            x: area.x + (area.width.saturating_sub(w)) / 2,
            y: area.y + (area.height.saturating_sub(h)) / 2,
            width: w,
            height: h,
        };
        f.render_widget(Clear, popup);
        // Scroll so the chosen row is always visible: the window follows the
        // cursor only once it would fall past the last row.
        let total = self.session.annotations().len();
        let start = idx
            .saturating_sub(LIST_ROWS - 1)
            .min(total.saturating_sub(LIST_ROWS));
        let mut lines: Vec<Line> = Vec::new();
        for (i, ann) in self
            .session
            .annotations()
            .ordered()
            .enumerate()
            .skip(start)
            .take(LIST_ROWS)
        {
            let style = if i == idx {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            let loc = if ann.line == 0 {
                "file".to_string()
            } else {
                ann.line.to_string()
            };
            // A multi-line note shows its first line in the one-row list.
            let first = ann.text.lines().next().unwrap_or("");
            lines.push(Line::from(Span::styled(
                format!("{}:{} {}", ann.file, loc, first),
                style,
            )));
        }
        let block = Block::default()
            .borders(Borders::ALL)
            .title("Annotations (Esc close)");
        f.render_widget(Paragraph::new(lines).block(block), popup);
    }

    pub(super) fn draw_help(&self, f: &mut ratatui::Frame, area: Rect) {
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
                    ("d / D", "delete line / file comment"),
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
