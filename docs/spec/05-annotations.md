# Annotations

## Purpose

Attach single-line notes to diff lines or whole files and manage them. See [constraints](../constraints.md) and [glossary](../glossary.md).

## Requirements

### Line annotation

The TUI SHALL attach a note to any diff line — added, removed, or context.

#### Create

- **WHEN** `a` (or `Enter` in the diff pane) is pressed on a line and the editor is submitted
- **THEN** the note is stored for file + line + side
- **AND** removed lines annotate the old-side number, others the new-side number

#### From either pane

- **WHEN** `a`, `A`, `d` or `D` is pressed while the tree pane holds focus
- **THEN** the diff pane takes focus first and the action runs — never a silent no-op

#### In-place editor

- **WHEN** the editor opens
- **THEN** the note row under the cursor line becomes the live input, word-wrapped, with the terminal's own cursor at the input position
- **AND** the view stays in place, scrolling only if a long note's caret would fall below the viewport

#### Cancel and remove

- **WHEN** `Esc` is pressed in the editor
- **THEN** it cancels without storing and never closes the review
- **AND** submitting an emptied editor removes the note; reopening on an annotated line starts prefilled

#### File switch cancels

- **WHEN** the file changes (tree move, mode switch, untracked toggle) with an editor open
- **THEN** the editor cancels instead of stranding off-screen

### Note appearance

The TUI SHALL link a note to its line visually.

#### Thread and hook

- **WHEN** a line is annotated
- **THEN** a continuous thread in the note's color marks the gutter column from the line through all note rows
- **AND** a bold hook arrow (`↳`) leads from the line into the note; the note text is italic, scheme-aware yellow/amber, always word-wrapped

#### Tint linkage

- **WHEN** a note row is drawn
- **THEN** its number columns keep the gutter tint and its content keeps the line tint (transparent for context)

### Hunk expansion

The TUI SHALL expand a note to its hunk range when the text contains the whole word "hunk".

#### Whole word hunk

- **WHEN** the note text contains "hunk" (case-insensitive, whole word)
- **THEN** the note covers the line's whole hunk range on its side and the header uses `LINE-END`

### File annotation

The TUI SHALL attach a file-level note with `A` and show it as note rows at the top of the diff.

#### File note

- **WHEN** `A` is pressed and the editor is submitted
- **THEN** the note is stored for the whole file, delivered as `## path (file-level)`
- **AND** the editor opens in place, in the note's rows at the top of the diff, like a line note

#### File note appearance

- **WHEN** the selected file has a file-level note
- **THEN** its rows render above the first line — above the empty-diff placeholder when the file has no lines — with a thread in the note color in the gutter column, the file-type icon in the note color leading the first row, italic text, always word-wrapped
- **AND** the cursor never rests on them

#### Delete file note

- **WHEN** `D` is pressed and the selected file has a file-level note
- **THEN** the note is removed and the rows rebuild immediately
- **AND** without a note nothing happens; an emptied editor removes it too, like a line note

### Delete

The TUI SHALL remove the note at the cursor with `d`.

#### Delete at cursor

- **WHEN** `d` is pressed on an annotated line
- **THEN** the note is removed and the rows rebuild immediately

### Annotation list

The TUI SHALL list every annotation in a popup on `@`.

#### Open and navigate

- **WHEN** `@` is pressed and annotations exist
- **THEN** a popup lists them (at most twelve rows, scrolling inside beyond that)
- **AND** `↑`/`↓` chooses, `Enter` jumps and reveals the line, `Esc` closes

#### No annotations

- **WHEN** `@` is pressed with no annotations
- **THEN** nothing happens
