# 6. Runtime View

Three scenarios cover the paths through the plugin. Messages and mechanics are
quoted as the code and the Lua glue use them.

## From the Hotkey to the Review Tab

```mermaid
sequenceDiagram
  autonumber
  participant user
  participant glue as Lua glue
  participant rex as Rex server
  participant wrapper as wrapper in the tab
  participant tui as revue TUI
  user ->> glue: hotkey over a block
  glue ->> rex: block.method on the origin block_id: detect agent, read cwd
  alt no agent or not a repository
    glue -->> user: error toast, no tab
  else a review for this origin is open
    glue ->> rex: queue session.select on its window
  else open a new tab
    glue ->> rex: create the review window with the wrapper command, origin in the env
    glue ->> glue: wait 0.3 s
    glue ->> rex: queue session.select on the new window
    rex ->> wrapper: start in the tab
    wrapper ->> wrapper: read the scheme, create the message file
    wrapper ->> tui: run with --scheme and REVUE_MSG_FILE
  end
```

The queued select runs only after the action returns; the head start is a
mitigation of that race, not a guarantee.

## A Review Session

```mermaid
sequenceDiagram
  autonumber
  participant tui as terminal adapter
  participant session
  participant git as GitPort
  participant file as REVUE_MSG_FILE
  tui ->> session: open snapshot, repository directory
  session ->> git: changed_diff, untracked, tracked_files, read_file
  git -->> session: text and lists, root-relative paths
  session -->> tui: tree, diff, gutter widths
  loop keys
    tui ->> session: navigate, annotate, delete, filter, mark reviewed, switch mode, refresh
    session -->> tui: visible files, annotations, status, or an error for the statusline
  end
  alt quit-and-send
    tui ->> session: format delivery
    tui ->> file: write the message
    tui -->> tui: exit 0
  else ctrl+c
    tui -->> tui: exit 3, nothing written
  else failed first read or crash
    tui -->> tui: one stderr line, exit 1
  end
```

A failed re-read keeps the previous snapshot and shows the error in the
statusline; only a failed first read aborts the launch.

## Delivery After the TUI Exits

```mermaid
sequenceDiagram
  autonumber
  participant wrapper
  participant rex as rex CLI
  participant agent as origin block
  wrapper ->> wrapper: read the TUI exit code and the message file
  alt exit 0 and the message is non-empty
    wrapper ->> rex: api call block.event paste to REVUE_ORIGIN_BLOCK
    wrapper ->> rex: send-key enter to REVUE_ORIGIN_BLOCK
    rex ->> agent: the pasted annotations
    wrapper -->> wrapper: remove the message file, exit 0
  else any other case
    wrapper -->> wrapper: deliver nothing
  end
  wrapper -->> wrapper: the tab closes on wrapper exit
```

The tab closes itself because the glue creates it with
`exit.on_completion = true`.
