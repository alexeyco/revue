# Constraints

Exact values binding every requirement. The scenario specs in [spec/](spec/) reference these.

## Platform and scope

- macOS only; Rex is a macOS app.
- Local git repositories only; no remote machines, no hg/jj.
- UI copy and documentation in English.

## Launch

- Global hotkey: `cmd+shift+r`, bound in `~/.config/rex/init.lua` by one `dofile` line loading `lua/revue.lua`.
- Recognized agents: `opencode`, `claude`, `codex`.
- The review tab is labeled `revue` and closes itself when the wrapper exits (`exit.on_completion = true`).

## Limits

- Diff snapshot cap: 8 MiB - 1 KiB (8 387 584 bytes); at or above it, the read fails with an error.
- File read cap: 1 MiB; a missing or larger file reads as empty (it stays in the tree, its content unavailable).
- Syntax highlighting is skipped for files over 5000 lines.
- Explorer width: 30 columns default, 16–60 range, 2 columns per `<`/`>` press.

## Appearance

- Scheme detection: `defaults read -g AppleInterfaceStyle` returns `Dark` → dark; any other value, or a failed read (the key is absent), → light. A missing `defaults` command keeps the dark default. Passed to the TUI as `--scheme light|dark`.
- No configuration file; there are no user color overrides.
- Nerd Font icons when the terminal renders them (Rex always does), plain Unicode otherwise.

## Annotations and delivery

- Annotations are text that may span lines (`shift+enter` or `ctrl+j` breaks a line, also where the terminal sends a plain `Enter` while Shift is physically held); re-annotating replaces; an emptied editor removes.
- No persistence: annotations and reviewed marks live in memory and end with the review.
- Delivered context is exactly the annotated line(s) from the snapshot, no surrounding lines.
- Message ordering: files alphabetical by Unicode code point, annotations ascending by line, file-level first.
- TUI exit codes: `0` quit-and-send, `3` discard (`ctrl+c`), `1` error/crash.
- Delivery happens only on exit `0` with a non-empty message: one paste plus Enter to the origin block.

## Keymap

- Cursor movement is arrows-only; no vim letter motions.
- Commands follow the physical key in any keyboard layout: a character unbound as typed resolves to the US-layout command on the same key via macOS TIS; note text is typed as-is.
- Out-of-scope features stay unbound; the footer never teaches an unbound key.
