//! Hierarchical file tree built from paths. Pure domain. Directories are always
//! expanded and are not selectable — only files are navigable.

/// One rendered tree row: the box-drawing prefix, whether it is a directory,
/// the display name, and the full path (files carry their repo-relative path).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub prefix: String,
    pub is_dir: bool,
    pub name: String,
    pub path: String,
}

#[derive(Default)]
struct Node {
    children: std::collections::BTreeMap<String, Node>,
    is_file: bool,
}

/// Build the fully-expanded tree rows for the given file paths. Directories sort
/// before files, each alphabetically. File rows appear in visual (top-to-bottom)
/// order, which is the navigation order.
pub fn build_tree(paths: &[String]) -> Vec<TreeRow> {
    let mut root = Node::default();
    for path in paths {
        let parts: Vec<&str> = path.split('/').collect();
        let mut cur = &mut root;
        for (i, part) in parts.iter().enumerate() {
            cur = cur.children.entry((*part).to_string()).or_default();
            cur.is_file = i == parts.len() - 1;
        }
    }
    let mut rows = Vec::new();
    flatten(&root, "", "", &mut rows);
    rows
}

fn flatten(node: &Node, prefix: &str, path_prefix: &str, rows: &mut Vec<TreeRow>) {
    let mut dirs: Vec<(&String, &Node)> =
        node.children.iter().filter(|(_, n)| !n.is_file).collect();
    let mut files: Vec<(&String, &Node)> =
        node.children.iter().filter(|(_, n)| n.is_file).collect();
    dirs.sort_by(|a, b| a.0.cmp(b.0));
    files.sort_by(|a, b| a.0.cmp(b.0));
    let entries: Vec<(&String, &Node)> = dirs.into_iter().chain(files).collect();

    for (name, child) in entries.iter() {
        let path = if path_prefix.is_empty() {
            (*name).clone()
        } else {
            format!("{}/{}", path_prefix, name)
        };
        rows.push(TreeRow {
            prefix: prefix.to_string(),
            is_dir: !child.is_file,
            name: (*name).clone(),
            path: path.clone(),
        });
        if !child.is_file {
            flatten(child, &format!("{}  ", prefix), &path, rows);
        }
    }
}

/// The file paths in visual tree order (the navigation order).
pub fn file_order(rows: &[TreeRow]) -> Vec<String> {
    rows.iter()
        .filter(|r| !r.is_dir)
        .map(|r| r.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn paths(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn nests_directories_and_files() {
        let rows = build_tree(&paths(&[
            "src/core/a.rs",
            "src/core/b.rs",
            "src/main.rs",
            "Cargo.toml",
        ]));
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["src", "core", "a.rs", "b.rs", "main.rs", "Cargo.toml"]
        );
        assert!(rows[0].is_dir);
        assert!(!rows[2].is_dir);
        assert_eq!(rows[2].path, "src/core/a.rs");
    }

    #[test]
    fn dirs_before_files_and_indent() {
        let rows = build_tree(&paths(&["z.rs", "a_dir/f.rs", "a.rs"]));
        // a_dir (dir) first, then a.rs, z.rs (files alphabetical)
        assert_eq!(rows[0].name, "a_dir");
        assert!(rows[0].is_dir);
        assert_eq!(rows[0].prefix, "");
        assert_eq!(rows[1].name, "f.rs");
        assert_eq!(rows[1].prefix, "  ");
        assert_eq!(rows[2].name, "a.rs");
        assert_eq!(rows[3].name, "z.rs");
        assert_eq!(rows[3].prefix, "");
    }

    #[test]
    fn file_order_is_visual_order() {
        let rows = build_tree(&paths(&["src/b.rs", "src/a.rs", "top.rs"]));
        assert_eq!(file_order(&rows), vec!["src/a.rs", "src/b.rs", "top.rs"]);
    }
}
