# Adapt to Rex's renderer instead of configuring around it

## Context

Rex renders the tab, and its renderer differs from a generic terminal: it drops
a truecolor background when the same SGR also resets the foreground, it does not
answer OSC queries, and it bundles Symbols Nerd Font. Users could be given color
settings to work around such quirks, or the plugin could adapt.

## Decision

There is no configuration file and no color override. The wrapper reads the
system appearance with `defaults read -g AppleInterfaceStyle` and passes
`--scheme light|dark`; accents, base text, and gutter digits come from the
scheme palette while syntax roles use terminal ANSI colors. Background-only
spans carry an explicit foreground, and plain text uses the scheme's base color
instead of `Reset`, so line tints and note cards render in Rex as elsewhere.
With `TERM_PROGRAM=rex` the TUI uses Nerd icons without probing; on other
terminals the `has-nerd-font` cascade and a cursor-position probe decide, with
Unicode as the fallback.

## Status

Accepted. Reconstructed on 2026-12-12 from `wrapper/revue-run.sh`,
`src/adapters/icons.rs`, and `src/adapters/terminal/palette.rs`.

## Consequences

- Nothing to configure and nothing to misconfigure; the only option is the
  hotkey.
- The quirk workarounds live in one palette and one wrapper line, each tied to a
  verified Rex behavior.
- A change in Rex's SGR handling would show as odd colors, not as a failure.
- Outside Rex the cursor probe writes a glyph to the terminal at start; a failed
  probe is silent.
