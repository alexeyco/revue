# Leaving and delivery

## Purpose

Close the review and hand the annotations to the origin agent as one message.
See [message format](message-format.md).

## Global Constraints

- Global hotkey: `cmd+shift+r` by default, configurable with `opts.key` when
  setting up the plugin.
- Recognized agents: `opencode`, `claude`, `codex`, `pi`.
- The review tab is labeled `revue` and closes itself when the wrapper exits
  (`exit.on_completion = true`).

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

### Exit keys

The TUI SHALL exit with a send intent on `q` and without sending on `ctrl+c`.

#### Quit and send

- **WHEN** `q` is pressed
- **THEN** the TUI exits `0` with the formatted message and the wrapper delivers
  it

#### Discard

- **WHEN** `ctrl+c` is pressed
- **THEN** the TUI exits `3` and nothing is delivered, from the editor included

#### Not from the editor or a popup

- **WHEN** `q` is pressed while the editor or a popup is open
- **THEN** the review does not exit: the editor takes `q` as note text, a popup
  ignores it

#### Crash

- **WHEN** the TUI exits nonzero (crash, or the delivery message could not be
  written)
- **THEN** the wrapper delivers nothing and the tab closes

### Esc is contextual

The TUI SHALL use `Esc` to close popups and cancel edits, never to quit.

#### Popup or editor

- **WHEN** `Esc` is pressed with a popup or editor open
- **THEN** it closes the popup or cancels the edit; at the top level it is inert

### Delivery on close

The wrapper SHALL deliver the annotations to the origin block after a clean
send, only when there is something to send.

#### Something to send

- **WHEN** the TUI exits `0` with a non-empty message
- **THEN** the wrapper pastes it to the origin block (`block.event` paste) and
  presses Enter (`send-key enter`)
- **AND** the tab closes when the wrapper finishes

#### Nothing to send

- **WHEN** the TUI exits `0` with an empty message, or exits `3`/`1`
- **THEN** nothing is pasted and the tab closes

#### Delivery fails

- **WHEN** the paste or Enter fails (origin closed, API error)
- **THEN** the wrapper reports an error and the annotations are lost (no
  persistence)
