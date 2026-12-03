# Statusline and help

## Purpose

Show the mode, toggle states, counts, and a single help hint in a transparent bottom bar. See [constraints](../constraints.md) and [glossary](../glossary.md).

## Requirements

### Transparent statusline

The TUI SHALL draw the statusline with no background plate, separated from the panes by a thin horizontal rule.

#### Layout

- **WHEN** the statusline is drawn
- **THEN** a gray `─` rule spans the width above it
- **AND** the explorer segment holds the mode label left and `? help` right; the diff segment holds the toggle indicators left and counts right
- **AND** with the tree hidden, one segment carries the mode, indicators, state or `? help`, and counts

### Mode label

The TUI SHALL show the active file mode in the explorer segment.

#### Label

- **WHEN** the mode is `Changed` or `All`
- **THEN** its label and icon show in the mode's own color

### Toggle indicators

The TUI SHALL show `F` (hide reviewed), `f` (annotated only), and `w` (wrap) as Nerd icons aligned under the first code column.

#### On and off

- **WHEN** a toggle is off
- **THEN** its icon is gray
- **AND** when on, its own color plus bold: `F` green, `f` note color, `w` cyan

### Counts

The TUI SHALL show file, reviewed, and annotation counts at the right of the diff segment.

#### Counts

- **WHEN** the statusline is drawn
- **THEN** the counts show with their icons
- **AND** the file count is the snapshot total; tree filters do not change it

### Help hint and cheat sheet

The TUI SHALL show only `? help` as the key hint and open a cheat sheet on `?`.

#### Hint

- **WHEN** nothing else needs the hint slot
- **THEN** the explorer segment shows `? help`
- **AND** while editing a line note it shows Enter save · Esc cancel, while editing a file note the text being typed, and on error the red `R retry`

#### Cheat sheet

- **WHEN** `?` is pressed
- **THEN** a popup lists every bound key grouped into sections (Navigation, Modes & filters, Annotations, View & help, Leaving), with bold section headers, dimmed keys, and plain descriptions — no color coding; `Esc` or `?` closes it

#### No unbound keys

- **WHEN** the hint or cheat sheet is drawn
- **THEN** it never teaches an unbound key
