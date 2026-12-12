# Deliver through the wrapper, never from the TUI

## Context

The annotations must reach the agent block that opened the review. The TUI owns
the terminal while it runs, so it cannot paste into another block through the
`rex` CLI without leaving the screen; and a message that is lost on the way must
never look like a clean send.

## Decision

The TUI knows nothing about Rex. It renders to the terminal, writes the delivery
message to the file named in `REVUE_MSG_FILE` (or to stdout when the variable is
unset), and exits 0 on quit-and-send, 3 on discard, and 1 on any error,
including a failed write. The wrapper that started it reads the exit code; only
on 0 with a non-empty message does it paste the text to the origin block with
`rex api call block.event` and press Enter with `rex send-key enter`. The TUI
never calls `rex`.

## Status

Accepted. Reconstructed on 2026-12-12 from `src/main.rs`,
`wrapper/revue-run.sh`, and the delivery specification.

## Consequences

- A crash, a discard, or an unwritable file delivers nothing; there is no path
  from a lost message to a sent one.
- The TUI runs by hand for development: the message goes to stdout.
- The terminal stays free for the UI and for the cursor-position probe.
- The delivery path is shell and an external CLI, verified by
  `scripts/verify-loop.sh` rather than by a unit test.
