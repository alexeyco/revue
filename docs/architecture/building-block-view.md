# 5. Building Block View

## Level 1: Container

Three artifacts ship together: the Lua glue, the wrapper, and the binary built
from the library crate. Only the wrapper and the glue talk to Rex.

```mermaid
flowchart TB
  Glue["lua/revue.lua (config action)"] -->|rex Lua API| Rex[Rex]
  Glue -->|opens the tab with the wrapper command| Wrapper["wrapper/revue-run.sh"]
  Wrapper -->|scheme, REVUE_MSG_FILE, exit code contract| TUI["revue (binary over the library)"]
  Wrapper -->|rex CLI: paste and Enter after exit 0| Rex
  TUI --> Git[(git repositories through vendored libgit2)]
```

| Container              | Technology                     | Responsibility                                                      |
| ---------------------- | ------------------------------ | ------------------------------------------------------------------- |
| `lua/revue.lua`        | Lua, Rex config API            | Bind the hotkey, detect the agent, open or focus the review tab     |
| `wrapper/revue-run.sh` | POSIX sh                       | Run the TUI with the scheme and the message file; deliver on exit 0 |
| `revue`                | Rust, ratatui, crossterm, git2 | The review TUI; library plus composition root                       |

## Level 2: Components

```mermaid
flowchart TB
  main["main: composition root, CLI, message write"] --> Session["application: review session"]
  main --> Tui["terminal adapter: event loop and drawing"]
  Tui -->|use cases| Session
  Session --> Domain["domain: annotations, diff, message, tree, filter, filetype, icons, syntax roles"]
  Session -->|GitPort| Git["adapters/git.rs: git2"]
  Session -->|SyntaxPort| Syntax["adapters/syntax: lexer and keywords"]
  Tui -->|LayoutPort| Layout["adapters/layout.rs: macOS TIS"]
  Tui -->|icon set| Icons["adapters/icons.rs: detection and probe"]
```

| Layer                    | Files under `src/`                                                             | Responsibility                                                                                                                                             |
| ------------------------ | ------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Composition              | `main.rs`, `lib.rs`                                                            | clap CLI (`--scheme`, repository directory), adapter wiring, message file write, exit codes; the library target shared by tests and benchmarks             |
| Domain                   | `core/domain/*`                                                                | `Annotation` and `AnnotationStore`, diff parsing and hunk ranges, `Lang` mapping, icon tables, `format_annotations`, syntax roles, file tree, filter modes |
| Application              | `core/application/session.rs`, `ports.rs`, `core/error.rs`                     | Use cases over the domain through ports; typed errors on `thiserror`                                                                                       |
| Git adapter              | `adapters/git.rs`                                                              | Snapshot reads through git2, nested repository discovery, root-relative paths                                                                              |
| Syntax adapter           | `adapters/syntax/*`                                                            | Size guard, lexer state, keyword tables per language                                                                                                       |
| Layout adapter           | `adapters/layout.rs`                                                           | `UCKeyTranslate` over the active layout, cached per layout                                                                                                 |
| Icon adapter             | `adapters/icons.rs`                                                            | `has-nerd-font` cascade and the cursor-position probe                                                                                                      |
| Terminal adapter         | `adapters/terminal/*`                                                          | Event loop, key dispatch, explorer, diff rows and cache, editor, statusline, popups, palette, wrap                                                         |
| Pure helpers in adapters | `adapters/terminal/wrap.rs`, `diff.rs` row builder, `adapters/syntax/lexer.rs` | Rendering helpers kept pure so they test without a terminal                                                                                                |

### Interfaces Between Components

- **`GitPort`** — `root`, `changed_diff`, `tracked_files`, `untracked`,
  `read_file`: plain text and lists, so the diff is parsed in the core.
- **`SyntaxPort`** — `highlight(path, lines)` returning role spans per line.
- **`LayoutPort`** — `command_char(typed)`: the US-layout command character on
  the same physical key, or none.
- **Inbound adapter** — the terminal maps crossterm events to session use cases
  and draws session state; it holds no business rules.
- **Errors** — `core::error::Error` crosses the ports; the session keeps the
  last one for the statusline; the binary renders one line with `anyhow`.

### Owned Data

The plugin owns no persistent data. Annotations and reviewed marks live in the
session; the message exists only in the wrapper's temporary file between the
TUI's exit and the paste.
