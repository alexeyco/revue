//! Pure annotation model. No I/O, no framework imports.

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
    /// Identity key: file + line + kind. Re-annotating the same line/side
    /// replaces; a `+` note and a `-` note on the same number are distinct.
    pub fn key(&self) -> (&str, usize, Kind) {
        (&self.file, self.line, self.kind)
    }

    pub fn is_file_level(&self) -> bool {
        self.line == 0
    }
}

/// Ordered collection with replace-on-same-key semantics.
#[derive(Default, Debug)]
pub struct AnnotationStore {
    items: Vec<Annotation>,
}

impl AnnotationStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert or replace the annotation with the same key.
    pub fn put(&mut self, ann: Annotation) {
        if let Some(slot) = self.items.iter_mut().find(|a| a.key() == ann.key()) {
            *slot = ann;
        } else {
            self.items.push(ann);
        }
    }

    /// Remove the annotation with the given key; returns whether it existed.
    pub fn remove(&mut self, file: &str, line: usize, kind: Kind) -> bool {
        let before = self.items.len();
        self.items.retain(|a| a.key() != (file, line, kind));
        self.items.len() != before
    }

    pub fn get(&self, file: &str, line: usize, kind: Kind) -> Option<&Annotation> {
        self.items.iter().find(|a| a.key() == (file, line, kind))
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn count_for(&self, file: &str) -> usize {
        self.items.iter().filter(|a| a.file == file).count()
    }

    /// Delivery order: files by Unicode code point, then line ascending
    /// (file-level line 0 first), then kind for a deterministic tie-break.
    pub fn ordered(&self) -> Vec<&Annotation> {
        let mut refs: Vec<&Annotation> = self.items.iter().collect();
        refs.sort_by(|a, b| {
            a.file
                .cmp(&b.file)
                .then(a.line.cmp(&b.line))
                .then(a.kind.cmp(&b.kind))
        });
        refs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(s.get("a.rs", 2, Kind::Added).unwrap().text, "second");
    }

    #[test]
    fn plus_and_minus_on_same_line_are_distinct() {
        let mut s = AnnotationStore::new();
        s.put(ann("a.rs", 2, Kind::Added, "new side"));
        s.put(ann("a.rs", 2, Kind::Removed, "old side"));
        assert_eq!(s.len(), 2);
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
    fn ordered_files_then_lines_file_level_first() {
        let mut s = AnnotationStore::new();
        s.put(ann("b.rs", 1, Kind::Added, "b1"));
        s.put(ann("a.rs", 5, Kind::Added, "a5"));
        s.put(ann("a.rs", 0, Kind::File, "a-file"));
        s.put(ann("a.rs", 2, Kind::Added, "a2"));
        let order: Vec<(&str, usize)> = s
            .ordered()
            .iter()
            .map(|a| (a.file.as_str(), a.line))
            .collect();
        assert_eq!(
            order,
            vec![("a.rs", 0), ("a.rs", 2), ("a.rs", 5), ("b.rs", 1)]
        );
    }
}
