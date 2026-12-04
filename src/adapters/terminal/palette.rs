//! Scheme palettes and color mapping. Pure view data.

use ratatui::style::Color;

use crate::core::domain::filetype::Lang;
use crate::core::domain::syntax::Role;

/// Terminal appearance scheme (detected by the wrapper, passed via --scheme).
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Scheme {
    Light,
    Dark,
}

/// Scheme-dependent accent colors + explorer backing. Base text, syntax and
/// gutters use terminal colors (Reset/ANSI) and adapt on their own.
#[derive(Clone, Copy)]
pub struct Palette {
    pub green: Color,
    pub red: Color,
    pub yellow: Color,
    pub cyan: Color,
    pub gray: Color,
    pub text: Color,
    pub sel_active: Color,
    pub sel_inactive: Color,
    pub sel_added: Color,
    pub sel_removed: Color,
    pub dir: Color,
    pub added_bg: Color,
    pub removed_bg: Color,
    pub added_gut: Color,
    pub removed_gut: Color,
    pub num_added: Color,
    pub num_removed: Color,
    pub num_context: Color,
    pub note: Color,
    pub note_bg: Color,
    pub note_gut: Color,
}

pub fn palette(scheme: Scheme) -> Palette {
    match scheme {
        // Soft muted red/green tints, pleasant on dark.
        Scheme::Dark => Palette {
            green: Color::Rgb(63, 185, 80),
            red: Color::Rgb(248, 81, 73),
            yellow: Color::Rgb(210, 153, 34),
            cyan: Color::Rgb(57, 197, 207),
            gray: Color::Rgb(110, 118, 129),
            text: Color::Rgb(230, 237, 243),
            sel_active: Color::Rgb(33, 38, 45),
            sel_inactive: Color::Rgb(26, 31, 38),
            sel_added: Color::Rgb(40, 92, 58),
            sel_removed: Color::Rgb(98, 48, 44),
            dir: Color::Rgb(88, 166, 255),
            added_bg: Color::Rgb(22, 48, 36),
            removed_bg: Color::Rgb(48, 26, 24),
            added_gut: Color::Rgb(32, 72, 46),
            removed_gut: Color::Rgb(76, 38, 36),
            num_added: Color::Rgb(74, 124, 89),
            num_removed: Color::Rgb(134, 89, 85),
            num_context: Color::Rgb(88, 94, 102),
            note: Color::Rgb(227, 179, 65),
            note_bg: Color::Rgb(42, 34, 12),
            note_gut: Color::Rgb(84, 67, 23),
        },
        // Light pastels.
        Scheme::Light => Palette {
            green: Color::Rgb(26, 127, 55),
            red: Color::Rgb(207, 34, 46),
            yellow: Color::Rgb(154, 103, 0),
            cyan: Color::Rgb(27, 124, 131),
            gray: Color::Rgb(110, 119, 129),
            text: Color::Rgb(31, 35, 40),
            sel_active: Color::Rgb(221, 225, 230),
            sel_inactive: Color::Rgb(234, 238, 242),
            sel_added: Color::Rgb(186, 208, 186),
            sel_removed: Color::Rgb(226, 196, 192),
            dir: Color::Rgb(9, 105, 218),
            added_bg: Color::Rgb(220, 232, 220),
            removed_bg: Color::Rgb(242, 226, 223),
            added_gut: Color::Rgb(205, 222, 205),
            removed_gut: Color::Rgb(232, 210, 207),
            num_added: Color::Rgb(108, 148, 118),
            num_removed: Color::Rgb(172, 120, 114),
            num_context: Color::Rgb(148, 153, 159),
            note: Color::Rgb(164, 126, 0),
            note_bg: Color::Rgb(240, 233, 212),
            note_gut: Color::Rgb(218, 207, 170),
        },
    }
}

/// File-icon color by language kind.
pub(super) fn file_icon_color(lang: Lang) -> Color {
    let rgb = match lang {
        Lang::Docker => (69, 150, 206),
        Lang::Make => (160, 116, 196),
        Lang::Git => (232, 77, 49),
        Lang::Rust => (222, 165, 132),
        Lang::Lua => (81, 160, 207),
        Lang::JavaScript | Lang::Json => (203, 203, 65),
        Lang::Jsx | Lang::Tsx => (97, 218, 251),
        Lang::TypeScript | Lang::Markdown => (81, 154, 186),
        Lang::Vue => (66, 184, 131),
        Lang::Css => (86, 182, 194),
        Lang::Markup | Lang::Xml | Lang::Svg => (227, 76, 38),
        Lang::Python => (53, 114, 165),
        Lang::Go => (0, 173, 216),
        Lang::Shell => (137, 224, 81),
        Lang::Toml => (156, 66, 33),
        Lang::Yaml => (203, 23, 30),
        Lang::C
        | Lang::Cpp
        | Lang::CSharp
        | Lang::Java
        | Lang::Kotlin
        | Lang::Swift
        | Lang::Php
        | Lang::Scala => (81, 154, 186),
        Lang::Sql => (218, 216, 216),
        Lang::Lock => (125, 137, 145),
        _ => (109, 128, 134),
    };
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// Map a syntax role to a terminal-friendly ANSI foreground. Plain text uses
/// the scheme's base text color: an explicit foreground keeps the line tint in
/// Rex, which drops a truecolor background on a foreground-reset SGR.
pub(super) fn role_color(role: Role, text: Color) -> Color {
    match role {
        Role::Keyword => Color::Red,
        Role::Str => Color::Green,
        Role::Comment => Color::DarkGray,
        Role::Number => Color::Yellow,
        Role::Key => Color::Blue,
        Role::Plain => text,
    }
}
