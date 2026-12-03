# Keymap

Every bound key. Cursor movement is arrows-only; out-of-scope features stay unbound. Commands follow the physical key, so any keyboard layout works; note text is typed as-is. See [constraints](constraints.md).

## Navigation

| Key              | Action                                                                                    |
| ---------------- | ----------------------------------------------------------------------------------------- |
| `↑` / `↓`        | move (tree: onto a file selects it; diff: line rows)                                      |
| `[` / `]`        | previous / next hunk (diff pane)                                                          |
| `Tab` / `ctrl+p` | flip pane tree ↔ diff                                                                     |
| `Enter`          | contextual: tree focuses the diff / diff annotates the line / list jumps / editor submits |
| `<` / `>`        | explorer width ∓2 columns (16–60)                                                         |
| `t`              | hide / show tree                                                                          |

## Modes and filters

| Key     | Action                          |
| ------- | ------------------------------- |
| `1`/`2` | changed / all files             |
| `u`     | toggle untracked (changed only) |
| `f`     | annotated-only filter           |
| `F`     | hide reviewed                   |
| `R`     | reload snapshot                 |

## Annotations

| Key     | Action                            |
| ------- | --------------------------------- |
| `a`     | annotate line                     |
| `A`     | annotate file                     |
| `d`     | delete line note at cursor        |
| `D`     | delete file note                  |
| `@`     | annotation list popup             |
| `Space` | toggle reviewed; marking advances |

`a`, `A`, `d` and `D` work from either pane: from the tree they focus the diff first. A file note renders (and edits in place) as note rows at the top of the diff.

In the editor: `Enter` saves, `Esc` cancels, `Backspace` deletes a character.

## View and help

| Key | Action                |
| --- | --------------------- |
| `w` | toggle word wrap      |
| `?` | key cheat sheet popup |

## Leaving

| Key      | Action                                        |
| -------- | --------------------------------------------- |
| `q`      | quit and send                                 |
| `ctrl+c` | quit without sending                          |
| `Esc`    | close popup / cancel edit; inert at top level |

`q` acts only at the top level: with the editor open it is note text, with a popup open it is inert. `ctrl+c` discards from anywhere, the editor included.
