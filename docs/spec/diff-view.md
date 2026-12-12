# Diff view

## Purpose

Render the selected file with full context, syntax highlighting, and color-only
change marking. See [glossary](../glossary.md).

## Global Constraints

- Diff snapshot cap: 8 MiB - 1 KiB (8 387 584 bytes); at or above it, the read
  fails with an error.
- File read cap: 1 MiB; a missing or larger file reads as empty (it stays in the
  tree, its content unavailable).
- Syntax highlighting is skipped for files over 5000 lines.
- Explorer width: 30 columns default, 16–60 range, 2 columns per `<`/`>` press.

- Scheme detection: `defaults read -g AppleInterfaceStyle` returns `Dark` →
  dark; any other value, or a failed read (the key is absent), → light. A
  missing `defaults` command keeps the dark default. Passed to the TUI as
  `--scheme light|dark`.
- No configuration file; there are no user color overrides.
- Nerd Font icons when the terminal renders them (Rex always does), plain
  Unicode otherwise.

## Requirements

### Single line number

The TUI SHALL show one right-aligned line number per row: the new side for
added/context, the old side for removed.

#### Gutter width

- **WHEN** the diff is drawn
- **THEN** the number column width is
  `max(3, digits of the largest line number shown in any visible file)`
- **AND** it never changes on file navigation; only a change to the visible file
  set (mode, untracked, tree filters, refresh) recomputes it
- **AND** the column renders on every row of the pane, never reaching the
  statusline

#### Visual pad column

- **WHEN** the diff is drawn
- **THEN** a purely visual pad column in the gutter tint follows the number
  column, with no functional meaning
- **AND** a separator column in the line tint follows the pad, before the code
- **AND** on note rows the leading icon and note text start after both columns

### Color-only change marking

The TUI SHALL mark added/removed lines by tint alone, never by `+`/`-` signs or
`@@` headers.

#### Added and removed

- **WHEN** a line is added or removed
- **THEN** it carries a full-width line tint plus a distinct gutter tint (green
  / red)
- **AND** removed lines' syntax is dimmed

#### Context

- **WHEN** a line is unchanged
- **THEN** it stays transparent (no line or gutter tint)

### Syntax highlighting

The TUI SHALL highlight syntax with a fast line lexer, using terminal ANSI role
colors.

#### Roles

- **WHEN** a line is highlighted
- **THEN** keywords, strings, numbers, keys, and comments take terminal ANSI
  colors that follow the user's palette

#### Large files

- **WHEN** a file is over 5000 lines
- **THEN** it renders unhighlighted

#### Unknown file types

- **WHEN** a file's extension is not recognized
- **THEN** it renders through the generic lexer: plain text with literal
  highlighting (true/false/null and the like), strings, and comments — not a
  full language grammar

### Cursor

The TUI SHALL mark the cursor line with a full-row context-dependent backing.

#### Context-dependent tint

- **WHEN** the cursor is on a line
- **THEN** the backing is neutral on context, a deeper green on added, a deeper
  red on removed — the same hues as the line tint

### Word wrap

The TUI SHALL wrap long lines at word boundaries, on by default, toggled with
`w`.

#### Wrapping

- **WHEN** wrap is on and a line exceeds the content width
- **THEN** it wraps at word boundaries (over-long words hard-split)
- **AND** continuation rows keep the gutter and line tint continuous, with an
  empty number

### Scrolling

The TUI SHALL scroll and move the cursor in visual rows so the cursor never
drifts off-screen.

#### Long files

- **WHEN** navigating a file taller than the pane
- **THEN** the view follows the cursor in visual rows
- **AND** the expanded rows are cached, so cursor moves reuse them instead of
  re-wrapping the file

### Hunk navigation

The TUI SHALL jump between hunks with `]` (next) and `[` (previous) in the diff
pane.

#### Jumping

- **WHEN** `]` or `[` is pressed in the diff pane
- **THEN** the cursor lands on the first line of the next / previous hunk (a run
  of added/removed lines)
- **AND** from inside a hunk `[` lands on that hunk's start first; with no hunk
  in that direction the cursor stays put

#### Tree pane

- **WHEN** `]` or `[` is pressed in the tree pane
- **THEN** nothing happens

### Empty diff

The TUI SHALL show a placeholder when the selected file has no lines.

#### No changes

- **WHEN** the selected file has no lines in the current mode
- **THEN** the diff says `No changes in this mode`

#### Nothing to review

- **WHEN** the snapshot has no files (nothing changed, nothing untracked)
- **THEN** the diff shows a faint, centered prompt: "No changes to review" /
  "Press q"
