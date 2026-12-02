//! Fast line lexer ported from the Herdr revue `core/syntax.js`: a character
//! scanner (keywords per language family, strings, comments, numbers, markdown
//! headings/inline code) with block-comment / template-string state carried
//! across lines. Much faster than a full regex parser; unknown extensions fall
//! back to a generic lexer. Implements SyntaxPort.

use crate::core::application::ports::SyntaxPort;
use crate::core::domain::syntax::Role;

/// Files larger than this are not highlighted (Herdr parity).
const MAX_LINES: usize = 5000;

#[derive(Clone, Copy, Default)]
struct State {
    block: bool,
    tpl: bool,
}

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
    fn highlight(&self, path: &str, lines: &[String]) -> Vec<Vec<(Role, String)>> {
        if lines.len() > MAX_LINES {
            return lines
                .iter()
                .map(|l| vec![(Role::Plain, l.clone())])
                .collect();
        }
        let lang = language_of(path);
        let mut state = State::default();
        lines
            .iter()
            .map(|line| {
                let (runs, next) = tokenize_line(line, lang, state);
                state = next;
                runs
            })
            .collect()
    }
}

fn language_of(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if name == "dockerfile" || name == "makefile" || name == "gnumakefile" {
        return "sh";
    }
    let ext = name.rsplit('.').next().unwrap_or("");
    match ext {
        "js" | "jsx" | "mjs" | "cjs" => "js",
        "ts" | "tsx" => "ts",
        "go" => "go",
        "rs" => "rs",
        "py" => "py",
        "rb" => "rb",
        "sh" | "bash" | "zsh" | "fish" | "ps1" => "sh",
        "md" | "markdown" => "md",
        "yaml" | "yml" | "tf" | "hcl" => "yaml",
        "json" => "json",
        "toml" => "toml",
        "ini" | "cfg" | "conf" => "ini",
        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "cs" | "java" | "kt" | "kts" | "swift"
        | "php" | "scala" | "groovy" | "dart" | "css" | "scss" | "less" => "c",
        "sql" => "sql",
        "lua" => "lua",
        "html" | "htm" | "xml" | "svg" => "markup",
        _ => "generic",
    }
}

fn keywords(lang: &str) -> &'static [&'static str] {
    const JS: &[&str] = &[
        "as",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "export",
        "extends",
        "finally",
        "for",
        "from",
        "function",
        "get",
        "if",
        "import",
        "in",
        "instanceof",
        "let",
        "new",
        "of",
        "return",
        "set",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "try",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ];
    const TS: &[&str] = &[
        "as",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "declare",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "finally",
        "for",
        "from",
        "function",
        "get",
        "if",
        "implements",
        "import",
        "in",
        "infer",
        "instanceof",
        "interface",
        "is",
        "keyof",
        "let",
        "namespace",
        "new",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "return",
        "satisfies",
        "set",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "try",
        "type",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ];
    const GO: &[&str] = &[
        "break",
        "case",
        "chan",
        "const",
        "continue",
        "default",
        "defer",
        "else",
        "fallthrough",
        "for",
        "func",
        "go",
        "goto",
        "if",
        "import",
        "interface",
        "map",
        "package",
        "range",
        "return",
        "select",
        "struct",
        "switch",
        "type",
        "var",
    ];
    const RS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
        "pub", "ref", "return", "self", "static", "struct", "super", "trait", "type", "unsafe",
        "use", "where", "while",
    ];
    const PY: &[&str] = &[
        "and", "as", "assert", "async", "await", "break", "case", "class", "continue", "def",
        "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in",
        "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "self", "try",
        "while", "with", "yield",
    ];
    const RB: &[&str] = &[
        "alias", "and", "begin", "break", "case", "class", "def", "do", "else", "elsif", "end",
        "ensure", "for", "if", "in", "module", "next", "not", "or", "redo", "require", "rescue",
        "retry", "return", "self", "super", "then", "undef", "unless", "until", "when", "while",
        "yield",
    ];
    const SH: &[&str] = &[
        "if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac",
        "function", "in", "select", "until", "time", "coproc", "local", "export", "readonly",
        "shift", "source", "alias", "unset",
    ];
    const C: &[&str] = &[
        "abstract",
        "alignas",
        "alignof",
        "and",
        "asm",
        "auto",
        "bitand",
        "bitor",
        "bool",
        "break",
        "case",
        "catch",
        "char",
        "class",
        "compl",
        "concept",
        "const",
        "constexpr",
        "const_cast",
        "continue",
        "co_await",
        "co_return",
        "co_yield",
        "decltype",
        "default",
        "delete",
        "do",
        "double",
        "dynamic_cast",
        "else",
        "enum",
        "explicit",
        "export",
        "extern",
        "false",
        "final",
        "float",
        "for",
        "friend",
        "goto",
        "if",
        "inline",
        "int",
        "interface",
        "long",
        "mutable",
        "namespace",
        "new",
        "noexcept",
        "not",
        "nullptr",
        "operator",
        "or",
        "override",
        "private",
        "protected",
        "public",
        "register",
        "reinterpret_cast",
        "requires",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "static_assert",
        "static_cast",
        "struct",
        "switch",
        "template",
        "this",
        "thread_local",
        "throw",
        "true",
        "try",
        "typedef",
        "typeid",
        "typename",
        "union",
        "unsigned",
        "using",
        "virtual",
        "void",
        "volatile",
        "wchar_t",
        "while",
        "xor",
    ];
    const SQL: &[&str] = &[
        "select",
        "from",
        "where",
        "insert",
        "update",
        "delete",
        "create",
        "table",
        "drop",
        "alter",
        "join",
        "left",
        "right",
        "inner",
        "outer",
        "full",
        "cross",
        "on",
        "group",
        "by",
        "order",
        "having",
        "limit",
        "offset",
        "values",
        "set",
        "into",
        "as",
        "and",
        "or",
        "not",
        "null",
        "primary",
        "key",
        "foreign",
        "references",
        "index",
        "unique",
        "default",
        "constraint",
        "begin",
        "commit",
        "rollback",
        "transaction",
        "grant",
        "revoke",
        "union",
        "all",
        "distinct",
        "case",
        "when",
        "then",
        "else",
        "end",
        "exists",
        "between",
        "like",
        "in",
        "is",
        "asc",
        "desc",
    ];
    const YAML: &[&str] = &["true", "false", "yes", "no", "on", "off", "null"];
    const JSON: &[&str] = &["true", "false", "null"];
    const TOML: &[&str] = &["true", "false"];
    const INI: &[&str] = &["true", "false", "yes", "no", "on", "off"];
    const LUA: &[&str] = &[
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
        "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ];
    const MARKUP: &[&str] = &[
        "html", "head", "body", "div", "span", "script", "style", "link", "meta", "title", "table",
        "tr", "td", "th", "ul", "ol", "li", "p", "a", "img", "form", "input", "button", "section",
        "article", "header", "footer", "nav", "main",
    ];
    const GENERIC: &[&str] = &[
        "true", "false", "null", "nil", "none", "yes", "no", "on", "off",
    ];
    match lang {
        "js" => JS,
        "ts" => TS,
        "go" => GO,
        "rs" => RS,
        "py" => PY,
        "rb" => RB,
        "sh" => SH,
        "c" => C,
        "sql" => SQL,
        "yaml" => YAML,
        "json" => JSON,
        "toml" => TOML,
        "ini" => INI,
        "lua" => LUA,
        "markup" => MARKUP,
        _ => GENERIC,
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}
fn is_num_char(c: char) -> bool {
    c.is_ascii_hexdigit() || matches!(c, 'x' | 'X' | '.' | '_')
}
fn has(set: &[&str], lang: &str) -> bool {
    set.contains(&lang)
}

const HASH: &[&str] = &["py", "rb", "sh", "yaml", "toml", "ini", "generic"];
const SLASH: &[&str] = &["js", "ts", "go", "rs", "c", "sql", "lua", "generic"];
const BLOCK: &[&str] = &["js", "ts", "go", "rs", "c", "css", "markup", "generic"];
const DASH: &[&str] = &["sql", "lua"];
const ANGLE: &[&str] = &["markup"];
const KEY_LANGS: &[&str] = &["yaml", "json", "toml", "ini"];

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

fn tokenize_line(line: &str, lang: &str, state: State) -> (Vec<(Role, String)>, State) {
    let mut open = state;
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();

    if lang == "md" {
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
        if has(BLOCK, lang) && i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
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
        if has(ANGLE, lang) && chars[i..].starts_with(&['<', '!', '-', '-']) {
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
        if (has(SLASH, lang) && two_slash)
            || (has(HASH, lang) && c == '#')
            || (has(DASH, lang) && two_dash)
        {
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
            if has(KEY_LANGS, lang)
                && at_line_start
                && (rest_trim.starts_with(':') || rest_trim.starts_with('='))
            {
                flush!();
                push(&mut runs, word, Role::Key);
            } else {
                let kws = keywords(lang);
                let lower = word.to_lowercase();
                if kws.contains(&word.as_str()) || kws.contains(&lower.as_str()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rust_keyword_and_string_roles() {
        let s = SyntaxAdapter::new();
        let out = s.highlight("a.rs", &lines(&["fn main() { let x = \"hi\"; }"]));
        let roles: Vec<Role> = out[0].iter().map(|(r, _)| *r).collect();
        assert!(roles.contains(&Role::Keyword));
        assert!(roles.contains(&Role::Str));
    }

    #[test]
    fn unknown_extension_uses_generic_lexer() {
        let s = SyntaxAdapter::new();
        let out = s.highlight("a.unknownext", &lines(&["x = \"hi\" # note"]));
        let roles: Vec<Role> = out[0].iter().map(|(r, _)| *r).collect();
        assert!(roles.contains(&Role::Str));
        assert!(roles.contains(&Role::Comment));
    }

    #[test]
    fn block_comment_state_carries_across_lines() {
        let s = SyntaxAdapter::new();
        let out = s.highlight(
            "a.rs",
            &lines(&["/* start", "still comment", "end */ let x = 1;"]),
        );
        assert_eq!(out[0][0].0, Role::Comment);
        assert_eq!(out[1][0].0, Role::Comment);
        assert!(out[2].iter().any(|(r, _)| *r == Role::Keyword));
    }

    #[test]
    fn markdown_heading_and_inline_code() {
        let s = SyntaxAdapter::new();
        let out = s.highlight("a.md", &lines(&["# Title", "use `code` here"]));
        assert_eq!(out[0][0].0, Role::Keyword);
        assert!(out[1].iter().any(|(r, t)| *r == Role::Str && t == "`code`"));
    }

    #[test]
    fn oversized_file_is_plain() {
        let s = SyntaxAdapter::new();
        let big: Vec<String> = (0..MAX_LINES + 1).map(|_| "let x = 1;".into()).collect();
        let out = s.highlight("a.rs", &big);
        assert_eq!(out[0], vec![(Role::Plain, "let x = 1;".to_string())]);
    }

    #[test]
    #[ignore]
    fn markdown_perf() {
        let s = SyntaxAdapter::new();
        let block = "# Title\n\nSome **bold** and `code` and [link](http://x).\n\n- item one\n- item two\n\n```rust\nfn main() { let x = 1; }\n```\n\n> quote\n\n";
        let md: Vec<String> = block.repeat(60).lines().map(|l| l.to_string()).collect();
        let rs: Vec<String> = "fn main() { let x = \"hi\"; println!(\"{}\", x); }\n"
            .repeat(md.len())
            .lines()
            .map(|l| l.to_string())
            .collect();
        let t = std::time::Instant::now();
        s.highlight("a.md", &md);
        println!("markdown {} lines: {:?}", md.len(), t.elapsed());
        let t = std::time::Instant::now();
        s.highlight("a.rs", &rs);
        println!("rust {} lines: {:?}", rs.len(), t.elapsed());
    }
}
