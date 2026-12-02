//! Pure unified-diff parsing. The git adapter returns raw diff text; the core
//! parses it here so git2 stays out of the core.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub text: String,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Hunk {
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, Default)]
pub struct DiffFile {
    pub path: String,
    pub hunks: Vec<Hunk>,
}

impl DiffFile {
    pub fn lines(&self) -> impl Iterator<Item = &DiffLine> {
        self.hunks.iter().flat_map(|h| h.lines.iter())
    }

    /// Rebuild the new-side content (context + added) in order.
    pub fn new_content(&self) -> Vec<String> {
        self.lines()
            .filter(|l| l.kind != LineKind::Removed)
            .map(|l| l.text.clone())
            .collect()
    }

    /// Rebuild the old-side content (context + removed) in order.
    pub fn old_content(&self) -> Vec<String> {
        self.lines()
            .filter(|l| l.kind != LineKind::Added)
            .map(|l| l.text.clone())
            .collect()
    }

    /// The hunk range containing `line` on the side named by `removed`,
    /// as (first, last) 1-based line numbers on that side. Used by the "hunk"
    /// annotation expansion.
    pub fn hunk_range(&self, line: usize, removed: bool) -> Option<(usize, usize)> {
        for hunk in &self.hunks {
            let nums: Vec<usize> = hunk
                .lines
                .iter()
                .filter_map(|l| if removed { l.old_line } else { l.new_line })
                .collect();
            if let (Some(&first), Some(&last)) = (nums.first(), nums.last())
                && line >= first
                && line <= last
            {
                return Some((first, last));
            }
        }
        None
    }
}

/// Parse a full-context unified diff into files.
pub fn parse_diff(text: &str) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut current: Option<DiffFile> = None;
    let mut hunk: Option<Hunk> = None;
    let mut old_no = 0usize;
    let mut new_no = 0usize;
    let mut path_from_minus: Option<String> = None;
    let mut path_from_plus: Option<String> = None;

    let flush_hunk = |current: &mut Option<DiffFile>, hunk: &mut Option<Hunk>| {
        if let (Some(f), Some(h)) = (current.as_mut(), hunk.take())
            && !h.lines.is_empty()
        {
            f.hunks.push(h);
        }
    };
    let flush_file = |files: &mut Vec<DiffFile>,
                      current: &mut Option<DiffFile>,
                      hunk: &mut Option<Hunk>,
                      minus: &mut Option<String>,
                      plus: &mut Option<String>| {
        flush_hunk(current, hunk);
        if let Some(mut f) = current.take() {
            if let Some(p) = plus.take().or_else(|| minus.take()) {
                f.path = p;
            }
            if !f.path.is_empty() {
                files.push(f);
            }
        }
    };

    for raw in text.lines() {
        if let Some(rest) = raw.strip_prefix("diff --git ") {
            flush_file(
                &mut files,
                &mut current,
                &mut hunk,
                &mut path_from_minus,
                &mut path_from_plus,
            );
            current = Some(DiffFile {
                path: header_path(rest),
                ..Default::default()
            });
            continue;
        }
        if current.is_none() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("--- ") {
            path_from_minus = side_path(rest);
            continue;
        }
        if let Some(rest) = raw.strip_prefix("+++ ") {
            path_from_plus = side_path(rest);
            continue;
        }
        if let Some(rest) = raw.strip_prefix("@@ ") {
            flush_hunk(&mut current, &mut hunk);
            let (o, n) = parse_hunk_header(rest);
            old_no = o;
            new_no = n;
            hunk = Some(Hunk::default());
            continue;
        }
        if hunk.is_none() {
            continue;
        }
        let (kind, body) = match raw.chars().next() {
            Some('+') => (LineKind::Added, &raw[1..]),
            Some('-') => (LineKind::Removed, &raw[1..]),
            Some(' ') => (LineKind::Context, &raw[1..]),
            _ => continue,
        };
        let line = match kind {
            LineKind::Added => {
                let l = DiffLine {
                    kind,
                    text: body.to_string(),
                    old_line: None,
                    new_line: Some(new_no),
                };
                new_no += 1;
                l
            }
            LineKind::Removed => {
                let l = DiffLine {
                    kind,
                    text: body.to_string(),
                    old_line: Some(old_no),
                    new_line: None,
                };
                old_no += 1;
                l
            }
            LineKind::Context => {
                let l = DiffLine {
                    kind,
                    text: body.to_string(),
                    old_line: Some(old_no),
                    new_line: Some(new_no),
                };
                old_no += 1;
                new_no += 1;
                l
            }
        };
        if let Some(h) = hunk.as_mut() {
            h.lines.push(line);
        }
    }
    flush_file(
        &mut files,
        &mut current,
        &mut hunk,
        &mut path_from_minus,
        &mut path_from_plus,
    );
    files
}

/// An untracked file rendered as one all-added hunk (status `?`).
pub fn file_as_added(path: &str, content: &str) -> DiffFile {
    let lines: Vec<DiffLine> = content
        .lines()
        .enumerate()
        .map(|(i, text)| DiffLine {
            kind: LineKind::Added,
            text: text.to_string(),
            old_line: None,
            new_line: Some(i + 1),
        })
        .collect();
    DiffFile {
        path: path.into(),
        hunks: vec![Hunk { lines }],
    }
}

/// A tracked file rendered as full context (the `all` mode), loaded lazily.
pub fn file_as_context(path: &str, content: &str) -> DiffFile {
    let lines: Vec<DiffLine> = content
        .lines()
        .enumerate()
        .map(|(i, text)| DiffLine {
            kind: LineKind::Context,
            text: text.to_string(),
            old_line: Some(i + 1),
            new_line: Some(i + 1),
        })
        .collect();
    DiffFile {
        path: path.into(),
        hunks: vec![Hunk { lines }],
    }
}

/// Path from the `diff --git a/X b/X` header (the b/ side).
fn header_path(rest: &str) -> String {
    if let Some(idx) = rest.find(" b/") {
        return unquote(&rest[idx + 3..]);
    }
    String::new()
}

/// Path from a `--- a/X` or `+++ b/X` line; `/dev/null` -> None.
fn side_path(rest: &str) -> Option<String> {
    let rest = rest.trim();
    if rest == "/dev/null" {
        return None;
    }
    let stripped = rest
        .strip_prefix("a/")
        .or_else(|| rest.strip_prefix("b/"))
        .unwrap_or(rest);
    Some(unquote(stripped))
}

/// Unquote a git octal-quoted path ("..." with \NNN escapes); else return as-is.
/// Escaped bytes are collected and decoded as UTF-8 (git quotes raw bytes), so
/// multi-byte paths round-trip.
fn unquote(s: &str) -> String {
    let s = s.trim();
    if !s.starts_with('"') || !s.ends_with('"') || s.len() < 2 {
        return s.to_string();
    }
    let inner = &s[1..s.len() - 1];
    let mut out: Vec<u8> = Vec::with_capacity(inner.len());
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        match chars.next() {
            Some('n') => out.push(b'\n'),
            Some('t') => out.push(b'\t'),
            Some('"') => out.push(b'"'),
            Some('\\') => out.push(b'\\'),
            Some(d) if d.is_ascii_digit() => {
                let mut oct = String::new();
                oct.push(d);
                for _ in 0..2 {
                    if let Some(&n) = chars.peek()
                        && n.is_ascii_digit()
                    {
                        oct.push(n);
                        chars.next();
                    }
                }
                if let Ok(byte) = u8::from_str_radix(&oct, 8) {
                    out.push(byte);
                }
            }
            Some(other) => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(other.encode_utf8(&mut buf).as_bytes());
            }
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse `@@ -o[,oc] +n[,nc] @@ ...` into (old_start, new_start).
fn parse_hunk_header(rest: &str) -> (usize, usize) {
    let mut old = 1;
    let mut new = 1;
    for tok in rest.split_whitespace() {
        if let Some(t) = tok.strip_prefix('-') {
            old = t
                .split(',')
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
        } else if let Some(t) = tok.strip_prefix('+') {
            new = t
                .split(',')
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
        }
    }
    (old, new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use proptest::prelude::*;

    const SAMPLE: &str = "diff --git a/a.rs b/a.rs\nindex 111..222 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,4 @@\n fn main() {\n-    old();\n+    new();\n+    extra();\n }\n";

    #[test]
    fn parses_path_and_line_numbers() {
        let files = parse_diff(SAMPLE);
        assert_eq!(files.len(), 1);
        let f = &files[0];
        assert_eq!(f.path, "a.rs");
        let lines: Vec<&DiffLine> = f.lines().collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].kind, LineKind::Context);
        assert_eq!(lines[0].old_line, Some(1));
        assert_eq!(lines[1].kind, LineKind::Removed);
        assert_eq!(lines[1].old_line, Some(2));
        assert_eq!(lines[1].new_line, None);
        assert_eq!(lines[2].kind, LineKind::Added);
        assert_eq!(lines[2].new_line, Some(2));
        assert_eq!(lines[3].new_line, Some(3));
        assert_eq!(lines[4].old_line, Some(3));
        assert_eq!(lines[4].new_line, Some(4));
    }

    #[test]
    fn rebuilds_both_contents() {
        let f = &parse_diff(SAMPLE)[0];
        assert_eq!(
            f.new_content(),
            vec!["fn main() {", "    new();", "    extra();", "}"]
        );
        assert_eq!(f.old_content(), vec!["fn main() {", "    old();", "}"]);
    }

    #[test]
    fn hunk_range_covers_the_side() {
        let f = &parse_diff(SAMPLE)[0];
        assert_eq!(f.hunk_range(2, false), Some((1, 4)));
        assert_eq!(f.hunk_range(2, true), Some((1, 3)));
        assert_eq!(f.hunk_range(99, false), None);
    }

    #[test]
    fn new_file_from_dev_null() {
        let text = "diff --git a/n.rs b/n.rs\nnew file mode 100644\n--- /dev/null\n+++ b/n.rs\n@@ -0,0 +1,2 @@\n+one\n+two\n";
        let f = &parse_diff(text)[0];
        assert_eq!(f.path, "n.rs");
        assert_eq!(f.new_content(), vec!["one", "two"]);
        assert!(f.old_content().is_empty());
    }

    #[test]
    fn multiple_files() {
        let text = format!(
            "{}diff --git a/b.rs b/b.rs\n--- a/b.rs\n+++ b/b.rs\n@@ -1 +1 @@\n-x\n+y\n",
            SAMPLE
        );
        let files = parse_diff(&text);
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].path, "b.rs");
    }

    #[test]
    fn multiple_hunks_within_one_file() {
        let text = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n-a\n+b\n@@ -5,2 +5,2 @@\n-c\n+d\n";
        let files = parse_diff(text);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].hunks.len(), 2);
        let lines: Vec<&DiffLine> = files[0].lines().collect();
        // The second hunk's counters restart from its header.
        assert_eq!(lines[0].old_line, Some(1));
        assert_eq!(lines[0].new_line, None);
        assert_eq!(lines[1].new_line, Some(1));
        assert_eq!(lines[2].old_line, Some(5));
        assert_eq!(lines[3].new_line, Some(5));
        assert_eq!(lines[3].old_line, None);
    }

    #[test]
    fn no_newline_marker_is_ignored() {
        let text = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n";
        let f = &parse_diff(text)[0];
        let lines: Vec<&DiffLine> = f.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "old");
        assert_eq!(lines[1].text, "new");
    }

    #[test]
    fn zero_count_hunk_header_starts_at_zero() {
        let text =
            "diff --git a/n.rs b/n.rs\n--- /dev/null\n+++ b/n.rs\n@@ -0,0 +1,2 @@\n+one\n+two\n";
        let f = &parse_diff(text)[0];
        let lines: Vec<&DiffLine> = f.lines().collect();
        assert_eq!(lines[0].old_line, None);
        assert_eq!(lines[0].new_line, Some(1));
        assert_eq!(lines[1].new_line, Some(2));
    }

    #[test]
    fn quoted_paths_unquote() {
        // A path with a space, quoted by git.
        let text = "diff --git a/a\\ b.rs b/a\\ b.rs\n--- \"a/b\\ c.rs\"\n+++ \"a/b\\ c.rs\"\n@@ -1 +1 @@\n-x\n+y\n";
        let f = &parse_diff(text)[0];
        assert_eq!(f.path, "a/b c.rs");
    }

    #[test]
    fn octal_quoted_utf8_path_round_trips() {
        // "数.md" as UTF-8 bytes octal-quoted by git.
        assert_eq!(unquote("\"\\346\\225\\260.md\""), "数.md");
    }

    #[test]
    fn unquote_escapes() {
        assert_eq!(unquote("\"a\\nb\\tc\\\\d\\\"e\""), "a\nb\tc\\d\"e");
        assert_eq!(unquote("plain.rs"), "plain.rs");
        assert_eq!(unquote("\"unterminated"), "\"unterminated");
    }

    proptest! {
        /// 0 = added, 1 = removed, 2 = context.
        #[test]
        fn parsed_counters_increment_by_line_kind(
            old_start in 1usize..50usize,
            new_start in 1usize..50usize,
            ops in proptest::collection::vec(
                prop_oneof![Just(0u8), Just(1u8), Just(2u8)],
                1..24
            ),
        ) {
            let mut text = String::from("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n");
            text.push_str(&format!("@@ -{old_start} +{new_start} @@\n"));
            for op in &ops {
                text.push_str(match op {
                    1 => "-",
                    0 => "+",
                    _ => " ",
                });
                text.push_str("x\n");
            }
            let files = parse_diff(&text);
            prop_assert_eq!(files.len(), 1);
            let lines: Vec<&DiffLine> = files[0].lines().collect();
            prop_assert_eq!(lines.len(), ops.len());
            let (mut old, mut new) = (old_start, new_start);
            for (l, op) in lines.iter().zip(&ops) {
                match op {
                    1 => {
                        prop_assert_eq!(l.old_line, Some(old));
                        prop_assert_eq!(l.new_line, None);
                        old += 1;
                    }
                    0 => {
                        prop_assert_eq!(l.new_line, Some(new));
                        prop_assert_eq!(l.old_line, None);
                        new += 1;
                    }
                    _ => {
                        prop_assert_eq!(l.old_line, Some(old));
                        prop_assert_eq!(l.new_line, Some(new));
                        old += 1;
                        new += 1;
                    }
                }
            }
            // The rebuilt contents partition the lines by side.
            let removed: usize = ops.iter().filter(|&&o| o == 1).count();
            let added: usize = ops.iter().filter(|&&o| o == 0).count();
            prop_assert_eq!(files[0].old_content().len(), ops.len() - added);
            prop_assert_eq!(files[0].new_content().len(), ops.len() - removed);
        }
    }
}
