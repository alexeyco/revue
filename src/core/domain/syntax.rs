//! Syntax-highlight roles. Pure domain; the lexer produces them, and the
//! terminal maps them to ANSI colors.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Plain,
    Keyword,
    Str,
    Comment,
    Number,
    Key,
}
