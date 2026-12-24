# Changelog

All notable changes to this project are documented in this file.

The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0.html), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.2] - 2026-12-24

### Added

- Support for Git repositories that use reftable references or SHA-256 object
  IDs.

### Changed

- Reading Git status may refresh cached file metadata in the index.

## [0.2.1] - 2026-12-13

### Added

- An architecture document under `docs/architecture/` and five decision records
  under `docs/adr/`.

### Changed

- Brought the seven repository artifacts to the `artifacts` skill format.
- Moved the exact values of `docs/constraints.md` into each specification's
  Global Constraints.
- Dated the release headings of this changelog.

### Removed

- `docs/design.md` and `docs/constraints.md`.

## [0.2.0] - 2026-12-12

### Added

- Pi as a recognized agent: the review hotkey now also accepts a tab running
  `pi`, detected from `program_status` like `opencode`/`claude`/`codex`.

## [0.1.0] - 2026-12-05

First release: the revue plugin for Rex.

### Added

- Daily Dependabot checks for Cargo dependencies and GitHub Actions.
- A configurable hotkey (default `cmd+shift+r`) opens a review tab on the
  focused agent's repository; the glue detects the agent
  (`opencode`/`claude`/`codex`) and focuses an existing review for the same
  origin.
- Rust TUI with `Changed`/`All` modes, a hierarchical explorer, and a color-only
  diff (single right-aligned line number, no `+`/`-` signs) with a fast syntax
  lexer, word wrap, and hunk jumps (`[`/`]`); the tree scrolls to keep the
  cursor visible, and a clean branch shows a centered nothing-to-review prompt.
- Line and file annotations rendered as note cards mirroring the line tints (an
  accent strip over the gutter columns, a soft wash over the rest) with an
  in-place editor: caret movement, multi-line notes (`shift+enter` /
  `ctrl+enter` / `alt+enter` / `ctrl+j`; modifier-aware terminals handled via
  the kitty keyboard protocol, queried at startup; on macOS a terminal that
  sends a plain `Enter` for `shift+enter` still breaks the line, detected
  through the physically held Shift key), a dim placeholder, hunk-range
  expansion, and a scrollable annotation list (`@`) that jumps to the annotated
  line; `D` deletes a file note; the note keys act from either pane, focusing
  the diff.
- Reviewed marking (`Space` toggles; marking advances to the next file), a
  hide-reviewed filter (`F`), and a centered review-complete prompt.
- Transparent statusline with the mode, `F`/`f`/`w` toggle indicators, counts,
  and a sectioned `?` cheat sheet.
- One-message delivery to the origin agent on close (`q` sends, `ctrl+c`
  discards).
- Command keys work in any keyboard layout: unbound characters resolve to the
  physical key's US command via macOS TIS; note text is typed as-is.
- Nested repositories: changes inside ignored sub-repositories are aggregated
  with root-relative paths.
- Adaptive light/dark scheme and Nerd Font icons with a Unicode fallback.
- A release workflow building macOS binaries on a `v*` tag, with
  checksum-verified downloads through Amber.
- A clap CLI: `--scheme light|dark` (validated, case-insensitive), an optional
  repository directory argument, `--help` and `--version`.
- Criterion benchmarks for the syntax lexer (`cargo bench`).
