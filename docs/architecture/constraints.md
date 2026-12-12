# 2. Constraints

## Technical Constraints

- **macOS only** — hard; Rex is a macOS app, the layout port calls the macOS
  Text Input Services, and the scheme is read with `defaults`. CI runs its build
  and test jobs on `macos-latest` only.
- **Rex 0.1.0-preview.25, API rev 24** — hard; every Rex mechanic below was
  established by live testing on that version and is marked "do not regress". A
  newer preview can change any of them.
- **Agent detection must address the origin block explicitly** — hard; a
  `block.call` with an auto-filled `block_id` reads the server's active block,
  not the app-focused one, and fails with "No agent in this tab" whenever the
  two differ.
- **The displayed tab follows client actions, not server focus** — hard;
  `session.select` queued through `rex.client.queue` is the only way to show a
  tab, and queued actions run only after the Lua `run` returns, which races the
  window-creation event.
- **Remote Control stays off** — hard; CLI-originated actions are refused with
  403 while it is off, so the plugin may not depend on `rex do` or
  `client.perform`.
- **A config reload changes the Lua chunk source** — hard; the source string
  loses its `@` prefix, so path resolution strips it and never drops the leading
  slash.
- **Rex drops a truecolor background in an SGR that also resets the foreground**
  — hard; background-only spans carry an explicit foreground and plain text uses
  the scheme's base color instead of `Reset`.
- **Rex does not answer OSC queries** — hard; the light or dark scheme comes
  from `defaults read -g AppleInterfaceStyle` in the wrapper, passed as
  `--scheme`.
- **Rex bundles Symbols Nerd Font** — hard; with `TERM_PROGRAM=rex` the TUI uses
  Nerd icons without probing; elsewhere the `has-nerd-font` cascade and a
  cursor-position probe decide.
- **TIS is queried on the main thread only** — hard; the event loop resolves
  physical-key commands, and without layout data keys pass through unchanged.
- **libgit2 is vendored** — hard; `git2` builds its own libgit2, so the binary
  needs no system git and reads nested repositories through the filesystem.
- **Snapshot caps** — hard; a diff of 8 387 584 bytes or more fails the read, a
  file over 1 MiB reads as empty, and files over 5000 lines render unhighlighted
  (the exact values are in the [specification](../spec/index.md)).

## Organizational Constraints

- **No configuration file** — the hotkey is the only option, given as `opts.key`
  when the plugin is set up; there are no color overrides.
- **No daemons, no persistence** — annotations and reviewed marks live in memory
  and end with the review.
- **UI copy and documentation in English**, Markdown formatted by Prettier at 80
  columns (CONTRIBUTING.md).
- **Releases carry no version logic** — `.github/workflows/release.yml` builds
  `aarch64` and `x86_64` macOS binaries on a `v*` tag and publishes
  `revue-<version>-<target>.tar.gz` with a `.sha256`; the workflow never picks a
  version.
