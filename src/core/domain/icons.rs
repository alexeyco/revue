//! Icon glyph sets: Nerd Font and a plain-Unicode fallback. Pure
//! data — the detection of which set to use lives in an adapter.

use super::filetype::{self, Lang};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSet {
    Nerd,
    Unicode,
}

impl IconSet {
    /// File-type icon by extension (Nerd Font), or a generic glyph.
    pub fn file(self, path: &str) -> &'static str {
        match self {
            IconSet::Unicode => "\u{25AA}", // ▪
            IconSet::Nerd => nerd_file(filetype::from_path(path)),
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

fn nerd_file(lang: Lang) -> &'static str {
    match lang {
        Lang::Rust => "\u{E7A8}",              //
        Lang::Lua => "\u{E620}",               //
        Lang::Markdown => "\u{E73E}",          //
        Lang::Toml | Lang::Yaml => "\u{E615}", //
        Lang::Json => "\u{E60B}",              //
        Lang::Shell => "\u{E795}",             //
        Lang::JavaScript => "\u{E74E}",        //
        Lang::Jsx | Lang::Tsx => "\u{E7BA}",   //
        Lang::TypeScript => "\u{E628}",        //
        Lang::Python => "\u{E73C}",            //
        Lang::Go => "\u{E627}",                //
        Lang::Ruby => "\u{E739}",              //
        Lang::Java => "\u{E738}",              //
        Lang::Kotlin => "\u{E634}",            //
        Lang::Swift => "\u{E755}",             //
        Lang::C => "\u{E61E}",                 //
        Lang::Cpp => "\u{E61D}",               //
        Lang::CSharp => "\u{F81A}",            //
        Lang::Php => "\u{E73D}",               //
        Lang::Markup => "\u{E736}",            //
        Lang::Css => "\u{E749}",               //
        Lang::Xml => "\u{E619}",               //
        Lang::Sql => "\u{E706}",               //
        Lang::Vim => "\u{E62B}",               //
        Lang::Haskell => "\u{E777}",           //
        Lang::Elixir => "\u{E62D}",            //
        Lang::Erlang => "\u{E7B1}",            //
        Lang::Dart => "\u{E798}",              //
        Lang::R => "\u{FCD2}",                 //
        Lang::Scala => "\u{E737}",             //
        Lang::Terraform => "\u{F106}",         //
        Lang::Lock => "\u{F023}",              //
        Lang::Image | Lang::Svg => "\u{F1C5}", //
        Lang::Pdf => "\u{F1C1}",               //
        Lang::Archive => "\u{F1C6}",           //
        Lang::Docker => "\u{E7B0}",            //
        Lang::Make => "\u{E673}",              //
        Lang::Git => "\u{E702}",               //
        _ => "\u{F016}",                       //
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
