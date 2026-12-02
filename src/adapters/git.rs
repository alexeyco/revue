//! git2 implementation of GitPort. The only place git2 is imported; it returns
//! plain text/lists and the core parses them.
//!
//! Supports nested repositories: a filesystem walk discovers every directory
//! with a `.git` (descending even into git-ignored directories, at any depth),
//! and each repository's changes are aggregated with paths relative to the root.

use std::path::{Path, PathBuf};

use git2::{DiffFormat, DiffOptions, Repository, StatusOptions};

use crate::core::application::ports::GitPort;
use crate::core::error::Error;

/// Self-imposed limits: the diff output cap and the file read cap.
const DIFF_CAP: usize = 8 * 1024 * 1024 - 1024;
const READ_CAP: u64 = 1024 * 1024;

pub struct GitAdapter {
    root: Repository,
    root_path: PathBuf,
    /// Nested repositories: (repo, path prefix relative to the root, e.g. "foo/bar/").
    nested: Vec<(Repository, String)>,
}

impl GitAdapter {
    pub fn discover(cwd: &str) -> Result<Self, Error> {
        let root = Repository::discover(cwd).map_err(|e| Error::NotARepo(e.to_string()))?;
        let root_path = root.workdir().ok_or(Error::BareRepo)?.to_path_buf();
        let mut nested = Vec::new();
        for (path, prefix) in find_nested(&root_path) {
            if let Ok(repo) = Repository::open(&path) {
                nested.push((repo, prefix));
            }
        }
        Ok(Self {
            root,
            root_path,
            nested,
        })
    }

    fn aggregate_diff(&self) -> Result<String, Error> {
        let mut out = repo_diff(&self.root)?;
        for (repo, prefix) in &self.nested {
            out.push_str(&prefix_diff(&repo_diff(repo)?, prefix));
        }
        Ok(out)
    }
}

/// Walk the tree from `root`, recording every directory that contains a `.git`
/// (except the root itself). Descends into all subdirectories — including
/// git-ignored ones and nested repository working trees — but never into `.git`.
fn find_nested(root: &Path) -> Vec<(PathBuf, String)> {
    let mut result = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let mut has_git = false;
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name == ".git" {
                has_git = true;
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                subdirs.push(path);
            }
        }
        if has_git
            && dir != root
            && let Ok(rel) = dir.strip_prefix(root)
        {
            let prefix = format!("{}/", rel.to_string_lossy().replace('\\', "/"));
            result.push((dir.clone(), prefix));
        }
        stack.extend(subdirs);
    }
    result
}

fn repo_diff(repo: &Repository) -> Result<String, Error> {
    let mut opts = DiffOptions::new();
    opts.context_lines(u32::MAX);
    let head = repo.head().ok().and_then(|h| h.peel_to_tree().ok());
    let diff = repo
        .diff_tree_to_workdir(head.as_ref(), Some(&mut opts))
        .map_err(|e| Error::Diff(e.to_string()))?;
    print_diff(&diff)
}

fn print_diff(diff: &git2::Diff) -> Result<String, Error> {
    let mut buf = String::new();
    diff.print(DiffFormat::Patch, |_delta, _hunk, line| {
        match line.origin() {
            ' ' | '+' | '-' => buf.push(line.origin()),
            _ => {}
        }
        if let Ok(text) = std::str::from_utf8(line.content()) {
            buf.push_str(text);
        }
        true
    })
    .map_err(|e| Error::Diff(e.to_string()))?;
    if buf.len() >= DIFF_CAP {
        return Err(Error::DiffTooLarge);
    }
    Ok(buf)
}

/// Prefix the `---`/`+++` path lines of a unified diff so parsed paths are
/// relative to the root rather than the nested repository.
fn prefix_diff(text: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return text.to_string();
    }
    let mut out = String::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("--- ") {
            out.push_str(&format!("--- {}\n", prefix_side(rest, prefix)));
        } else if let Some(rest) = line.strip_prefix("+++ ") {
            out.push_str(&format!("+++ {}\n", prefix_side(rest, prefix)));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn prefix_side(side: &str, prefix: &str) -> String {
    if side == "/dev/null" {
        return side.to_string();
    }
    if let Some(rest) = side.strip_prefix("a/") {
        format!("a/{}{}", prefix, rest)
    } else if let Some(rest) = side.strip_prefix("b/") {
        format!("b/{}{}", prefix, rest)
    } else {
        format!("{}{}", prefix, side)
    }
}

fn repo_tracked(repo: &Repository) -> Result<Vec<String>, Error> {
    let index = repo.index().map_err(|e| Error::Index(e.to_string()))?;
    Ok(index
        .iter()
        .map(|e| String::from_utf8_lossy(&e.path).to_string())
        .collect())
}

fn repo_untracked(repo: &Repository) -> Result<Vec<String>, Error> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true);
    let statuses = repo
        .statuses(Some(&mut opts))
        .map_err(|e| Error::Status(e.to_string()))?;
    Ok(statuses
        .iter()
        .filter(|s| s.status().is_wt_new())
        .filter_map(|s| s.path().ok().map(|p| p.to_string()))
        // A trailing slash is a directory git does not descend into (a nested
        // repository): its changes come from that repository itself, so it
        // must not surface as a phantom untracked file.
        .filter(|p| !p.ends_with('/'))
        .collect())
}

impl GitPort for GitAdapter {
    fn root(&self) -> Result<String, Error> {
        Ok(self
            .root_path
            .to_string_lossy()
            .trim_end_matches('/')
            .to_string())
    }

    fn changed_diff(&self) -> Result<String, Error> {
        self.aggregate_diff()
    }

    fn tracked_files(&self) -> Result<Vec<String>, Error> {
        let mut paths = repo_tracked(&self.root)?;
        for (repo, prefix) in &self.nested {
            for p in repo_tracked(repo)? {
                paths.push(format!("{}{}", prefix, p));
            }
        }
        paths.sort();
        Ok(paths)
    }

    fn untracked(&self) -> Result<Vec<String>, Error> {
        let mut paths = repo_untracked(&self.root)?;
        for (repo, prefix) in &self.nested {
            for p in repo_untracked(repo)? {
                paths.push(format!("{}{}", prefix, p));
            }
        }
        paths.sort();
        Ok(paths)
    }

    fn read_file(&self, path: &str) -> Result<Option<String>, Error> {
        let full = self.root_path.join(path);
        match std::fs::metadata(&full) {
            Ok(meta) if meta.len() > READ_CAP => return Ok(None),
            Ok(_) => {}
            Err(_) => return Ok(None),
        }
        match std::fs::read_to_string(&full) {
            Ok(text) => Ok(Some(text)),
            Err(_) => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::domain::diff;
    use pretty_assertions::assert_eq;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init_repo(dir: &Path) {
        git(dir, &["init", "-q"]);
        git(dir, &["config", "user.email", "t@t"]);
        git(dir, &["config", "user.name", "t"]);
    }

    fn temp_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        init_repo(dir.path());
        std::fs::write(dir.path().join("a.rs"), "fn main() {\n    old();\n}\n").unwrap();
        git(dir.path(), &["add", "."]);
        git(dir.path(), &["commit", "-qm", "init"]);
        dir
    }

    #[test]
    fn changed_diff_full_context_parses() {
        let dir = temp_repo();
        std::fs::write(dir.path().join("a.rs"), "fn main() {\n    new();\n}\n").unwrap();
        let adapter = GitAdapter::discover(dir.path().to_str().unwrap()).unwrap();
        let text = adapter.changed_diff().unwrap();
        let files = diff::parse_diff(&text);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "a.rs");
        assert_eq!(
            files[0].new_content(),
            vec!["fn main() {", "    new();", "}"]
        );
        assert_eq!(
            files[0].old_content(),
            vec!["fn main() {", "    old();", "}"]
        );
    }

    #[test]
    fn changed_diff_includes_staged() {
        let dir = temp_repo();
        std::fs::write(dir.path().join("a.rs"), "fn main() {\n    staged();\n}\n").unwrap();
        git(dir.path(), &["add", "a.rs"]);
        let adapter = GitAdapter::discover(dir.path().to_str().unwrap()).unwrap();
        let files = diff::parse_diff(&adapter.changed_diff().unwrap());
        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].new_content(),
            vec!["fn main() {", "    staged();", "}"]
        );
    }

    #[test]
    fn untracked_lists_new_files() {
        let dir = temp_repo();
        std::fs::write(dir.path().join("new.rs"), "x\n").unwrap();
        let adapter = GitAdapter::discover(dir.path().to_str().unwrap()).unwrap();
        assert_eq!(adapter.untracked().unwrap(), vec!["new.rs"]);
    }

    #[test]
    fn read_file_caps_and_missing() {
        let dir = temp_repo();
        let adapter = GitAdapter::discover(dir.path().to_str().unwrap()).unwrap();
        assert!(adapter.read_file("a.rs").unwrap().is_some());
        assert!(adapter.read_file("missing.rs").unwrap().is_none());
    }

    #[test]
    fn nested_repo_in_ignored_dir_is_not_swallowed() {
        let dir = temp_repo();
        let root = dir.path();
        // /foo is ignored by the root repo, but holds a nested repo /foo/bar.
        std::fs::write(root.join(".gitignore"), "foo/\n").unwrap();
        git(root, &["add", ".gitignore"]);
        git(root, &["commit", "-qm", "ignore"]);
        std::fs::write(root.join("another.txt"), "root\n").unwrap();
        git(root, &["add", "another.txt"]);
        git(root, &["commit", "-qm", "another"]);
        std::fs::write(root.join("another.txt"), "root changed\n").unwrap();

        let bar = root.join("foo/bar");
        std::fs::create_dir_all(&bar).unwrap();
        init_repo(&bar);
        std::fs::write(bar.join("file.txt"), "old\n").unwrap();
        git(&bar, &["add", "."]);
        git(&bar, &["commit", "-qm", "init"]);
        std::fs::write(bar.join("file.txt"), "new\n").unwrap();

        let adapter = GitAdapter::discover(root.to_str().unwrap()).unwrap();
        let files = diff::parse_diff(&adapter.changed_diff().unwrap());
        let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        paths.sort();
        assert_eq!(paths, vec!["another.txt", "foo/bar/file.txt"]);
        let nested = files.iter().find(|f| f.path == "foo/bar/file.txt").unwrap();
        assert_eq!(nested.new_content(), vec!["new"]);
        assert_eq!(nested.old_content(), vec!["old"]);
    }

    #[test]
    fn nested_repo_at_arbitrary_depth_is_aggregated() {
        let dir = temp_repo();
        let root = dir.path();
        std::fs::write(root.join("root.txt"), "root\n").unwrap();
        git(root, &["add", "root.txt"]);
        git(root, &["commit", "-qm", "root"]);
        std::fs::write(root.join("root.txt"), "root changed\n").unwrap();

        // Three levels below the root, inside an unignored directory.
        let deep = root.join("a/b/c");
        std::fs::create_dir_all(&deep).unwrap();
        init_repo(&deep);
        std::fs::write(deep.join("deep.txt"), "old\n").unwrap();
        git(&deep, &["add", "."]);
        git(&deep, &["commit", "-qm", "init"]);
        std::fs::write(deep.join("deep.txt"), "new\n").unwrap();

        let adapter = GitAdapter::discover(root.to_str().unwrap()).unwrap();
        let files = diff::parse_diff(&adapter.changed_diff().unwrap());
        let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        paths.sort();
        assert_eq!(paths, vec!["a/b/c/deep.txt", "root.txt"]);
        // Untracked and tracked lists carry the same root-relative prefix.
        assert_eq!(adapter.untracked().unwrap(), Vec::<String>::new());
        let tracked = adapter.tracked_files().unwrap();
        assert!(tracked.contains(&"a/b/c/deep.txt".to_string()));
    }

    #[test]
    fn changed_diff_paths_stay_relative_in_subdirectories() {
        let dir = temp_repo();
        let root = dir.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.rs"), "fn a() {}\n").unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "-qm", "init"]);
        std::fs::write(root.join("src/lib.rs"), "fn a() { changed }\n").unwrap();

        let adapter = GitAdapter::discover(root.to_str().unwrap()).unwrap();
        let files = diff::parse_diff(&adapter.changed_diff().unwrap());
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "src/lib.rs");
        // read_file resolves the same root-relative path.
        assert!(adapter.read_file("src/lib.rs").unwrap().is_some());
    }

    #[test]
    fn staged_and_unstaged_changes_combine() {
        let dir = temp_repo();
        let root = dir.path();
        // Stage one change…
        std::fs::write(root.join("a.rs"), "fn main() {\n    staged();\n}\n").unwrap();
        git(root, &["add", "a.rs"]);
        // …and leave a further unstaged change on top of it.
        std::fs::write(
            root.join("a.rs"),
            "fn main() {\n    staged();\n    unstaged();\n}\n",
        )
        .unwrap();

        let adapter = GitAdapter::discover(root.to_str().unwrap()).unwrap();
        let files = diff::parse_diff(&adapter.changed_diff().unwrap());
        assert_eq!(files.len(), 1);
        assert_eq!(
            files[0].new_content(),
            vec!["fn main() {", "    staged();", "    unstaged();", "}"]
        );
    }
}
