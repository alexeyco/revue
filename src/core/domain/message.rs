//! The exact delivery message format. Pure: given annotations and snapshot
//! contents, produce the message text.

use std::collections::BTreeMap;

use super::annotation::{Annotation, AnnotationStore, Kind};

/// Snapshot contents of one file, split into lines (no trailing newline).
#[derive(Clone, Debug, Default)]
pub struct FileContent {
    pub old: Vec<String>,
    pub new: Vec<String>,
}

pub type Contents = BTreeMap<String, FileContent>;

/// Format all annotations into the single delivery message. Files ordered by
/// code point, lines ascending, file-level first; entries joined by a blank
/// line. No preamble or postamble.
pub fn format_annotations(store: &AnnotationStore, contents: &Contents) -> String {
    store
        .ordered()
        .map(|ann| format_entry(ann, contents.get(&ann.file)))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn format_entry(ann: &Annotation, content: Option<&FileContent>) -> String {
    let mut parts: Vec<String> = vec![header(ann)];

    if !ann.is_file_level()
        && let Some(block) = code_block(ann, content)
    {
        parts.push(block);
    }

    parts.push(protect_text(&ann.text));
    parts.join("\n")
}

fn header(ann: &Annotation) -> String {
    if ann.is_file_level() {
        return format!("## {} (file-level)", ann.file);
    }
    let mut h = format!("## {}:{}", ann.file, ann.line);
    if let Some(end) = ann.end_line {
        h.push_str(&format!("-{}", end));
    }
    if let Some(marker) = ann.kind.marker() {
        h.push_str(&format!(" ({})", marker));
    }
    h
}

fn code_block(ann: &Annotation, content: Option<&FileContent>) -> Option<String> {
    let content = content?;
    let lines = match ann.kind {
        Kind::Removed => &content.old,
        _ => &content.new,
    };
    let start = ann.line.checked_sub(1)?;
    let end = ann.end_line.unwrap_or(ann.line);
    let slice = lines.get(start..end)?;
    if slice.is_empty() {
        return None;
    }

    let fence = "`".repeat(fence_len(slice));
    let lang = language_for(&ann.file);
    Some(format!(
        "{}{}\n{}\n{}",
        fence,
        lang,
        slice.join("\n"),
        fence
    ))
}

/// The context fence must be longer than any backtick run that starts a quoted
/// line (up to 3 leading spaces): max(3, longest run + 1).
fn fence_len(lines: &[String]) -> usize {
    let mut longest = 0;
    for line in lines {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if indent > 3 {
            continue;
        }
        let run = trimmed.chars().take_while(|&c| c == '`').count();
        longest = longest.max(run);
    }
    longest.max(2) + 1
}

/// Body lines that look like headers or fences (up to 3 leading spaces) carry
/// one leading space so they do not break the message structure.
fn protect_text(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let trimmed = line.trim_start_matches(' ');
            let indent = line.len() - trimmed.len();
            if indent <= 3 && (trimmed.starts_with("## ") || trimmed.starts_with("```")) {
                format!(" {}", line)
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Fence language from the file's extension; unknown -> plain block.
pub fn language_for(path: &str) -> &'static str {
    let base = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if base == "dockerfile" {
        return "dockerfile";
    }
    if base == "makefile" || base == "gnumakefile" {
        return "makefile";
    }
    match base.rsplit('.').next().unwrap_or("") {
        "js" => "js",
        "jsx" => "jsx",
        "ts" => "ts",
        "tsx" => "tsx",
        "mjs" => "mjs",
        "cjs" => "cjs",
        "json" => "json",
        "md" => "md",
        "markdown" => "markdown",
        "css" => "css",
        "scss" => "scss",
        "html" => "html",
        "xml" => "xml",
        "py" => "py",
        "go" => "go",
        "rs" => "rs",
        "rb" => "rb",
        "php" => "php",
        "java" => "java",
        "kt" => "kt",
        "swift" => "swift",
        "c" => "c",
        "h" => "h",
        "cpp" => "cpp",
        "hpp" => "hpp",
        "cs" => "cs",
        "sh" => "sh",
        "bash" => "bash",
        "zsh" => "zsh",
        "fish" => "fish",
        "ps1" => "ps1",
        "sql" => "sql",
        "yaml" => "yaml",
        "yml" => "yml",
        "toml" => "toml",
        "ini" => "ini",
        "lua" => "lua",
        "vim" => "vim",
        "el" => "el",
        "clj" => "clj",
        "ex" => "ex",
        "exs" => "exs",
        "erl" => "erl",
        "hs" => "hs",
        "ml" => "ml",
        "dart" => "dart",
        "r" => "r",
        "jl" => "jl",
        "scala" => "scala",
        "groovy" => "groovy",
        "tf" => "tf",
        "hcl" => "hcl",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn contents(file: &str, new: &[&str], old: &[&str]) -> Contents {
        let mut c = Contents::new();
        c.insert(
            file.into(),
            FileContent {
                old: old.iter().map(|s| s.to_string()).collect(),
                new: new.iter().map(|s| s.to_string()).collect(),
            },
        );
        c
    }

    fn ann(file: &str, line: usize, kind: Kind, text: &str) -> Annotation {
        Annotation {
            file: file.into(),
            line,
            end_line: None,
            kind,
            text: text.into(),
        }
    }

    #[test]
    fn canonical_line_entry() {
        let mut s = AnnotationStore::new();
        s.put(ann("src/app.js", 2, Kind::Added, "Rename this"));
        let c = contents("src/app.js", &["const a = 1;", "const b = 3;"], &[]);
        assert_eq!(
            format_annotations(&s, &c),
            "## src/app.js:2 (+)\n```js\nconst b = 3;\n```\nRename this"
        );
    }

    #[test]
    fn file_level_has_no_block() {
        let mut s = AnnotationStore::new();
        s.put(ann("README.md", 0, Kind::File, "file note"));
        assert_eq!(
            format_annotations(&s, &Contents::new()),
            "## README.md (file-level)\nfile note"
        );
    }

    #[test]
    fn context_omits_parentheses() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 1, Kind::Context, "note"));
        let c = contents("a.rs", &["line one"], &[]);
        assert!(format_annotations(&s, &c).starts_with("## a.rs:1\n"));
    }

    #[test]
    fn range_header() {
        let mut a = ann("a.js", 3, Kind::Added, "x");
        a.end_line = Some(8);
        let mut s = AnnotationStore::new();
        s.put(a);
        let c = contents("a.js", &["1", "2", "3", "4", "5", "6", "7", "8"], &[]);
        let msg = format_annotations(&s, &c);
        assert!(msg.starts_with("## a.js:3-8 (+)\n"));
        assert!(msg.contains("3\n4\n5\n6\n7\n8\n"));
    }

    #[test]
    fn removed_quotes_old_side() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 1, Kind::Removed, "gone"));
        let c = contents("a.rs", &["new line"], &["old line"]);
        assert!(format_annotations(&s, &c).contains("```rs\nold line\n```"));
    }

    #[test]
    fn empty_slice_emits_header_and_text_only() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 99, Kind::Added, "lost"));
        let c = contents("a.rs", &["only line"], &[]);
        assert_eq!(format_annotations(&s, &c), "## a.rs:99 (+)\nlost");
    }

    #[test]
    fn fence_longer_than_quoted_backticks() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.md", 1, Kind::Added, "note"));
        let c = contents("a.md", &["```"], &[]);
        let msg = format_annotations(&s, &c);
        assert!(msg.contains("````md\n```\n````"));
    }

    #[test]
    fn deeply_indented_backticks_do_not_extend_the_fence() {
        // Four leading spaces: not an indented-code threat, fence stays 3.
        let mut s = AnnotationStore::new();
        s.put(ann("a.md", 1, Kind::Added, "note"));
        let c = contents("a.md", &["    ```"], &[]);
        let msg = format_annotations(&s, &c);
        assert!(msg.contains("```md\n    ```\n```"));
    }

    #[test]
    fn deeply_indented_body_lines_are_not_protected() {
        // Four leading spaces: not a header/fence lookalike, no extra space.
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 0, Kind::File, "    ## looks like a header"));
        let msg = format_annotations(&s, &Contents::new());
        assert!(msg.contains("    ## looks like a header"));
        assert!(!msg.contains("     ## looks like a header"));
    }

    #[test]
    fn text_header_lines_get_leading_space() {
        let mut s = AnnotationStore::new();
        s.put(ann(
            "a.rs",
            0,
            Kind::File,
            "## looks like a header\n``` and a fence",
        ));
        let msg = format_annotations(&s, &Contents::new());
        assert!(msg.contains(" ## looks like a header"));
        assert!(msg.contains(" ``` and a fence"));
    }

    #[test]
    fn entries_joined_by_blank_line_in_order() {
        let mut s = AnnotationStore::new();
        s.put(ann("b.rs", 1, Kind::Added, "b"));
        s.put(ann("a.rs", 1, Kind::Added, "a"));
        let mut c = contents("a.rs", &["x"], &[]);
        c.insert(
            "b.rs".into(),
            FileContent {
                old: vec![],
                new: vec!["y".into()],
            },
        );
        let msg = format_annotations(&s, &c);
        assert!(msg.starts_with("## a.rs:1 (+)"));
        assert!(msg.contains("\n\n## b.rs:1 (+)"));
    }

    #[test]
    fn language_special_cases() {
        assert_eq!(language_for("Dockerfile"), "dockerfile");
        assert_eq!(language_for("GNUmakefile"), "makefile");
        assert_eq!(language_for("src/main.rs"), "rs");
        assert_eq!(language_for("weird.unknown"), "");
    }
}
