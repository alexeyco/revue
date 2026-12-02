//! Pure annotation model. No I/O, no framework imports.

use std::collections::BTreeMap;

/// The side of the diff a line annotation names. `File` is a file-level note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Added,
    Removed,
    Context,
    File,
}

impl Kind {
    /// The header suffix: `+`, `-`, or none for context. File-level uses a
    /// different header entirely and never a parenthesized type.
    pub fn marker(self) -> Option<&'static str> {
        match self {
            Kind::Added => Some("+"),
            Kind::Removed => Some("-"),
            Kind::Context | Kind::File => None,
        }
    }
}

/// A single-line annotation. `line == 0` means file-level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    pub file: String,
    pub line: usize,
    pub end_line: Option<usize>,
    pub kind: Kind,
    pub text: String,
}

impl Annotation {
    pub fn is_file_level(&self) -> bool {
        self.line == 0
    }
}

/// Ordered collection with replace-on-same-key semantics. The nested BTreeMap
/// layout makes the delivery order (files by code point, lines ascending,
/// file-level first, kind as tie-break) fall out of iteration, and gives
/// O(log n) keyed access without re-sorting on every read. A revision counter
/// lets view caches detect any change without cloning note texts.
#[derive(Default, Debug)]
pub struct AnnotationStore {
    files: BTreeMap<String, BTreeMap<(usize, Kind), Annotation>>,
    revision: u64,
}

impl AnnotationStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace the annotation with the same key.
    pub fn put(&mut self, ann: Annotation) {
        let key = (ann.line, ann.kind);
        self.files
            .entry(ann.file.clone())
            .or_default()
            .insert(key, ann);
        self.revision += 1;
    }

    /// Remove the annotation with the given key; returns whether it existed.
    pub fn remove(&mut self, file: &str, line: usize, kind: Kind) -> bool {
        let (removed, file_empty) = match self.files.get_mut(file) {
            Some(inner) => {
                let removed = inner.remove(&(line, kind)).is_some();
                (removed, inner.is_empty())
            }
            None => (false, false),
        };
        if removed {
            if file_empty {
                self.files.remove(file);
            }
            self.revision += 1;
        }
        removed
    }

    pub fn get(&self, file: &str, line: usize, kind: Kind) -> Option<&Annotation> {
        self.files.get(file)?.get(&(line, kind))
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn len(&self) -> usize {
        self.files.values().map(BTreeMap::len).sum()
    }

    /// Annotations for one file.
    pub fn count_for(&self, file: &str) -> usize {
        self.files.get(file).map_or(0, BTreeMap::len)
    }

    /// Delivery order: files by Unicode code point, then line ascending
    /// (file-level line 0 first), then kind for a deterministic tie-break.
    pub fn ordered(&self) -> impl Iterator<Item = &Annotation> {
        self.files.values().flat_map(|inner| inner.values())
    }

    /// Bumped by every put/remove; view caches compare it instead of note texts.
    pub fn revision(&self) -> u64 {
        self.revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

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
    fn reannotating_same_key_replaces() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 2, Kind::Added, "first"));
        s.put(ann("a.rs", 2, Kind::Added, "second"));
        assert_eq!(s.len(), 1);
        assert_eq!(s.count_for("a.rs"), 1);
        assert_eq!(s.get("a.rs", 2, Kind::Added).unwrap().text, "second");
    }

    #[test]
    fn plus_and_minus_on_same_line_are_distinct() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 2, Kind::Added, "new side"));
        s.put(ann("a.rs", 2, Kind::Removed, "old side"));
        assert_eq!(s.len(), 2);
        assert_eq!(s.count_for("a.rs"), 2);
    }

    #[test]
    fn remove_deletes_only_the_named_key() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 2, Kind::Added, "x"));
        s.put(ann("a.rs", 2, Kind::Removed, "y"));
        assert!(s.remove("a.rs", 2, Kind::Added));
        assert_eq!(s.len(), 1);
        assert!(s.get("a.rs", 2, Kind::Removed).is_some());
        assert!(!s.remove("a.rs", 2, Kind::Added));
    }

    #[test]
    fn removing_every_note_forgets_the_file() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 2, Kind::Added, "x"));
        assert!(s.remove("a.rs", 2, Kind::Added));
        assert_eq!(s.count_for("a.rs"), 0);
        assert!(s.is_empty());
        // Re-annotating works after the file entry was dropped.
        s.put(ann("a.rs", 3, Kind::Added, "y"));
        assert_eq!(s.count_for("a.rs"), 1);
    }

    #[test]
    fn ordered_files_then_lines_file_level_first() {
        let mut s = AnnotationStore::new();
        s.put(ann("b.rs", 1, Kind::Added, "b1"));
        s.put(ann("a.rs", 5, Kind::Added, "a5"));
        s.put(ann("a.rs", 0, Kind::File, "a-file"));
        s.put(ann("a.rs", 2, Kind::Added, "a2"));
        let order: Vec<(&str, usize)> = s.ordered().map(|a| (a.file.as_str(), a.line)).collect();
        assert_eq!(
            order,
            vec![("a.rs", 0), ("a.rs", 2), ("a.rs", 5), ("b.rs", 1)]
        );
    }

    #[test]
    fn ordered_breaks_ties_by_kind_deterministically() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 2, Kind::Removed, "old"));
        s.put(ann("a.rs", 2, Kind::Context, "ctx"));
        s.put(ann("a.rs", 2, Kind::Added, "new"));
        let kinds: Vec<Kind> = s
            .ordered()
            .filter(|a| a.line == 2)
            .map(|a| a.kind)
            .collect();
        // Kind's declaration order: Added, Removed, Context, File.
        assert_eq!(kinds, vec![Kind::Added, Kind::Removed, Kind::Context]);
    }

    #[test]
    fn revision_bumps_on_every_mutation() {
        let mut s = AnnotationStore::new();
        let r0 = s.revision();
        s.put(ann("a.rs", 2, Kind::Added, "x"));
        assert!(s.revision() > r0);
        s.put(ann("a.rs", 2, Kind::Added, "same key, new text"));
        assert!(s.revision() > r0 + 1);
        assert!(s.remove("a.rs", 2, Kind::Added));
        assert!(s.revision() > r0 + 2);
        assert_eq!(s.remove("a.rs", 2, Kind::Added), false);
        assert_eq!(s.revision(), r0 + 3);
    }
}
