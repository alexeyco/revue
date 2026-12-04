//! Fast line lexer: a character scanner (keywords per language family,
//! strings, comments, numbers, markdown headings/inline code) with
//! block-comment / template-string state carried across lines. Much faster
//! than a full regex parser. Implements SyntaxPort.

mod keywords;
mod lexer;

use crate::core::application::ports::SyntaxPort;
use crate::core::domain::filetype;
use crate::core::domain::syntax::Role;

use keywords::spec;
use lexer::{State, tokenize_line};

/// Files larger than this are not highlighted.
const MAX_LINES: usize = 5000;

pub struct SyntaxAdapter;

impl SyntaxAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SyntaxAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntaxPort for SyntaxAdapter {
    fn highlight(&self, path: &str, lines: &[&str]) -> Vec<Vec<(Role, String)>> {
        if lines.len() > MAX_LINES {
            return lines
                .iter()
                .map(|l| vec![(Role::Plain, (*l).to_string())])
                .collect();
        }
        let lang = filetype::from_path(path);
        let spec = spec(lang);
        let mut state = State::default();
        lines
            .iter()
            .map(|line| {
                let (runs, next) = tokenize_line(line, lang, &spec, state);
                state = next;
                runs
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn hl(path: &str, lines: &[&str]) -> Vec<Vec<(Role, String)>> {
        SyntaxAdapter::new().highlight(path, lines)
    }

    fn roles(path: &str, line: &str) -> Vec<Role> {
        hl(path, &[line])[0].iter().map(|(r, _)| *r).collect()
    }

    #[test]
    fn rust_keyword_and_string_roles() {
        let roles = roles("a.rs", "fn main() { let x = \"hi\"; }");
        assert!(roles.contains(&Role::Keyword));
        assert!(roles.contains(&Role::Str));
    }

    #[test]
    fn unknown_extension_uses_generic_lexer() {
        let roles = roles("a.unknownext", "x = \"hi\" # note");
        assert!(roles.contains(&Role::Str));
        assert!(roles.contains(&Role::Comment));
    }

    #[test]
    fn block_comment_state_carries_across_lines() {
        let out = hl("a.rs", &["/* start", "still comment", "end */ let x = 1;"]);
        assert_eq!(out[0][0].0, Role::Comment);
        assert_eq!(out[1][0].0, Role::Comment);
        assert!(out[2].iter().any(|(r, _)| *r == Role::Keyword));
    }

    #[test]
    fn markdown_heading_and_inline_code() {
        let out = hl("a.md", &["# Title", "use `code` here"]);
        assert_eq!(out[0][0].0, Role::Keyword);
        assert!(out[1].iter().any(|(r, t)| *r == Role::Str && t == "`code`"));
    }

    #[test]
    fn oversized_file_is_plain() {
        let big: Vec<&str> = (0..MAX_LINES + 1).map(|_| "let x = 1;").collect();
        let out = SyntaxAdapter::new().highlight("a.rs", &big);
        assert_eq!(out[0], vec![(Role::Plain, "let x = 1;".to_string())]);
    }

    #[test]
    fn strings_with_escapes_stay_one_span() {
        let out = hl("a.rs", &["let s = \"a\\\"b\";"]);
        let text: String = out[0]
            .iter()
            .filter(|(r, _)| *r == Role::Str)
            .map(|(_, t)| t.as_str())
            .collect();
        assert_eq!(text, "\"a\\\"b\"");
    }

    #[test]
    fn template_string_spans_lines() {
        let out = hl("a.js", &["const s = `start", "end`;", "let x = 1;"]);
        assert!(out[0].iter().any(|(r, _)| *r == Role::Str));
        assert!(out[1].iter().any(|(r, _)| *r == Role::Str));
        assert!(!out[2].iter().any(|(r, _)| *r == Role::Str));
    }

    #[test]
    fn yaml_keys_and_midline_colons() {
        assert!(roles("a.yaml", "name: value").contains(&Role::Key));
        // A mid-line word followed by `:` is not a key.
        assert!(!roles("a.rs", "let x = a: 1").contains(&Role::Key));
        // JSON's keys sit after a brace or quote, never at line start,
        // so they highlight as strings, not keys.
        assert!(!roles("a.json", "{\"key\": 1}").contains(&Role::Key));
    }

    #[test]
    fn numbers_and_identifiers_differ() {
        let out = hl("a.rs", &["let x1 = 0xFF;"]);
        assert!(
            out[0]
                .iter()
                .any(|(r, t)| *r == Role::Number && t == "0xFF")
        );
        // Identifiers stay plain (merged into the surrounding plain run).
        assert!(
            out[0]
                .iter()
                .any(|(r, t)| *r == Role::Plain && t.contains("x1"))
        );
    }

    #[test]
    fn comment_styles_per_language() {
        assert!(roles("a.py", "# note").contains(&Role::Comment));
        assert!(!roles("a.rs", "# note").contains(&Role::Comment));
        assert!(roles("a.sql", "-- note").contains(&Role::Comment));
        assert!(roles("a.lua", "-- note").contains(&Role::Comment));
        assert!(!roles("a.rs", "-- note").contains(&Role::Comment));
        assert!(roles("a.html", "<!-- note -->").contains(&Role::Comment));
        assert!(roles("a.rs", "// note").contains(&Role::Comment));
    }

    #[test]
    fn dockerfile_and_makefile_lex_as_shell() {
        assert!(roles("Dockerfile", "# note").contains(&Role::Comment));
        assert!(roles("Makefile", "if [ -x bin ]; then echo ok; fi").contains(&Role::Keyword));
    }
}
