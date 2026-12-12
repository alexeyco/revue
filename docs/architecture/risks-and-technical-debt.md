# 11. Risks and Technical Debt

Each entry names what could go wrong, what it would cost, and how it is handled
today.

- **Every Rex mechanic was verified on one preview** — the origin-block
  addressing, the queued select, the Remote Control gating, the chunk source
  format, and the SGR quirk were established live on 0.1.0-preview.25 (API rev
  24). Cost: a newer preview can break any of them silently. Handled by the "do
  not regress" list in §2 and by `scripts/verify-loop.sh` before a release.
- **The focus race is mitigated, not solved** — the queued `session.select` runs
  after the action returns and can lose to the window-creation event; the 0.3 s
  head start only makes it unlikely. Cost: a review tab that opens unfocused.
  Tracked until Rex runs queued selects after pending window events.
- **The origin-to-review registry lives in the glue's memory** — a Rex server
  restart forgets it, so the next hotkey opens a second tab for the same origin
  instead of focusing the first. Cost: duplicate tabs. Accepted.
- **No end-to-end test in CI** — the delivery path through the wrapper and the
  `rex` CLI is verified by hand only. Cost: a regression in the wrapper ships
  unnoticed. Accepted; CI has no Rex server.
- **The pure-core rule is enforced by review** — nothing stops a framework
  import under `src/core/` except a reader. Cost: the testability of the core
  erodes one import at a time. Tracked as a candidate for an import lint.
- **Nested repository discovery walks the whole tree** — thoroughness over
  speed; a huge working tree with many ignored directories slows the first
  snapshot. Cost: a slow open on monorepos. Accepted.
- **Lexer speed is tracked by hand** — the benchmark is not a gate. Cost: a
  slow-down ships unnoticed. Accepted.
- **The cursor-position probe writes to the terminal** — the icon probe emits
  `U+E0B0` and queries the cursor; on an unknown terminal a failed probe falls
  back to Unicode, but the probe itself is visible work at start. Accepted.
