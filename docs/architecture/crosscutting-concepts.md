# 8. Crosscutting Concepts

## Exit Codes and the Message File

The TUI renders to the terminal and writes the message to the file named in
`REVUE_MSG_FILE`, or to stdout when the variable is unset. Exit 0 means
quit-and-send, 3 discard (`ctrl+c`), 1 error or crash; a failed write is a
nonzero exit. The wrapper delivers only on 0 with a non-empty message
(`src/main.rs`, `wrapper/revue-run.sh`).

## Origin Addressing

The glue bakes `REVUE_ORIGIN_SESSION` and `REVUE_ORIGIN_BLOCK` into the tab's
command environment at creation, so the delivery address cannot change with
focus. Agent and cwd reads pass the origin `block_id` explicitly through
`rex.call("block.method", …)` (`lua/revue.lua`).

## The Pure Core Rule

Dependencies point inward: adapters depend on application, application on
domain, domain on nothing external. `src/core/` imports no `ratatui`,
`crossterm`, `git2`, `std::fs`, or process API. The rule is enforced by review;
nothing in `make check` checks imports.

## Errors

`core::error::Error` is typed with `thiserror` and crosses the port boundaries.
The session keeps the last error for the statusline, where a failed re-read
shows in red with `R retry`; the binary propagates with `anyhow` and prints one
`revue: ` line to stderr before exiting 1.

## Layout-Aware Keys

A character unbound as typed is resolved to the US-layout command on the same
physical key through `LayoutPort`; bound characters dispatch as typed, and note
text is never resolved. TIS is queried on the main thread only
(`src/adapters/layout.rs`, `src/adapters/terminal/keys.rs`).

## Scheme and Colors

The wrapper reads the system appearance and passes `--scheme`; accents, base
text, and gutter digits come from the scheme palette, syntax roles from terminal
ANSI colors. Background-only spans carry an explicit foreground because Rex
drops a truecolor background in an SGR that also resets the foreground
(`src/adapters/terminal/palette.rs`).

## Icon Set

`TERM_PROGRAM=rex` short-circuits to Nerd icons. Elsewhere the `has-nerd-font`
cascade decides, then a cursor-position probe for unknown terminals; any probe
failure falls back to Unicode. Icons ship as two tables in
`core/domain/icons.rs`.

## Nested Repositories

At open, the git adapter walks the filesystem from the root into every
subdirectory that holds a `.git`, including ignored ones, never into `.git`
itself. Each repository's changes are prefixed to root-relative paths before
parsing, and a nested repository is dropped from the root's untracked list
(`src/adapters/git.rs`).

## Filters and Modes

`Changed` and `All` re-read the snapshot; the untracked toggle re-reads in
`Changed` only; the annotated-only and hide-reviewed filters combine without
re-reading. The tree and navigation are rebuilt from the visible files
(`src/core/application/session.rs`).

## Syntax Highlighting Size Guard

Files over 5000 lines render unhighlighted; unknown file types go through the
generic lexer. The lexer is a character scanner behind `SyntaxPort` with state
threaded across lines (`src/adapters/syntax/mod.rs`).
