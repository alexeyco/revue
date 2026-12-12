# 1. Introduction and Goals

Revue for Rex is a plugin for the Rex terminal app: it opens a review tab with a
Rust TUI over the changes of a git repository, lets the user annotate diff
lines, and delivers the annotations as one message to the agent block that was
focused when the plugin was invoked. Three parts make it: a Lua glue action that
binds the hotkey and opens the tab, a shell wrapper that runs inside the tab and
delivers after the TUI exits, and the TUI itself — a library crate with one
binary (`lua/revue.lua`, `wrapper/revue-run.sh`, `src/`). No daemons.

## Goals

- Deliver exactly what was annotated — the message is the annotated lines under
  their headers, in a fixed order, nothing around them.
- Never lose or fake a message — the TUI exits 0 only on quit-and-send, 3 on
  discard, and 1 on any error; a failed message write is a nonzero exit, so the
  wrapper can never mistake a lost message for a clean send.
- Keep the core pure — all business rules live in `src/core/` with no framework
  or I/O imports, so they are tested without mocks.
- Work inside Rex's renderer — colors, icons, focus, and delivery use the
  mechanics Rex actually offers, verified live, not the ones a generic terminal
  would.
- Build and test with one gate — `make check` runs format, lint, the spec check,
  154 unit tests, one of them ignored, and the release build.

## Quality Goals

| Quality                  | Concrete target, measurable                                                                                              | Scenario in §10 |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------ | --------------- |
| Message format is exact  | `format_annotations` and its fence/header protection covered by pure domain tests                                        | Q1              |
| Delivery is all or error | Exit code and `REVUE_MSG_FILE` contract covered by binary tests; the wrapper delivers only on 0 with a non-empty message | Q2              |
| Core stays pure          | No `ratatui`, `crossterm`, `git2`, `std::fs`, or process import under `src/core/`                                        | Q3              |
| Highlighting is fast     | `cargo bench` on the lexer, tracked by hand                                                                              | Q4              |
| The loop works in Rex    | `scripts/verify-loop.sh` delivers a note to a live Rex server                                                            | Q5              |

## Stakeholders

- **Users** — who review a diff in Rex and want the notes to reach their agent.
- **Agents** — the agent blocks of `opencode`, `claude`, `codex`, and `pi` that
  receive the message; the plugin never inspects the agent kind beyond detecting
  one.
- **Rex** — the host app that runs the hotkey, owns tabs and blocks, renders the
  tab, and carries the paste.
- **Maintainers** — who keep the plugin working across Rex previews.
