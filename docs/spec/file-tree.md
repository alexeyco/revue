# File tree

## Purpose

Show the files hierarchically and navigate them. See [glossary](../glossary.md).

## Global Constraints

- Diff snapshot cap: 8 MiB - 1 KiB (8 387 584 bytes); at or above it, the read
  fails with an error.
- File read cap: 1 MiB; a missing or larger file reads as empty (it stays in the
  tree, its content unavailable).
- Syntax highlighting is skipped for files over 5000 lines.
- Explorer width: 30 columns default, 16–60 range, 2 columns per `<`/`>` press.

## Requirements

### Hierarchical explorer

The TUI SHALL show a directory tree with plain indentation, directories before
files, each alphabetical.

#### Always expanded

- **WHEN** the tree is shown
- **THEN** directories are always expanded, neither selectable nor collapsible
- **AND** there are no connector lines and no root row

#### File icons

- **WHEN** a file row is drawn
- **THEN** it leads with a type-colored icon; directories render in one uniform
  color

### Cursor navigates files only

The TUI SHALL move the cursor over files in visual top-to-bottom order, skipping
directories.

#### Moving onto a file

- **WHEN** the cursor moves onto a file
- **THEN** that file is shown in the diff at once, no `Enter`
- **AND** the tree cursor rests on the shown file whenever it is visible

### Selection cursor

The TUI SHALL mark the selected file with a selection strip tapering into a
right-pointing arrow head.

#### Focused and unfocused

- **WHEN** the tree pane holds focus
- **THEN** the strip is bright; when the diff holds focus it is dim
- **AND** the arrow head is the strip's own color over the transparent pane
- **AND** one empty column separates the arrow head from the diff

#### Annotation count

- **WHEN** a file has annotations
- **THEN** their count is right-aligned one column short of the arrow, so the
  arrow never overlaps it

#### Reviewed file

- **WHEN** a file is reviewed
- **THEN** it shows a check icon and is dimmed

### Explorer width

The TUI SHALL resize the explorer with `<`/`>`.

#### Resizing

- **WHEN** `<` or `>` is pressed
- **THEN** the width changes by 2 columns, clamped to 16–60, starting at 30
- **AND** the diff takes the rest

### Hide the tree

The TUI SHALL hide or show the whole tree with `t`.

#### Toggle

- **WHEN** `t` is pressed
- **THEN** the explorer hides or shows and the diff takes the full width

### Empty tree

The TUI SHALL distinguish why the tree is empty.

#### No files

- **WHEN** tree filters (`f`) leave no visible files
- **THEN** the tree says `No files`

#### Clean branch

- **WHEN** the snapshot has no files (nothing changed, nothing untracked)
- **THEN** the tree stays empty (see [diff view](diff-view.md))

#### All reviewed and hidden

- **WHEN** every file is reviewed and `F` hides them all
- **THEN** the tree stays empty (see [reviewed](reviewed.md))
