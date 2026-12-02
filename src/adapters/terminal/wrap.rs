//! Word-wrapping of colored spans into visual rows. Pure.

use ratatui::style::Color;

/// Word-wrap colored spans into visual rows of at most `width` display columns,
/// preserving each span's color. Breaks at spaces; over-long words hard-split.
pub(super) fn wrap_spans(spans: Vec<(Color, String)>, width: usize) -> Vec<Vec<(Color, String)>> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use proptest::prelude::*;
    use unicode_width::UnicodeWidthStr;

    fn spans(v: &[(Color, &str)]) -> Vec<(Color, String)> {
        v.iter().map(|(c, t)| (*c, t.to_string())).collect()
    }

    fn texts(rows: &[Vec<(Color, String)>]) -> Vec<String> {
        rows.iter()
            .map(|row| row.iter().map(|(_, t)| t.as_str()).collect())
            .collect()
    }

    #[test]
    fn wraps_at_word_boundaries() {
        let rows = wrap_spans(spans(&[(Color::Red, "hello world")]), 5);
        assert_eq!(texts(&rows), vec!["hello", "world"]);
    }

    #[test]
    fn trailing_spaces_fit_on_the_same_row() {
        // A space run that fits is kept; one that does not breaks the row.
        let rows = wrap_spans(spans(&[(Color::Red, "ab  cd")]), 4);
        assert_eq!(texts(&rows), vec!["ab  ", "cd"]);
    }

    #[test]
    fn overlong_word_hard_splits() {
        let rows = wrap_spans(spans(&[(Color::Red, "abcdefgh")]), 3);
        assert_eq!(texts(&rows), vec!["abc", "def", "gh"]);
    }

    #[test]
    fn colors_are_preserved_per_chunk() {
        let rows = wrap_spans(spans(&[(Color::Red, "aaa "), (Color::Blue, "bbbbb")]), 5);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][0], (Color::Red, "aaa".to_string()));
        assert_eq!(rows[1][0], (Color::Blue, "bbbbb".to_string()));
    }

    #[test]
    fn empty_input_yields_one_empty_row() {
        let rows = wrap_spans(Vec::new(), 10);
        assert_eq!(rows, vec![Vec::new()]);
    }

    #[test]
    fn zero_width_yields_rows_of_full_words() {
        // Width 0 cannot fit anything; the wrap still terminates and never
        // loops (each row breaks at the first character).
        let rows = wrap_spans(spans(&[(Color::Red, "ab")]), 0);
        assert_eq!(texts(&rows), vec!["a", "b"]);
    }

    fn arb_spans() -> BoxedStrategy<Vec<(Color, String)>> {
        let color = prop_oneof![Just(Color::Red), Just(Color::Green), Just(Color::Blue)];
        proptest::collection::vec((color, "[a-z ]{0,30}"), 0..5).boxed()
    }

    proptest! {
        #[test]
        fn rows_never_exceed_the_width(
            input in arb_spans(),
            width in 1usize..=60,
        ) {
            let rows = wrap_spans(input, width);
            prop_assert!(!rows.is_empty());
            for row in &rows {
                let w: usize = row.iter().map(|(_, t)| t.width()).sum();
                prop_assert!(w <= width, "row width {w} exceeds {width}");
            }
        }

        #[test]
        fn wrapping_preserves_every_non_space_character(
            input in arb_spans(),
            width in 1usize..=60,
        ) {
            let before: String = input.iter().map(|(_, t)| t.as_str()).collect();
            let after: String = wrap_spans(input, width)
                .iter()
                .flat_map(|row| row.iter().map(|(_, t)| t.as_str()))
                .collect();
            prop_assert_eq!(before.replace(' ', ""), after.replace(' ', ""));
        }
    }
}
