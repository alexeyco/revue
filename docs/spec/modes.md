# File modes and filters

## Purpose

Switch what the tree shows: changes or all files, with optional filters.

## Global Constraints

- macOS only; Rex is a macOS app.
- Local git repositories only; no remote machines, no hg/jj.
- UI copy and documentation in English.

## Requirements

### Two file modes

The TUI SHALL switch between `Changed` and `All` with `1`/`2` without reopening.

#### Changed mode

- **WHEN** `1` is pressed
- **THEN** the tree shows every change against HEAD (staged and unstaged
  together) plus untracked files

#### All mode

- **WHEN** `2` is pressed
- **THEN** the tree shows every tracked file as full context
- **AND** any file or line can be annotated, even on a clean branch

#### Mode switch re-reads

- **WHEN** the mode changes
- **THEN** the snapshot is re-read only if the value actually changed

### Untracked toggle

The TUI SHALL hide or show untracked files with `u` in `Changed` mode.

#### Changed mode

- **WHEN** `u` is pressed in `Changed` mode
- **THEN** untracked files are hidden or shown and the snapshot is re-read

#### All mode

- **WHEN** `u` is pressed in `All` mode
- **THEN** nothing happens

### Tree filters

The TUI SHALL filter the tree by annotations (`f`) and reviewed state (`F`)
without re-reading.

#### Annotated only

- **WHEN** `f` is pressed
- **THEN** the tree toggles between all files of the mode and only files with
  annotations

#### Hide reviewed

- **WHEN** `F` is pressed
- **THEN** reviewed files are hidden; pressing `F` again brings them back

#### Filters combine

- **WHEN** both filters are on
- **THEN** the tree shows only annotated, unreviewed files

### A failed re-read keeps the snapshot

The TUI SHALL keep the previous snapshot when a re-read fails and show the error
in the statusline.

#### Re-read fails

- **WHEN** a re-read fails (refresh `R`, mode switch, untracked toggle: git
  unreadable, diff over the snapshot cap)
- **THEN** the previous snapshot stays, with its annotations and reviewed marks
- **AND** the statusline shows the error with `R retry`
- **AND** a successful retry clears the error and replaces the snapshot
