# Keep the core pure behind three outbound ports

## Context

The TUI needs git, syntax highlighting, and a macOS layout lookup, each of which
drags in a framework or an operating-system API. Business rules — annotation
semantics, message ordering, diff parsing, filters — should be testable without
any of them.

## Decision

`src/core/` imports no framework or I/O: no `ratatui`, `crossterm`, `git2`,
`std::fs`, or process API. The application layer reaches the outside only
through three outbound ports named after capabilities: `GitPort` returns diff
text and file lists, `SyntaxPort` returns highlighted spans for a line, and
`LayoutPort` resolves a typed character to the US-layout command on the same
physical key. Adapters implement them — `adapters/git.rs` on git2,
`adapters/syntax/` with a character-scanner lexer, `adapters/layout.rs` on macOS
TIS. The terminal is the inbound adapter and holds no business rules. Errors are
typed with `thiserror` and cross the ports. One library target serves the
binary, the tests, and the benchmarks.

## Status

Accepted. Reconstructed on 2026-12-12 from `src/core/application/ports.rs`,
`src/core/`, `src/adapters/`, and `src/lib.rs`.

## Consequences

- Domain and message tests are plain `cargo test` with no mocks; the session is
  tested with fake ports; the git adapter against a real temporary repository.
- The core parses the diff text, so git2 stays out of it and the parse is
  testable on strings.
- Icon-set detection has no port because only the terminal consumes it.
- The rule is enforced by review; nothing in `make check` rejects an import.
