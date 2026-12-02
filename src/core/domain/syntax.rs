//! Syntax-highlight roles. Pure domain; the adapter maps library scopes to
//! these, and the terminal maps them to ANSI colors.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Plain,
    Keyword,
    Str,
    Comment,
    Number,
    Key,
}
