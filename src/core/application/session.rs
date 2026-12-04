//! The review session: application use cases over the domain via ports.
//! Holds snapshot + annotations + reviewed marks; no terminal or git imports.

use std::collections::HashSet;

use crate::core::domain::annotation::{Annotation, AnnotationStore, Kind};
use crate::core::domain::diff::{self, DiffFile};
use crate::core::domain::filter::FilterMode;
use crate::core::domain::message::{self, Contents};
use crate::core::error::Error;

use super::ports::GitPort;

pub struct Session {
    git: Box<dyn GitPort>,
    files: Vec<DiffFile>,
    annotations: AnnotationStore,
    reviewed: HashSet<String>,
    mode: FilterMode,
    show_untracked: bool,
    annotated_only: bool,
    hide_reviewed: bool,
    error: Option<Error>,
    /// Bumped on every snapshot reload; lets the TUI cache highlighting.
    version: u64,
}

impl Session {
    /// Open the review: take the initial snapshot (working tree vs HEAD,
    /// staged and unstaged together, plus untracked).
    pub fn open(git: Box<dyn GitPort>) -> Result<Session, Error> {
        git.root()?; // validate a workdir exists (bare repos unsupported)
        let mut s = Session {
            git,
            files: Vec::new(),
            annotations: AnnotationStore::new(),
            reviewed: HashSet::new(),
            mode: FilterMode::Changed,
            show_untracked: true,
            annotated_only: false,
            hide_reviewed: false,
            error: None,
            version: 0,
        };
        s.load_snapshot();
        match s.error {
            Some(e) => Err(e),
            None => Ok(s),
        }
    }

    /// Re-read the snapshot for the current mode; on failure keep the previous
    /// files and record the error (shown in the statusline, retry with `R`).
    fn load_snapshot(&mut self) {
        self.error = None;
        self.version += 1;
        match self.read_snapshot() {
            Ok(files) => self.files = files,
            Err(e) => self.error = Some(e),
        }
    }

    fn read_snapshot(&self) -> Result<Vec<DiffFile>, Error> {
        let mut files = match self.mode {
            FilterMode::Changed => {
                let mut f = diff::parse_diff(&self.git.changed_diff()?);
                if self.show_untracked {
                    for path in self.git.untracked()? {
                        match self.git.read_file(&path)? {
                            Some(text) => f.push(diff::file_as_added(&path, &text)),
                            None => f.push(DiffFile {
                                path,
                                ..Default::default()
                            }),
                        }
                    }
                }
                f
            }
            FilterMode::All => self
                .git
                .tracked_files()?
                .into_iter()
                .map(|path| DiffFile {
                    path,
                    ..Default::default()
                })
                .collect(),
        };
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    /// Switch the file mode (`1`/`2`), re-reading the snapshot.
    pub fn set_mode(&mut self, mode: FilterMode) {
        if self.mode != mode {
            self.mode = mode;
            self.load_snapshot();
        }
    }

    /// Toggle untracked files (`u`), changed mode only.
    pub fn toggle_untracked(&mut self) {
        if self.mode == FilterMode::Changed {
            self.show_untracked = !self.show_untracked;
            self.load_snapshot();
        }
    }

    /// Refresh the snapshot (`R`), keeping annotations and reviewed marks.
    pub fn refresh(&mut self) {
        self.load_snapshot();
    }

    /// Tree filter: only files with annotations (`f`).
    pub fn toggle_annotated_only(&mut self) {
        self.annotated_only = !self.annotated_only;
    }

    /// Tree filter: hide reviewed files (`F`).
    pub fn toggle_hide_reviewed(&mut self) {
        self.hide_reviewed = !self.hide_reviewed;
    }

    /// Files visible under the active tree filters.
    pub fn visible_files(&self) -> Vec<&DiffFile> {
        self.files.iter().filter(|f| self.is_visible(f)).collect()
    }

    /// Whether any file passes the active tree filters (no allocation).
    pub fn has_visible_files(&self) -> bool {
        self.files.iter().any(|f| self.is_visible(f))
    }

    fn is_visible(&self, f: &DiffFile) -> bool {
        if self.annotated_only && self.annotations.count_for(&f.path) == 0 {
            return false;
        }
        if self.hide_reviewed && self.reviewed.contains(&f.path) {
            return false;
        }
        true
    }

    /// Lazily load an `all`-mode file's content as context when it is selected.
    pub fn ensure_loaded(&mut self, path: &str) {
        if self.mode != FilterMode::All {
            return;
        }
        let needs = self
            .files
            .iter()
            .any(|f| f.path == path && f.hunks.is_empty());
        if !needs {
            return;
        }
        if let Ok(Some(text)) = self.git.read_file(path)
            && let Some(f) = self.files.iter_mut().find(|f| f.path == path)
        {
            *f = diff::file_as_context(path, &text);
        }
    }

    /// Load every `all`-mode file's content up front so the gutter width can be
    /// computed once per mode and stay stable while navigating between files.
    pub fn ensure_all_loaded(&mut self) {
        if self.mode != FilterMode::All {
            return;
        }
        let paths: Vec<String> = self.files.iter().map(|f| f.path.clone()).collect();
        for path in paths {
            self.ensure_loaded(&path);
        }
    }

    pub fn file(&self, path: &str) -> Option<&DiffFile> {
        self.files.iter().find(|f| f.path == path)
    }

    /// The snapshot's files, sorted by path.
    pub fn files(&self) -> &[DiffFile] {
        &self.files
    }

    pub fn annotations(&self) -> &AnnotationStore {
        &self.annotations
    }

    pub fn is_reviewed(&self, file: &str) -> bool {
        self.reviewed.contains(file)
    }

    pub fn reviewed_count(&self) -> usize {
        self.reviewed.len()
    }

    pub fn mode(&self) -> FilterMode {
        self.mode
    }

    pub fn annotated_only(&self) -> bool {
        self.annotated_only
    }

    pub fn hide_reviewed(&self) -> bool {
        self.hide_reviewed
    }

    pub fn error(&self) -> Option<&Error> {
        self.error.as_ref()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Snapshot contents for the delivery formatter, rebuilt from the diff.
    pub fn contents(&self) -> Contents {
        let mut c = Contents::new();
        for f in &self.files {
            c.insert(
                f.path.clone(),
                message::FileContent {
                    old: f.old_content(),
                    new: f.new_content(),
                },
            );
        }
        c
    }

    /// Annotate a diff line. Text containing the whole word "hunk" expands the
    /// annotation to the line's whole hunk range on its side.
    pub fn annotate_line(&mut self, file: &str, line: usize, kind: Kind, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            self.annotations.remove(file, line, kind);
            return;
        }
        let mut end_line = None;
        if line > 0
            && contains_hunk_word(text)
            && let Some(f) = self.file(file)
            && let Some((_, last)) = f.hunk_range(line, kind == Kind::Removed)
        {
            end_line = Some(last);
        }
        self.annotations.put(Annotation {
            file: file.into(),
            line,
            end_line,
            kind,
            text: text.into(),
        });
    }

    /// Annotate the whole file (line 0).
    pub fn annotate_file(&mut self, file: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            self.annotations.remove(file, 0, Kind::File);
            return;
        }
        self.annotations.put(Annotation {
            file: file.into(),
            line: 0,
            end_line: None,
            kind: Kind::File,
            text: text.into(),
        });
    }

    pub fn delete(&mut self, file: &str, line: usize, kind: Kind) -> bool {
        self.annotations.remove(file, line, kind)
    }

    pub fn mark_reviewed(&mut self, file: &str) {
        self.reviewed.insert(file.into());
    }

    pub fn unmark_reviewed(&mut self, file: &str) {
        self.reviewed.remove(file);
    }

    /// The single delivery message; empty when there are no annotations.
    pub fn delivery(&self) -> String {
        message::format_annotations(&self.annotations, &self.contents())
    }
}

/// Case-insensitive whole-word "hunk" match (word boundaries = non-alphanumeric).
fn contains_hunk_word(text: &str) -> bool {
    let lower = text.to_lowercase();
    let bytes = lower.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut start = 0;
    while let Some(pos) = lower[start..].find("hunk") {
        let abs = start + pos;
        let before_ok = abs == 0 || !is_word(bytes[abs - 1]);
        let after = abs + 4;
        let after_ok = after >= bytes.len() || !is_word(bytes[after]);
        if before_ok && after_ok {
            return true;
        }
        start = abs + 4;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::application::ports::MockGitPort;
    use pretty_assertions::assert_eq;

    fn mock_git() -> MockGitPort {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| {
            Ok("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n fn main() {\n-    old();\n+    new();\n".into())
        });
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_read_file().returning(|_| Ok(None));
        git
    }

    #[test]
    fn open_loads_snapshot() {
        let s = Session::open(Box::new(mock_git())).unwrap();
        assert_eq!(s.files().len(), 1);
        assert_eq!(s.files()[0].path, "a.rs");
    }

    #[test]
    fn open_reads_untracked_through_the_port() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked()
            .returning(|| Ok(vec!["new.rs".into()]));
        git.expect_read_file()
            .withf(|p| p == "new.rs")
            .times(1)
            .returning(|_| Ok(Some("hello\n".into())));
        let s = Session::open(Box::new(git)).unwrap();
        assert_eq!(s.files().len(), 1);
        assert_eq!(s.files()[0].path, "new.rs");
        assert_eq!(s.files()[0].new_content(), vec!["hello"]);
    }

    #[test]
    fn annotate_and_deliver() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_line("a.rs", 2, Kind::Added, "rename this");
        let msg = s.delivery();
        assert!(msg.contains("## a.rs:2 (+)"));
        assert!(msg.contains("    new();"));
        assert!(msg.contains("rename this"));
    }

    #[test]
    fn empty_text_removes() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_line("a.rs", 2, Kind::Added, "note");
        s.annotate_line("a.rs", 2, Kind::Added, "   ");
        assert!(s.annotations().is_empty());
        assert_eq!(s.delivery(), "");
    }

    #[test]
    fn hunk_word_expands_range() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_line("a.rs", 2, Kind::Added, "fix this hunk please");
        let a = s.annotations().get("a.rs", 2, Kind::Added).unwrap();
        assert_eq!(a.end_line, Some(2));
        assert!(s.delivery().contains("## a.rs:2-2 (+)"));
    }

    #[test]
    fn hunk_substring_does_not_expand() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_line("a.rs", 2, Kind::Added, "hunkiness");
        let a = s.annotations().get("a.rs", 2, Kind::Added).unwrap();
        assert_eq!(a.end_line, None);
    }

    #[test]
    fn file_level_annotation() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_file("a.rs", "whole file note");
        assert!(
            s.delivery()
                .contains("## a.rs (file-level)\nwhole file note")
        );
    }

    #[test]
    fn hunk_word_boundaries() {
        assert!(contains_hunk_word("the hunk"));
        assert!(contains_hunk_word("HUNK"));
        assert!(contains_hunk_word("(hunk)"));
        assert!(!contains_hunk_word("hunkiness"));
        assert!(!contains_hunk_word("shunk"));
    }

    #[test]
    fn set_mode_switches_to_all() {
        let mut git = mock_git();
        git.expect_tracked_files()
            .returning(|| Ok(vec!["t.rs".into()]));
        let mut s = Session::open(Box::new(git)).unwrap();
        assert_eq!(s.files()[0].path, "a.rs");
        s.set_mode(FilterMode::All);
        assert_eq!(s.mode(), FilterMode::All);
        assert_eq!(s.files()[0].path, "t.rs");
    }

    #[test]
    fn untracked_toggle_changed_only() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked().returning(|| Ok(vec!["n.rs".into()]));
        git.expect_read_file().returning(|_| Ok(Some("x\n".into())));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        let mut s = Session::open(Box::new(git)).unwrap();
        assert_eq!(s.files().len(), 1);
        s.toggle_untracked();
        assert_eq!(s.files().len(), 0);
        s.toggle_untracked();
        assert_eq!(s.files().len(), 1);
        s.set_mode(FilterMode::All);
        s.toggle_untracked();
        assert_eq!(s.mode(), FilterMode::All);
    }

    #[test]
    fn tree_filters_combine() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_line("a.rs", 2, Kind::Added, "note");
        s.mark_reviewed("a.rs");
        s.toggle_annotated_only();
        assert_eq!(s.visible_files().len(), 1);
        s.toggle_hide_reviewed();
        assert_eq!(s.visible_files().len(), 0);
    }

    #[test]
    fn refresh_keeps_annotations() {
        let mut s = Session::open(Box::new(mock_git())).unwrap();
        s.annotate_line("a.rs", 2, Kind::Added, "note");
        s.refresh();
        assert_eq!(s.annotations().len(), 1);
        assert!(s.error().is_none());
    }

    #[test]
    fn all_mode_lazy_load() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_tracked_files()
            .returning(|| Ok(vec!["t.rs".into()]));
        git.expect_read_file()
            .returning(|_| Ok(Some("line\n".into())));
        let mut s = Session::open(Box::new(git)).unwrap();
        s.set_mode(FilterMode::All);
        assert_eq!(s.files().len(), 1);
        assert!(s.files()[0].hunks.is_empty());
        s.ensure_loaded("t.rs");
        assert!(!s.files()[0].hunks.is_empty());
    }

    #[test]
    fn refresh_failure_keeps_the_previous_snapshot() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        let mut seq = mockall::Sequence::new();
        git.expect_changed_diff()
            .times(1)
            .in_sequence(&mut seq)
            .returning(|| {
                Ok("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n fn main() {\n+    new();\n".into())
            });
        git.expect_changed_diff()
            .times(1)
            .in_sequence(&mut seq)
            .returning(|| Err(Error::Diff("boom".into())));
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_read_file().returning(|_| Ok(None));
        let mut s = Session::open(Box::new(git)).unwrap();
        assert_eq!(s.files().len(), 1);
        s.refresh();
        assert_eq!(s.files().len(), 1, "the previous snapshot stays");
        assert!(s.error().is_some(), "the error shows for R retry");
        // Annotations survive and still deliver from the kept snapshot.
        s.annotate_line("a.rs", 2, Kind::Added, "note");
        assert!(s.delivery().contains("## a.rs:2 (+)"));
    }

    #[test]
    fn retry_after_error_recovers() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        let mut seq = mockall::Sequence::new();
        let ok = || {
            Ok(
                "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-a\n+b\n"
                    .to_string(),
            )
        };
        git.expect_changed_diff()
            .times(1)
            .in_sequence(&mut seq)
            .returning(ok);
        git.expect_changed_diff()
            .times(1)
            .in_sequence(&mut seq)
            .returning(|| Err(Error::Diff("boom".into())));
        git.expect_changed_diff()
            .times(1)
            .in_sequence(&mut seq)
            .returning(ok);
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_read_file().returning(|_| Ok(None));
        let mut s = Session::open(Box::new(git)).unwrap();
        s.refresh();
        assert!(s.error().is_some());
        s.refresh();
        assert!(s.error().is_none(), "a successful retry clears the error");
        assert_eq!(s.files().len(), 1);
    }

    #[test]
    fn version_bumps_on_every_reload() {
        let mut git = MockGitPort::new();
        git.expect_root().returning(|| Ok("/repo".into()));
        git.expect_changed_diff().returning(|| Ok(String::new()));
        git.expect_untracked().returning(|| Ok(vec![]));
        git.expect_read_file().returning(|_| Ok(None));
        git.expect_tracked_files().returning(|| Ok(vec![]));
        let mut s = Session::open(Box::new(git)).unwrap();
        let v0 = s.version();
        s.refresh();
        assert!(s.version() > v0, "refresh invalidates view caches");
        s.toggle_untracked();
        assert!(s.version() > v0 + 1, "untracked re-reads the snapshot");
    }
}
