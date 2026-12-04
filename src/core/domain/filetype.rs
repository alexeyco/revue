//! File-type classification: the single place a path becomes a language kind.
//! The syntax lexer's keyword sets, the Nerd icons, and the icon colors all
//! key off `Lang`, so the three never drift apart. Pure domain. The delivery
//! fence language is deliberately not derived from this: the message contract
//! pins it to the lowercased extension itself.

/// The language of a file, from its name or last extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Rust,
    JavaScript,
    Jsx,
    TypeScript,
    Tsx,
    Vue,
    Go,
    Python,
    Ruby,
    Shell,
    Markdown,
    Yaml,
    Json,
    Toml,
    Ini,
    C,
    Cpp,
    CSharp,
    Java,
    Kotlin,
    Swift,
    Php,
    Scala,
    Groovy,
    Dart,
    Css,
    Sql,
    Lua,
    Markup,
    Xml,
    Svg,
    Vim,
    Lisp,
    Clojure,
    Elixir,
    Erlang,
    Haskell,
    Ocaml,
    R,
    Julia,
    Terraform,
    Lock,
    Image,
    Pdf,
    Archive,
    Docker,
    Make,
    Git,
    Other,
}

/// Classify a path by its lowercased basename: special file names first,
/// then the last extension.
pub fn from_path(path: &str) -> Lang {
    let base = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    match base.as_str() {
        "dockerfile" => return Lang::Docker,
        "makefile" | "gnumakefile" => return Lang::Make,
        _ if base.starts_with(".git") => return Lang::Git,
        _ => {}
    }
    match base.rsplit('.').next().unwrap_or("") {
        "rs" => Lang::Rust,
        "js" | "mjs" | "cjs" => Lang::JavaScript,
        "jsx" => Lang::Jsx,
        "ts" => Lang::TypeScript,
        "tsx" => Lang::Tsx,
        "vue" => Lang::Vue,
        "go" => Lang::Go,
        "py" => Lang::Python,
        "rb" => Lang::Ruby,
        "sh" | "bash" | "zsh" | "fish" | "ps1" => Lang::Shell,
        "md" | "markdown" => Lang::Markdown,
        "yaml" | "yml" => Lang::Yaml,
        "json" => Lang::Json,
        "toml" => Lang::Toml,
        "ini" | "cfg" | "conf" => Lang::Ini,
        "c" | "h" => Lang::C,
        "cpp" | "cc" | "cxx" | "hpp" => Lang::Cpp,
        "cs" => Lang::CSharp,
        "java" => Lang::Java,
        "kt" | "kts" => Lang::Kotlin,
        "swift" => Lang::Swift,
        "php" => Lang::Php,
        "scala" => Lang::Scala,
        "groovy" => Lang::Groovy,
        "dart" => Lang::Dart,
        "css" | "scss" | "less" => Lang::Css,
        "sql" => Lang::Sql,
        "lua" => Lang::Lua,
        "html" | "htm" => Lang::Markup,
        "xml" => Lang::Xml,
        "svg" => Lang::Svg,
        "vim" => Lang::Vim,
        "el" => Lang::Lisp,
        "clj" => Lang::Clojure,
        "ex" | "exs" => Lang::Elixir,
        "erl" => Lang::Erlang,
        "hs" => Lang::Haskell,
        "ml" => Lang::Ocaml,
        "r" => Lang::R,
        "jl" => Lang::Julia,
        "tf" | "hcl" => Lang::Terraform,
        "lock" => Lang::Lock,
        "png" | "jpg" | "jpeg" | "gif" | "webp" => Lang::Image,
        "pdf" => Lang::Pdf,
        "zip" | "tar" | "gz" => Lang::Archive,
        _ => Lang::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn special_basenames_win_over_extensions() {
        assert_eq!(from_path("Dockerfile"), Lang::Docker);
        assert_eq!(from_path("src/Makefile"), Lang::Make);
        assert_eq!(from_path("GNUmakefile"), Lang::Make);
        assert_eq!(from_path(".gitignore"), Lang::Git);
        assert_eq!(from_path("sub/.gitattributes"), Lang::Git);
    }

    #[test]
    fn extensions_classify_case_insensitively() {
        assert_eq!(from_path("SRC/Main.RS"), Lang::Rust);
        assert_eq!(from_path("a/b/c.MD"), Lang::Markdown);
        assert_eq!(from_path("x.TS"), Lang::TypeScript);
    }

    #[test]
    fn sibling_extensions_share_a_kind() {
        assert_eq!(from_path("run.sh"), Lang::Shell);
        assert_eq!(from_path("run.ps1"), Lang::Shell);
        assert_eq!(from_path("a.yaml"), Lang::Yaml);
        assert_eq!(from_path("a.yml"), Lang::Yaml);
        assert_eq!(from_path("a.ini"), Lang::Ini);
        assert_eq!(from_path("a.cfg"), Lang::Ini);
    }

    #[test]
    fn unknown_paths_fall_back_to_other() {
        assert_eq!(from_path("LICENSE"), Lang::Other);
        assert_eq!(from_path("weird.unknown"), Lang::Other);
        assert_eq!(from_path(""), Lang::Other);
    }
}
