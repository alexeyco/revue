# Reviewed marking

## Purpose

Mark files done and advance through them; signal when the review is complete.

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

## Requirements

### Mark reviewed and advance

The TUI SHALL mark the current file reviewed with `Space` and advance to the
next visible file in either pane.

#### Mark and advance

- **WHEN** `Space` is pressed on an unreviewed file
- **THEN** the file is marked reviewed (dimmed with a check icon in the tree)
- **AND** the cursor advances to the next visible file, revealed from its top,
  in either pane

#### Unmark in place

- **WHEN** `Space` is pressed on a reviewed file
- **THEN** the reviewed mark is removed and the file stays selected at the same
  cursor position

#### Mark hides the current file

- **WHEN** `F` (hide reviewed) is on and `Space` marks the current file
- **THEN** the file leaves the tree and the next file is already at the same
  index

#### Marking the last file

- **WHEN** `Space` marks the last visible file and `F` is off
- **THEN** the file stays selected, now dimmed with the check icon

#### In memory only

- **WHEN** the review closes
- **THEN** reviewed marks end with it; nothing persists

### Review complete

The TUI SHALL prompt to send when every file is reviewed and hidden.

#### All reviewed and hidden

- **WHEN** every file is reviewed and `F` hides them all
- **THEN** the explorer stays empty
- **AND** the diff shows a faint, centered prompt: "Time to send your comments
  to the agent" / "Press q"
