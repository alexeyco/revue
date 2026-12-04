//! The line tokenizer: a character scanner (strings, comments, numbers,
//! keywords, markdown, `key:` pairs) with block-comment / template-string
//! state carried across lines. Pure; operates on one line at a time.

use crate::core::domain::filetype::Lang;
use crate::core::domain::syntax::Role;

use super::keywords::LangSpec;

/// State carried across the lines of one file.
#[derive(Clone, Copy, Default)]
pub(super) struct State {
    block: bool,
    tpl: bool,
}

pub(super) fn tokenize_line(
    line: &str,
    lang: Lang,
    spec: &LangSpec,
    state: State,
) -> (Vec<(Role, String)>, State) {
    let mut open = state;
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();

    if lang == Lang::Markdown {
        let hashes = chars.iter().take_while(|&&c| c == '#').count();
        if (1..=6).contains(&hashes)
            && chars
                .get(hashes)
                .map(|c| c.is_whitespace())
                .unwrap_or(false)
        {
            return (vec![(Role::Keyword, line.to_string())], open);
        }
        let mut runs = Vec::new();
        let mut at = 0;
        let mut i = 0;
        while i < n {
            if chars[i] == '`'
                && let Some(rel) = chars[i + 1..].iter().position(|&c| c == '`')
            {
                let end = i + 1 + rel;
                push(&mut runs, slice(&chars, at, i), Role::Plain);
                push(&mut runs, slice(&chars, i, end + 1), Role::Str);
                at = end + 1;
                i = end + 1;
                continue;
            }
            i += 1;
        }
        push(&mut runs, slice(&chars, at, n), Role::Plain);
        return (runs, open);
    }

    let mut runs: Vec<(Role, String)> = Vec::new();
    let mut plain = String::new();
    let mut at_line_start = true;
    let mut i = 0;
    macro_rules! flush {
        () => {
            push(&mut runs, std::mem::take(&mut plain), Role::Plain);
        };
    }
    while i < n {
        let c = chars[i];
        if open.block {
            if let Some(pos) = find_sub(&chars, i, &['*', '/']) {
                push(&mut runs, slice(&chars, i, pos + 2), Role::Comment);
                open.block = false;
                i = pos + 2;
            } else {
                push(&mut runs, slice(&chars, i, n), Role::Comment);
                i = n;
            }
            at_line_start = false;
            continue;
        }
        if open.tpl {
            let mut j = i;
            while j < n && chars[j] != '`' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            push(&mut runs, slice(&chars, i, j + 1), Role::Str);
            open.tpl = j >= n;
            i = j + 1;
            at_line_start = false;
            continue;
        }
        if spec.block && i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
            flush!();
            if let Some(pos) = find_sub(&chars, i + 2, &['*', '/']) {
                push(&mut runs, slice(&chars, i, pos + 2), Role::Comment);
                i = pos + 2;
            } else {
                push(&mut runs, slice(&chars, i, n), Role::Comment);
                open.block = true;
                i = n;
            }
            at_line_start = false;
            continue;
        }
        if spec.angle && chars[i..].starts_with(&['<', '!', '-', '-']) {
            flush!();
            if let Some(pos) = find_sub(&chars, i + 4, &['-', '-', '>']) {
                push(&mut runs, slice(&chars, i, pos + 3), Role::Comment);
                i = pos + 3;
            } else {
                push(&mut runs, slice(&chars, i, n), Role::Comment);
                open.block = true;
                i = n;
            }
            at_line_start = false;
            continue;
        }
        let two_slash = i + 1 < n && chars[i] == '/' && chars[i + 1] == '/';
        let two_dash = i + 1 < n && chars[i] == '-' && chars[i + 1] == '-';
        if (spec.slash && two_slash) || (spec.hash && c == '#') || (spec.dash && two_dash) {
            flush!();
            push(&mut runs, slice(&chars, i, n), Role::Comment);
            i = n;
            continue;
        }
        if c == '\'' || c == '"' || c == '`' {
            flush!();
            let mut j = i + 1;
            while j < n && chars[j] != c {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            push(&mut runs, slice(&chars, i, j + 1), Role::Str);
            if c == '`' && j >= n {
                open.tpl = true;
            }
            i = j + 1;
            at_line_start = false;
            continue;
        }
        if c.is_ascii_digit() && (i == 0 || !is_word(chars[i - 1])) {
            flush!();
            let mut j = i;
            while j < n && is_num_char(chars[j]) {
                j += 1;
            }
            push(&mut runs, slice(&chars, i, j), Role::Number);
            i = j;
            at_line_start = false;
            continue;
        }
        if is_word(c) {
            let mut j = i;
            while j < n && is_word(chars[j]) {
                j += 1;
            }
            let word = slice(&chars, i, j);
            let rest = slice(&chars, j, n);
            let rest_trim = rest.trim_start();
            if spec.keys
                && at_line_start
                && (rest_trim.starts_with(':') || rest_trim.starts_with('='))
            {
                flush!();
                push(&mut runs, word, Role::Key);
            } else {
                let lower = word.to_lowercase();
                if spec.kws.contains(&word.as_str()) || spec.kws.contains(&lower.as_str()) {
                    flush!();
                    push(&mut runs, word, Role::Keyword);
                } else {
                    plain.push_str(&word);
                }
            }
            i = j;
            at_line_start = false;
            continue;
        }
        if c != ' ' && c != '\t' {
            at_line_start = false;
        }
        plain.push(c);
        i += 1;
    }
    flush!();
    (runs, open)
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

fn is_num_char(c: char) -> bool {
    c.is_ascii_hexdigit() || matches!(c, 'x' | 'X' | '.' | '_')
}

fn push(runs: &mut Vec<(Role, String)>, text: String, role: Role) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut()
        && last.0 == role
    {
        last.1.push_str(&text);
        return;
    }
    runs.push((role, text));
}

fn find_sub(chars: &[char], from: usize, pat: &[char]) -> Option<usize> {
    (from..chars.len().saturating_sub(pat.len() - 1)).find(|&i| chars[i..i + pat.len()] == *pat)
}

fn slice(chars: &[char], a: usize, b: usize) -> String {
    chars[a..b.min(chars.len())].iter().collect()
}
