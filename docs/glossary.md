# Glossary

Terms used across the revue documentation.

- **Added / removed line** — a changed line; carried by a green / red tint,
  never by `+`/`-` signs.
- **Agent** — a coding CLI running in a Rex block: `opencode`, `claude`,
  `codex`, or `pi`.
- **All mode** — the file view showing every tracked file as full context, for
  reading and annotating unchanged code.
- **Annotation (note)** — a comment attached to a diff line or a whole file,
  delivered to the agent on close; may span lines.
- **Card** — the note's visual block under the annotated line (or at the top of
  the diff for a file note): an accent strip over the gutter columns, a soft
  wash over the rest.
- **Changed mode** — the default file view: every change against HEAD (staged
  and unstaged together) plus untracked files.
- **Diff pane** — the right pane showing the selected file's content.
- **Explorer (tree)** — the left pane listing files hierarchically.
- **Glue** — the Lua script (`lua/revue.lua`) that validates the agent and opens
  the review tab.
- **Gutter** — the left columns of the diff pane holding the line number.
- **Hunk** — a contiguous run of changes in a diff; an annotation containing the
  word "hunk" expands to its range.
- **Origin** — the Rex block the review was opened from; the delivery target,
  fixed for the tab's lifetime.
- **Review** — one open review tab: a snapshot plus its annotations and reviewed
  marks, all in memory.
- **Reviewed** — a file marked done with `Space`; dimmed in the tree, optionally
  hidden.
- **Scheme** — the terminal appearance, `light` or `dark`, detected by the
  wrapper.
- **Snapshot** — the diff and file contents captured at open (or on `R`); never
  refreshed live.
- **Statusline** — the bottom bar: mode, toggle indicators, help hint, counts.
- **TUI** — the Rust terminal interface (ratatui + crossterm) running inside the
  review tab.
- **Unchanged line** — a line a diff shows without change; rendered
  transparently.
- **Wrapper** — the shell script (`wrapper/revue-run.sh`) that runs the TUI and
  delivers its message after exit.
