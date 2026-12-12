# Show the tab with a queued client action and a head start

## Context

Creating a window with `focus = true` changes the server's active window but not
the tab the app displays. Actions from the CLI are refused with 403 while Remote
Control is off, and the plugin must not require Remote Control.

## Decision

After creating the review window, the glue queues the client action
`session.select { session_id, window_id }` through `rex.client.queue`, which
runs from a hotkey-triggered action without Remote Control. Because queued
actions run only after the Lua `run` returns and can lose to the app's
window-creation event, the glue first waits 0.3 s on a sleeping `rex.exec`
subprocess. Focusing an already open review for the same origin queues the
select without the head start. The window is created with
`exit.on_completion = true`, so the tab closes when the wrapper exits.

## Status

Accepted. Reconstructed on 2026-12-12 from `lua/revue.lua`.

## Consequences

- The plugin works with Remote Control off and never calls `rex do` or
  `client.perform`.
- The head start is a mitigation, not a guarantee; an unfocused review tab
  remains possible under load.
- A server restart forgets the glue's origin-to-review registry, so the
  focus-existing path degrades to opening a second tab.
- Config actions have no `rex.sleep`; the wait costs one subprocess.
