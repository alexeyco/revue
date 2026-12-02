//! Icon glyph sets: Nerd Font (devicons) and a plain-Unicode fallback. Pure
//! data — the detection of which set to use lives in an adapter.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSet {
    Nerd,
    Unicode,
}

impl IconSet {
    /// File-type icon by extension (Nerd devicons), or a generic glyph.
    pub fn file(self, path: &str) -> &'static str {
        match self {
            IconSet::Unicode => "\u{25AA}", // ▪
            IconSet::Nerd => nerd_file(path),
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{F07B}",    //
            IconSet::Unicode => "\u{25B8}", // ▸
        }
    }

    pub fn comment(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{F0E5}",    //
            IconSet::Unicode => "\u{25CF}", // ●
        }
    }

    pub fn reviewed(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{F00C}",    //
            IconSet::Unicode => "\u{2713}", // ✓
        }
    }

    pub fn mode(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{E702}",    //
            IconSet::Unicode => "\u{00B1}", // ±
        }
    }

    /// Word-wrap toggle indicator.
    pub fn wrap(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{F05B6}",   // 󰖶
            IconSet::Unicode => "\u{21A9}", // ↩
        }
    }

    /// Annotated-only filter indicator.
    pub fn annotated(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{F0B0}",    // 
            IconSet::Unicode => "\u{25CF}", // ●
        }
    }

    /// Hide-reviewed toggle indicator.
    pub fn hide_reviewed(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{F070}",    // 
            IconSet::Unicode => "\u{2713}", // ✓
        }
    }

    /// Right-pointing arrow head used to taper the explorer cursor strip.
    pub fn arrow_right(self) -> &'static str {
        match self {
            IconSet::Nerd => "\u{E0B0}",    //
            IconSet::Unicode => "\u{25B6}", // ▶
        }
    }
}

fn nerd_file(path: &str) -> &'static str {
    let base = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if base == "dockerfile" {
        return "\u{E7B0}"; //
    }
    if base == "makefile" || base == "gnumakefile" {
        return "\u{E673}"; //
    }
    if base == ".gitignore" || base == ".gitattributes" {
        return "\u{E702}"; //
    }
    let ext = base.rsplit('.').next().unwrap_or("");
    match ext {
        "rs" => "\u{E7A8}",                                            //
        "lua" => "\u{E620}",                                           //
        "md" | "markdown" => "\u{E73E}",                               //
        "toml" => "\u{E615}",                                          //
        "json" => "\u{E60B}",                                          //
        "yaml" | "yml" => "\u{E615}",                                  //
        "sh" | "bash" | "zsh" | "fish" => "\u{E795}",                  //
        "js" | "mjs" | "cjs" => "\u{E74E}",                            //
        "jsx" => "\u{E7BA}",                                           //
        "ts" => "\u{E628}",                                            //
        "tsx" => "\u{E7BA}",                                           //
        "py" => "\u{E73C}",                                            //
        "go" => "\u{E627}",                                            //
        "rb" => "\u{E739}",                                            //
        "java" => "\u{E738}",                                          //
        "kt" => "\u{E634}",                                            //
        "swift" => "\u{E755}",                                         //
        "c" | "h" => "\u{E61E}",                                       //
        "cpp" | "hpp" | "cc" => "\u{E61D}",                            //
        "cs" => "\u{F81A}",                                            //
        "php" => "\u{E73D}",                                           //
        "html" => "\u{E736}",                                          //
        "css" | "scss" => "\u{E749}",                                  //
        "xml" => "\u{E619}",                                           //
        "sql" => "\u{E706}",                                           //
        "vim" => "\u{E62B}",                                           //
        "hs" => "\u{E777}",                                            //
        "ex" | "exs" => "\u{E62D}",                                    //
        "erl" => "\u{E7B1}",                                           //
        "dart" => "\u{E798}",                                          //
        "r" => "\u{FCD2}",                                             //
        "scala" => "\u{E737}",                                         //
        "tf" | "hcl" => "\u{F106}",                                    //
        "lock" => "\u{F023}",                                          //
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => "\u{F1C5}", //
        "pdf" => "\u{F1C1}",                                           //
        "zip" | "tar" | "gz" => "\u{F1C6}",                            //
        _ => "\u{F016}",                                               //
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_set_never_uses_pua() {
        let set = IconSet::Unicode;
        for glyph in [set.file("a.rs"), set.comment(), set.reviewed()] {
            for c in glyph.chars() {
                assert!(
                    !(0xE000..=0xF8FF).contains(&(c as u32)),
                    "PUA glyph in unicode set"
                );
            }
        }
    }

    #[test]
    fn nerd_file_icons_by_extension() {
        assert_eq!(IconSet::Nerd.file("src/main.rs"), "\u{E7A8}");
        assert_eq!(IconSet::Nerd.file("lua/revue.lua"), "\u{E620}");
        assert_eq!(IconSet::Nerd.file("Dockerfile"), "\u{E7B0}");
        assert_eq!(IconSet::Nerd.file("unknown.xyz"), "\u{F016}");
    }
}
