# 4. Solution Strategy

Five decisions carry the goals of §1. Each is recorded with its evidence and
alternatives in [§9](architectural-decisions.md).

1. **The TUI never calls Rex; the wrapper delivers** — the TUI writes the
   message to `REVUE_MSG_FILE` and exits 0, 3, or 1; only the wrapper, after the
   TUI exits, pastes a non-empty message to the origin block and presses Enter
   (ADR 0001). A lost message can therefore never look like a clean send.
2. **The core is pure behind three outbound ports** — `GitPort` returns diff
   text and file lists, `SyntaxPort` returns highlighted spans, `LayoutPort`
   resolves physical-key commands; `src/core/` imports no framework or I/O (ADR
   0002). Every business rule is tested without mocks.
3. **The origin is addressed explicitly and fixed for the tab's life** — agent
   and cwd reads pass the origin `block_id` instead of relying on the server's
   active block, and the wrapper receives the origin in its environment (ADR
   0003).
4. **The tab is shown with a queued client action and a head start** — the glue
   queues `session.select`, which runs only after the action returns, and waits
   0.3 s first so the window-creation event usually wins; Remote Control is
   never required (ADR 0004).
5. **Adapt to Rex's renderer instead of configuring around it** — the scheme
   comes from `defaults`, background-only spans carry explicit foregrounds, Nerd
   icons are assumed under Rex, and plain text uses the scheme's base color (ADR
   0005). There is no color configuration to get wrong.
