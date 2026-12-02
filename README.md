# revue

Interactive code review for [Rex](https://www.superlogical.com/rex): press a hotkey in a tab where a coding agent (opencode / claude / codex) is running, review the git changes in a fast TUI, annotate lines or files, and hand the annotations back to that agent as one message when you close the review.

- Rust TUI (ratatui + crossterm), a fast ported line lexer for syntax highlighting, git2 for diffs.
- Lua glue + a shell wrapper; no daemons.
- Transparent, terminal-friendly colors; adaptive light/dark; optional Nerd Font icons.
- Nested repositories are not swallowed: changes inside ignored sub-repositories are shown too.

## Install

Requires macOS with Rex, and Rust (to build the TUI). From a checkout of this repo:

```sh
./install.sh
rex config check && rex config reload
```

`install.sh` copies the Lua glue and wrapper to `~/.local/share/revue` (override with `REVUE_HOME`), builds the binary into `~/.local/share/revue/bin/revue`, and adds a single `dofile(...)` line to `~/.config/rex/init.lua` (override with `REX_CONFIG`). Re-running refreshes the install.

Without Rust, build or obtain the `revue` binary elsewhere and place it at `~/.local/share/revue/bin/revue`, then run `install.sh` (it skips the build) or add the `dofile` line manually:

```lua
dofile(os.getenv("HOME") .. "/.local/share/revue/lua/revue.lua")
```

The wrapper finds the binary via `REVUE_BIN`, the install `bin/`, a local `target/`, or `PATH`.

## Use

Press `cmd+shift+r` in a tab running a coding agent. A review tab opens on that tab's repository. Annotate, then `q` to send the annotations to the agent (or `ctrl+c` to discard). With no agent in the focused tab, revue errors and opens nothing.

| Key                    | Action                               |
| ---------------------- | ------------------------------------ |
| `↑`/`↓`, `PgUp`/`PgDn` | navigate                             |
| `Tab` / `ctrl-p`       | switch tree / diff pane              |
| `Enter`                | select file / annotate line          |
| `a` / `A`              | annotate line / file                 |
| `d`                    | delete annotation at cursor          |
| `@`                    | annotation list                      |
| `?`                    | key cheat sheet                      |
| `1`/`2`                | changed / all files                  |
| `u`                    | toggle untracked (changed)           |
| `f` / `F`              | only annotated / hide reviewed       |
| `Space`                | mark reviewed; diff pane: next file  |
| `R`                    | refresh snapshot                     |
| `t`                    | hide/show tree                       |
| `<` / `>`              | tree width                           |
| `w`                    | toggle word wrap (on by default)     |
| `q` / `ctrl+c`         | quit and send / quit without sending |

Annotations are delivered as one message: `## path:LINE (+)` headers with the quoted line(s) and your comment; file-level notes as `## path (file-level)`.

## Development

```sh
cargo test          # core + adapters
cargo clippy --all-targets -- -D warnings
cargo fmt --check
./scripts/verify-loop.sh <origin-block>   # live Rex loop check
```

Behavior contract: [docs/spec.md](docs/spec.md). Implementation design: [docs/design.md](docs/design.md).

## License

[MIT](LICENSE).
