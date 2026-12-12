# Address the origin block explicitly

## Context

Rex's `rex.block.call(creator, method, args)` fills `block_id` from the server's
active block, which can differ from the app-focused block the hotkey applies to.
Live testing on 0.1.0-preview.25 showed agent detection failing with "No agent
in this tab" whenever the two differed.

## Decision

Every read of the origin — agent detection and the working directory — goes
through
`rex.call("block.method", { session_id, block_id = ctx.block_id, method, args })`
with the block the hotkey supplied. The same `session_id` and `block_id` are
baked into the tab's command environment as `REVUE_ORIGIN_SESSION` and
`REVUE_ORIGIN_BLOCK` when the window is created, and the wrapper delivers to
exactly that block.

## Status

Accepted. Reconstructed on 2026-12-12 from `lua/revue.lua` and
`wrapper/revue-run.sh`.

## Consequences

- Detection works regardless of which window the server considers active.
- The delivery address is fixed for the tab's life; focus changes during the
  review cannot send the message elsewhere.
- The plugin depends on the `block.method` form with an explicit `block_id`; a
  Rex change to that call breaks detection at once.
