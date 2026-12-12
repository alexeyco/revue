# Annotations

## Purpose

Attach notes to diff lines or whole files and manage them. See
[glossary](../glossary.md).

## Global Constraints

- Annotations are text that may span lines (`shift+enter` or `ctrl+j` breaks a
  line, also where the terminal sends a plain `Enter` while Shift is physically
  held); re-annotating replaces; an emptied editor removes.
- No persistence: annotations and reviewed marks live in memory and end with the
  review.
- Delivered context is exactly the annotated line(s) from the snapshot, no
  surrounding lines.
- Message ordering: files alphabetical by Unicode code point, annotations
  ascending by line, file-level first.
- TUI exit codes: `0` quit-and-send, `3` discard (`ctrl+c`), `1` error/crash.
- Delivery happens only on exit `0` with a non-empty message: one paste plus
  Enter to the origin block.

- Cursor movement is arrows-only; no vim letter motions.
- Commands follow the physical key in any keyboard layout: a character unbound
  as typed resolves to the US-layout command on the same key via macOS TIS; note
  text is typed as-is.
- Out-of-scope features stay unbound; the footer never teaches an unbound key.

## Requirements

### Line annotation

The TUI SHALL attach a note to any diff line — added, removed, or context.

#### Create

- **WHEN** `a` (or `Enter` in the diff pane) is pressed on a line and the editor
  is submitted
- **THEN** the note is stored for file + line + side
- **AND** removed lines annotate the old-side number, others the new-side number

#### From either pane

- **WHEN** `a`, `A`, `d` or `D` is pressed while the tree pane holds focus
- **THEN** the diff pane takes focus first and the action runs — never a silent
  no-op

#### In-place editor

- **WHEN** the editor opens
- **THEN** the note card under the cursor line becomes the live input,
  word-wrapped, with the terminal's own cursor at the caret position
- **AND** an empty editor shows a dim `note…` placeholder in the card
- **AND** the view stays in place, scrolling only to keep the caret row on
  screen

#### Editing keys

- **WHEN** the editor is open
- **THEN** `Enter` saves; `shift+enter`, `ctrl+enter`, `alt+enter` or `ctrl+j`
  breaks the line at the caret; `Esc` cancels
- **AND** on a terminal that reports a plain `Enter` for `shift+enter` (Rex,
  Apple's Terminal), a physically held Shift key turns that `Enter` into a line
  break
- **AND** `←`/`→`/`↑`/`↓` move the caret within and between the note's lines;
  `Backspace` deletes at the caret, joining lines at a line start

#### Cancel and remove

- **WHEN** `Esc` is pressed in the editor
- **THEN** it cancels without storing and never closes the review
- **AND** submitting an emptied editor removes the note; reopening on an
  annotated line starts prefilled

#### File switch cancels

- **WHEN** the file changes (tree move, mode switch, untracked toggle) with an
  editor open
- **THEN** the editor cancels instead of stranding off-screen

### Note appearance

The TUI SHALL render a note as a card under its line.

#### Card

- **WHEN** a line is annotated
- **THEN** the note renders as rows directly under the line, mirroring the line
  tints' structure: an accent tint in the note hue over the first cells — the
  same width as a code row's gutter tint — and a soft wash over the rest of
  every row
- **AND** the text starts on the code content column, note-colored,
  word-wrapped, not italic
- **AND** the whole note (every wrapped row, every line) reads as one card

#### Multi-line notes

- **WHEN** a note's text spans several lines
- **THEN** each line renders as its own wrapped rows inside the same card
- **AND** it is delivered as multi-line text, header and quote unchanged

### Hunk expansion

The TUI SHALL expand a note to its hunk range when the text contains the whole
word "hunk".

#### Whole word hunk

- **WHEN** the note text contains "hunk" (case-insensitive, whole word)
- **THEN** the note covers the line's whole hunk range on its side and the
  header uses `LINE-END`

### File annotation

The TUI SHALL attach a file-level note with `A` and show it as a card at the top
of the diff.

#### File note

- **WHEN** `A` is pressed and the editor is submitted
- **THEN** the note is stored for the whole file, delivered as
  `## path (file-level)`
- **AND** the editor opens in place, in the note's card at the top of the diff,
  like a line note
- **AND** the view scrolls to the card when it opens above the viewport

#### File note appearance

- **WHEN** the selected file has a file-level note
- **THEN** its card renders above the first line — above the empty-diff
  placeholder when the file has no lines — with the same accent strip and wash
- **AND** the cursor never rests on its rows

#### Delete file note

- **WHEN** `D` is pressed and the selected file has a file-level note
- **THEN** the note is removed and the rows rebuild immediately
- **AND** without a note nothing happens; an emptied editor removes it too, like
  a line note

### Delete

The TUI SHALL remove the note at the cursor with `d`.

#### Delete at cursor

- **WHEN** `d` is pressed on an annotated line
- **THEN** the note is removed and the rows rebuild immediately

### Annotation list

The TUI SHALL list every annotation in a popup on `@`.

#### Open and navigate

- **WHEN** `@` is pressed and annotations exist
- **THEN** a popup lists them (at most twelve rows, scrolling inside beyond
  that; a multi-line note shows its first line)
- **AND** `↑`/`↓` chooses, `Enter` jumps and reveals the line, `Esc` closes

#### No annotations

- **WHEN** `@` is pressed with no annotations
- **THEN** nothing happens
