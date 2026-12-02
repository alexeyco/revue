# Keymap

Every bound key. Navigation is arrows-only; out-of-scope features stay unbound. See [constraints](constraints.md).

## Navigation

| Key              | Action                                                            |
| ---------------- | ----------------------------------------------------------------- |
| `↑` / `↓`        | move (tree: onto a file selects it; diff: line rows)              |
| `Tab` / `ctrl+p` | flip pane tree ↔ diff                                             |
| `Enter`          | contextual: open file / annotate line / list jump / editor submit |
| `<` / `>`        | explorer width ∓2 columns (16–60)                                 |
| `t`              | hide / show tree                                                  |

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
| `d`     | delete annotation at cursor       |
| `@`     | annotation list popup             |
| `Space` | toggle reviewed; marking advances |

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
