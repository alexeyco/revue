# 3. Context and Scope

## Business Context

A user working with an agent in Rex presses the hotkey over an agent block; a
review tab opens on the repository's changes; the user writes notes in the tab,
quits, and the notes appear in the agent's block as one message.

```mermaid
flowchart LR
  subgraph business[Business context]
    User([User])
    Agent([Agent block of origin])
    Repo[(Git repositories)]
  end
  subgraph technical[Technical context]
    Rex[Rex app: hotkey, tabs, blocks, renderer]
    RexCLI[rex CLI]
  end
  Plugin[Revue for Rex]
  User -->|presses the hotkey over the agent block| Plugin
  Plugin -->|reads changes, including nested repositories| Repo
  Rex -->|runs the hotkey action and the tab command| Plugin
  Plugin -->|queues session.select, reads the origin block| Rex
  Plugin -->|pastes the message and presses Enter| RexCLI
  RexCLI -->|block.event paste to the origin block| Agent
  Agent -->|receives one message| User
```

| Element          | Responsibility                                                              |
| ---------------- | --------------------------------------------------------------------------- |
| User             | Presses the hotkey, annotates lines in the tab, quits or discards           |
| Agent block      | The agent the user was talking to; receives the delivered message           |
| Git repositories | Provides diff and status snapshots for the root and nested repositories     |
| Rex app          | Runs the hotkey action, shows the tab, renders the TUI, owns the blocks     |
| `rex` CLI        | Carries the paste and the Enter key to the origin block after the TUI exits |

Reading Git status may refresh cached file metadata in the index.

## Technical Context

The glue talks to Rex through its Lua API; the wrapper and the TUI talk to
nothing but files, the terminal, and — after the TUI exits — the `rex` CLI.

```mermaid
flowchart TB
  Hotkey[Hotkey over a block] --> Glue[lua/revue.lua: config action]
  Glue -->|rex.call block.method with the origin block_id| Rex[Rex server]
  Glue -->|rex.client.queue session.select| Rex
  Glue -->|opens a tab running the wrapper, origin in the environment| Wrapper[wrapper/revue-run.sh]
  Defaults[defaults read -g AppleInterfaceStyle] -->|scheme| Wrapper
  Wrapper -->|REVUE_MSG_FILE, --scheme, repository directory| TUI[revue TUI: library and binary]
  TUI -->|git2, vendored libgit2| Repo[(Git repositories)]
  TUI -->|crossterm and ratatui on the tab pty| Pty[Tab terminal]
  TUI -->|macOS TIS layout lookup| TIS[Text Input Services]
  TUI -->|message file and exit code| Wrapper
  Wrapper -->|rex api call block.event, rex send-key enter| CLI[rex CLI]
  CLI -->|paste to the origin block| Rex
```

| Interface                                        | Direction   | Content                                                          |
| ------------------------------------------------ | ----------- | ---------------------------------------------------------------- |
| `opts.key`, `cmd+shift+r`                        | in          | The hotkey the glue binds                                        |
| `rex.call("block.method", …)`                    | out         | Agent and cwd reads addressed to the origin `block_id`           |
| `rex.client.queue`                               | out         | `session.select { session_id, window_id }` to show the tab       |
| Tab command                                      | out         | The wrapper with `REVUE_ORIGIN_SESSION` and `REVUE_ORIGIN_BLOCK` |
| `--scheme light                                  | dark`, repo | in, TUI                                                          | The wrapper's scheme detection and the repository directory |
| `REVUE_MSG_FILE`                                 | out, TUI    | The message file; stdout when the variable is unset              |
| Exit code 0, 3, 1                                | out, TUI    | Send, discard, error                                             |
| `rex api call block.event`, `rex send-key enter` | out         | The paste and Enter to the origin block                          |
| Terminal                                         | in, out     | Key events, CPR cursor probe, the rendered frames                |

## Scope

In scope: the hotkey action and tab lifecycle, delivery, the TUI — file modes,
filters, explorer, diff view, annotations, reviewed marks, statusline, keyboard
and layout handling, syntax highlighting — and packaging.

Out of scope: other agents than the four recognized ones, remote machines, `hg`
or `jj` repositories, persistence of annotations, and a configuration file.
