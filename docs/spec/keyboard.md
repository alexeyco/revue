# Keyboard layout

## Purpose

Keep the keymap working in any keyboard layout while note text stays as typed.

## Global Constraints

- Cursor movement is arrows-only; no vim letter motions.
- Commands follow the physical key in any keyboard layout: a character unbound
  as typed resolves to the US-layout command on the same key via macOS TIS; note
  text is typed as-is.
- Out-of-scope features stay unbound; the footer never teaches an unbound key.

## Requirements

### Commands follow the physical key

The TUI SHALL resolve a character that is unbound as typed to the command
character on the same physical key in the US layout, using the active macOS
keyboard layout.

#### Another layout

- **WHEN** a command key is pressed in a non-US layout (e.g. `ф` for `a`, `й`
  for `q`, `Б` for `<`, `"` for `@` in the Russian layout)
- **THEN** the same command runs as in the US layout

#### Bound characters dispatch as typed

- **WHEN** the typed character is itself a bound command (e.g. `?`, which the
  Russian layout places on another physical key)
- **THEN** it dispatches directly, without layout resolution
- **AND** it runs only once, even if layout resolution would produce another
  command

#### Control keys

- **WHEN** `ctrl+c` is pressed in another layout
- **THEN** the review discards, as in the US layout

#### No layout data

- **WHEN** the active layout cannot be read
- **THEN** keys pass through unchanged and the keymap behaves as in the US
  layout

### Note text stays raw

The TUI SHALL NOT resolve characters through the layout while the note editor is
open.

#### Typing in another language

- **WHEN** the editor is open and non-Latin characters are typed
- **THEN** they enter the note text unchanged
