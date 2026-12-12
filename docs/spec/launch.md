# Launch

## Purpose

Open a review of the focused block's repository, bound to that block's agent, in
its own Rex tab. See [glossary](../glossary.md).

## Global Constraints

- macOS only; Rex is a macOS app.
- Local git repositories only; no remote machines, no hg/jj.
- UI copy and documentation in English.

- Global hotkey: `cmd+shift+r` by default, configurable with `opts.key` when
  setting up the plugin.
- Recognized agents: `opencode`, `claude`, `codex`, `pi`.
- The review tab is labeled `revue` and closes itself when the wrapper exits
  (`exit.on_completion = true`).

## Requirements

### Hotkey opens a review

The plugin SHALL open a review tab for the focused block when its configured
hotkey is pressed, defaulting to `cmd+shift+r`.

#### Configured hotkey

- **WHEN** the plugin is set up with `opts.key`
- **THEN** it binds that key instead of the default

#### Agent and repository present

- **WHEN** the hotkey is pressed and the focused block runs an agent and its cwd
  is a git repository
- **THEN** a review tab labeled `revue` opens against that agent and repository,
  focused
- **AND** the snapshot is taken at that moment, even if the agent is still
  working

#### No agent

- **WHEN** the focused block runs no recognized agent
- **THEN** the action errors with `No agent in this tab` and nothing opens

#### Not a repository

- **WHEN** the block's cwd is not a git repository
- **THEN** the action errors with `Not a git repository` and nothing opens

#### No working directory

- **WHEN** the block's cwd cannot be read
- **THEN** the action errors with
  `revue: could not read the tab's working directory` and nothing opens

#### Git cannot run

- **WHEN** `git rev-parse` fails to run in the cwd
- **THEN** the action errors with `Git could not run: …` and nothing opens

#### No focused block

- **WHEN** the hotkey fires with no block focused
- **THEN** the action errors with `revue: no focused block to review` and
  nothing opens

#### Review tab cannot open

- **WHEN** Rex refuses to create the review window
- **THEN** the action errors with `revue: could not open the review tab: …` and
  nothing else happens

### Agent detection targets the origin block

The plugin SHALL detect the agent and read the cwd from the focused block
explicitly, not the server's active block.

#### Detection order

- **WHEN** detecting the agent
- **THEN** the plugin reads `program_status` records and takes the first whose
  app is `opencode`, `claude`, `codex`, or `pi`
- **AND** falls back to the foreground process name when no record matches

### Delivery address is fixed at creation

The plugin SHALL bake the origin into the tab's command environment so focus
changes cannot redirect delivery.

#### Origin baked in

- **WHEN** the review tab is created
- **THEN** `REVUE_ORIGIN_SESSION` and `REVUE_ORIGIN_BLOCK` are set in its
  command and never recomputed from focus

### Reopening focuses the existing review

The plugin SHALL focus an existing review for the same origin instead of opening
another.

#### Same origin

- **WHEN** the hotkey is pressed and a live review for the same origin exists
- **THEN** the plugin shows that tab instead of opening a new one

#### Different origin

- **WHEN** the hotkey is pressed from a different origin
- **THEN** a new review tab opens

#### Server restart

- **WHEN** the Rex server restarted since the review opened
- **THEN** the origin→review registry is forgotten and a new tab opens

### Open failure is surfaced

The plugin SHALL fail fast when the first read fails rather than strand the user
on a broken review.

#### First read fails

- **WHEN** the first read fails at open (git unreadable, diff over the snapshot
  cap)
- **THEN** the TUI exits `1` with one stderr line (`revue: …`), the wrapper
  delivers nothing, and the tab closes
