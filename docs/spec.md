# Revue for Rex — Behavior Specification

This is the behavior contract for the Rex port of the Herdr mod `revue`. It is a port of the Herdr `docs/spec.md`: the behavior is preserved, and every place where Rex forces a change is recorded explicitly in [Rex deltas](#rex-deltas) and inline as a delta note. Nothing is changed "by mouth": if this document and the implementation disagree, the implementation is wrong.

## Purpose

Review git changes an agent made in a Rex tab — or any tracked file on a clean branch — annotate lines or files, and hand the annotations to that tab's agent as one message when the review closes. The review lives in its own Rex tab, running a Rust TUI.

## Engineering principles

- Fanatically seek out high-quality libraries — actively developed and popular — and use them instead of reinventing the wheel. A custom implementation is the last resort, justified in writing.

## Global constraints

- Platform: macOS only (Rex is a macOS app). Delta: the Herdr mod also targeted Windows and Linux.
- Git repositories only, local only. Delta: Herdr's remote-machine reads are out of scope.
- Launch: the global hotkey `cmd+shift+r`, bound in `~/.config/rex/init.lua` by a single `dofile` line loading `lua/revue.lua`.
- Configuration: `~/.config/revue/config.toml`; `filter` ∈ {`unstaged`, `staged`, `all`}, default `unstaged`, applied at open; `scheme` ∈ {`light`, `dark`} used by the wrapper's detection chain.
- Snapshot semantics: the diff and file contents are a snapshot taken at open; `R` re-reads; nothing refreshes live.
- The keymap is Revue's own: arrows-only navigation, no vim letter motions; out-of-scope exclusions stay unbound.
- Annotations are single-line text; re-annotating a line replaces; submitting an emptied editor removes.
- Delivered context: exactly the annotated line(s), taken from the snapshot — no surrounding lines.
- Message ordering: files alphabetical, annotations ascending by line; headers `## path:LINE (TYPE)`, `## path:LINE-END (TYPE)`, `## path (file-level)`; TYPE is `+` or `-`; a context line omits the parentheses entirely (`## path:LINE`).
- Delivery: one message to the agent of the originating block when the review closes, only when annotations exist.
- UI copy and docs in English.

## Rex deltas

Each delta names what the Herdr spec does and what this port does instead.

1. **Host model.** Herdr opens a mod copy bound through a source-resolution chain (shown space → agent picker → live draft → remembered source). Rex opens a plain terminal tab running a shell wrapper; the glue validates the focused block's agent and creates the tab. There is no picker, no draft, no remembered source.
2. **No persistence.** Herdr keeps `revue.draft` and `revue.source` in a shared store; unsent annotations survive close and restore on the next open. This port keeps everything in memory: a failed delivery shows an error and the annotations are lost. There is no draft store and no source memory.
3. **Closing.** Herdr's review closes only through the host; `q`/`Q` are unbound. Here `q` quits the TUI and sends, `ctrl+c` quits without sending, and the tab closes by itself when the wrapper exits (`exit.on_completion = true`). Closing the tab through Rex also ends the review; the wrapper still delivers after the TUI exits.
4. **No agent picker.** Herdr falls back to a picker when several agents or none bind. Here the agent is looked up only in the focused block (`ctx.block_id`); no agent means an error and nothing opens.
5. **Keyboard-only.** Herdr is heavily mouse-based (clicks, drag, hover, clickable keycaps). This port has no mouse support, no hover, and no icon packs: plain Unicode glyphs, tree resizing by keys, footer hints as text.
6. **No backgrounds, ever.** Herdr carries line type by background tint. This port never emits SGR 48; line type is carried by foreground role colors, gutter emphasis, and SGR 7 reverse for the selected line. See [Color scheme](#color-scheme).
7. **Scheme detection.** The task's `rex -C <client> do client.setting.interface.appearance.scheme` probe is dropped: that action is a setter with no getter (calling it without a value cycles the user's scheme), and it requires Remote Control. The chain is macOS `defaults read -g AppleInterfaceStyle` → config `scheme` → `dark`.
8. **Limits are self-imposed.** Herdr's 8 MiB diff cap and 1 MiB file-read cap are host limits; here they are Revue's own, with the same behaviors (error panel, placeholder rows, filter narrowing). Delivery additionally respects the Rex API request cap of 1 MiB: a larger message is a delivery failure.
9. **Sorting.** Herdr orders files with `localeCompare`; this port orders by Unicode code point.
10. **Pane flip.** Herdr needs a `keys.json` `mod:revue` section to deliver `Tab`. The TUI owns its keyboard: both `Tab` and `ctrl-p` flip the active pane.
11. **Reopening.** Herdr opens another copy sharing the draft. Here the hotkey focuses the existing review tab when it was opened for the same originating block; a different origin opens a new tab. The origin→review registry lives in the Lua glue's memory; a server restart forgets it.
12. **Pixels to cells.** Herdr's tree is 280px wide (160–480px). Here it is 30 columns, resizable 16–60 with `<` and `>` (2 columns per press).
13. **Error surface.** A failed launch raises `error("…")` from the Rex action; M0 verified the message is shown to the user on the hotkey path, so no fallback is needed. Inside the TUI the error panel ports as-is.
14. **Delivery transport.** Herdr calls `hc send` within the host's short close deadline. Here the wrapper, running after the TUI exits, re-checks the agent, pastes via `rex api call block.event` (`{"type":"paste","payload":{"text":…}}`) and presses Enter with `rex send-key`. There is no host deadline; the tab closes when the wrapper finishes.
15. **Syntax highlighting.** Herdr ships its own lexer with language families and a generic fallback. This port uses `syntect` with a custom scope→role theme; unknown file types render unhighlighted instead of through a generic lexer.
16. **Distribution.** Herdr is a copied JS mod with no binary. This port ships a Rust binary the wrapper downloads itself from GitHub Releases, pinned to a version constant in the wrapper (see [Binary distribution](#binary-distribution)); there is no brew tap.

## Requirements

### Launch

The plugin SHALL open the review of the focused block's repository, bound to that block's agent, in its own Rex tab labeled `revue`.

Resolution order: the focused block (`ctx.block_id`) → its agent, detected via `com.superlogical.terminal.program_status` (the first record whose `app` ∈ {`opencode`, `claude`, `codex`}), falling back to `com.superlogical.terminal.process` (foreground process name) → the repository at that block's live cwd (`terminal.process` → `cwd`). The new tab's command is `sh -c` running the wrapper with the origin baked in as environment (`REVUE_ORIGIN_SESSION`, `REVUE_ORIGIN_BLOCK`); the delivery address is fixed at creation and never recomputed from focus. The wrapper finds `rex` on PATH (Rex injects it into every terminal it opens) and falls back to the app-bundled binary.

WHEN the hotkey is pressed while the focused block runs an agent and its cwd is a git repository, THEN a review tab opens against that agent/repo with the configured filter, focused, and the snapshot is taken at that moment even if the agent is still working.

WHEN the focused block has no agent, THEN the action errors with `No agent in this tab` and nothing opens.

WHEN the cwd is not a git repository, THEN the action errors with `Not a git repository` and nothing opens.

WHEN a review tab is already open for the same originating block, THEN the hotkey focuses it instead of opening another.

WHEN the first read fails at open (git unreadable, diff over the 8 MiB cap), THEN the TUI shows the error panel naming the failure with Retry (`Enter`); it never strands the person on "Loading…".

### Filter modes

The TUI SHALL switch `changed` (working tree vs HEAD — staged and unstaged together — plus untracked) and `all` (every tracked file) with `1`/`2` without reopening. A mode switch re-reads the snapshot only when the value actually changed. (Delta: Herdr's separate `unstaged`/`staged` modes collapse into one `changed` mode — a reviewer wants all changes, not the git staging split.)

WHEN `all` is selected on a clean branch, THEN the tree shows every tracked file and any file or line can be annotated; file contents are read lazily on select and rendered as context.

WHEN the mode is `changed`, THEN untracked files are in the tree by default and `u` hides/shows them (re-reading the snapshot); in `all`, `u` does nothing.

WHEN `f` is pressed, THEN the tree toggles between all files of the mode and only files with annotations (no re-read).

### File tree

The TUI SHALL show a hierarchical directory tree with collapsible folders, not a flat sidebar. Directories sort first, then files, each alphabetically. A folder leads with its chevron slot; a file leads with its icon in that same column.

WHEN the mode is `changed`, THEN the tree shows only changed files grouped by directory, with the paths to changed files expanded on open.

WHEN `Enter` is pressed on a folder, THEN it collapses/expands; `t` hides/shows the whole tree.

WHEN the cursor moves onto a file, THEN that file is shown at once, no `Enter`; moving onto a folder leaves the shown file unchanged; whenever the shown file is visible in the tree, the tree cursor rests on it.

WHEN `<` or `>` is pressed, THEN the tree width changes by 2 columns, clamped to 16–60, starting at 30; the diff takes the rest. Delta: replaces Herdr's divider drag.

The repository path is the tree's root row: muted, home-relative (`/Users/x/…` → `~/…`). The branch reads in the info popup.

### Pane focus and layout

`ctrl-p` or `Tab` flips the active pane tree↔diff and reveals its cursor. The tree cursor is legible when the diff holds focus (dim) and bright when the tree holds focus; the focused pane's border uses the accent color, the unfocused pane's border the muted role. Delta: no mouse clicks, no outlined surfaces — borders and brightness only, never backgrounds.

### Diff view

The TUI SHALL render the selected file with full-file context and syntax highlighting via `syntect` (Sublime Text syntax definitions, ~200 languages out of the box). Scopes map to the ANSI roles through a custom theme; a file with no matching syntax definition renders unhighlighted. Highlighting is skipped for files over 5000 lines. Delta: Herdr used its own lexer with a generic fallback; this port uses a maintained library and drops the generic fallback (see [Engineering principles](#engineering-principles)).

Line type (`+`, `-`, context) is carried by foreground role color: added green, removed red, context the default foreground; syntax runs override. Delta: Herdr uses background tints; this port never emits SGR 48. Two narrow line-number gutters (old and new, blank on the side a line does not exist); the changed side's numbers are colored, the other side dim. A comment lane marks annotated lines with the comment glyph. No `+`/`-` glyphs and no `@@` hunk headers are drawn.

The selected line uses SGR 7 reverse. Horizontal scroll moves ±8 characters, clamped to the longest line; either scroll direction moves focus into the diff pane. Wrap is greedy word wrap; the wrap column subtracts exactly the lanes the row renders, so a wrapped row's last line is never clipped.

A comment reads only on the side it names: a `+` note on new line N does not also appear after old line N. Inline comment rows sit directly after the annotated line or the range's last line. Inserting/removing a comment row keeps the cursor on the line it named.

View toggles: `v` collapsed mode (new file with changed lines tinted), `C` compact context (changed lines ±5 rows within each hunk), `w` line wrap, `L` line numbers, `.` folds/unfolds the hunk under cursor to a `⋯ N lines` placeholder that keeps its comments visible.

Special rows: an unreadable file stays in the tree with a placeholder row (`Could not read this file — it may be larger than the 1 MiB read limit`); binary files show `Binary file — its changes are not shown as text`; mode-only changes show `File mode changed — no textual diff`.

Empty states: the diff says `No changes in this mode`; the tree says `No files`. When every file is reviewed and `F` hides them all, the tree stays empty and the diff shows a faint centered prompt to send the comments (`Press q`).

### Line annotation

The TUI SHALL attach a single-line annotation to any diff line — added, deleted, or context.

WHEN `a` or `Enter` is pressed on a diff line and the editor is submitted, THEN the annotation is stored for file+line+type and the comment glyph appears; the editor row sits directly under the commented line; `-` rows annotate the old-side number, others the new-side number.

WHEN `Esc` is pressed in the editor, THEN it cancels without storing and never closes the review; reopening on an annotated line starts prefilled; submitting an emptied editor deletes the annotation; a file switch (tree move, filter mode change, untracked toggle) cancels an open editor instead of stranding it off-screen.

WHEN the annotation text contains the whole word "hunk" (case-insensitive), THEN the annotation covers the line's whole hunk range on its side and the header uses `LINE-END`.

### File annotation

`A` stores a file-level annotation, delivered as `## path (file-level)`; the editor opens at the top of the diff window and the saved note reads there with a `file` badge.

### Annotation management

WHEN `@` is pressed and annotations exist, THEN a popup lists every annotation; `↑`/`↓` chooses, `Enter` jumps and reveals the line; the list shows at most twelve rows and scrolls inside beyond that; `Esc` closes it. With no annotations, `@` does nothing.

`}` / `{` jump to the next/previous annotation across files, clamped at the ends, only with no popup open. `d` on an annotated line removes it; rows rebuild immediately on save/delete, no reselect needed. Tree rows of annotated files show the comment glyph and count in accent.

### Reviewed marking

`Space` marks a file reviewed; the reviewed name reads dimmed and struck through in the tree. While the unreviewed filter is on, marking removes the file from the tree at once. With the diff pane active, `Space` also advances to the next visible file — even when the mark just hid the current one — revealed from its top. Reviewed marks live in memory only and end with the review. Delta: no draft persistence.

### Info

`i` opens a popup with the mode, repository, branch, active filters, and counts (files, annotations, reviewed); `Enter` or `Esc` closes it.

### Reload

`R` re-reads the snapshot, keeping annotations and reviewed marks; the previous snapshot stays on screen with a quiet "refreshing…" indicator; only the first open shows full Loading. Refresh with annotations happens at once, no confirmation.

WHEN a reload fails (git unreadable, diff over the cap), THEN the previous data stays, the error panel offers Retry (`Enter`), and closing the review still delivers annotations from the kept data; the panel owns the keyboard but still answers `1`/`2` and `u`.

WHEN an annotated file left the snapshot, THEN a warning names the files; annotations are kept but can no longer quote lines (an empty context slice delivers header + text only).

WHEN a file is unreadable (missing or over the 1 MiB read limit), THEN it stays in the tree with a placeholder row and a warning names the count.

### Hiding reviewed

`F` hides reviewed files; `F` again brings them back. No re-read.

### Key hints

The footer shows a single key hint `? help` (delta: no clickable keycaps, no full hint row); while editing it shows Enter/Esc, and on error the red "R retry". `?` opens a cheat-sheet popup with every key (Esc closes). The right side carries the file/reviewed/annotation counts. Toggle states (`F`/`f`/`w`) show as Nerd icons, gray when off and colored + bold when on. The footer never teaches an unbound key.

### Leaving the review

WHEN `q` is pressed, THEN the TUI exits with a send intent: the wrapper delivers the annotations (if any) and the tab closes. WHEN `ctrl+c` is pressed, THEN the TUI exits without sending and the tab closes. WHEN the TUI exits with a nonzero code (crash), THEN the wrapper delivers nothing, reports an error, and the tab closes.

`Esc` closes popups (nothing discarded or reloaded); with an inline editor it cancels only the edit; at the top level it is inert. While a popup or the error panel is on screen, no key escapes the TUI.

Delta: Herdr forbids any internal close; here `q`/`ctrl+c` are the deliberate exit keys, and there is no separate send or discard key beyond them.

### Delivery on close

The wrapper SHALL deliver all annotations to the originating block's agent after the TUI exits with a send intent, only when annotations exist; nothing to send → the pass simply ends.

Before pasting, the wrapper re-checks the originating block: it must be alive and still run an agent (the same detection as at launch). Delta: Herdr checks agent liveness against its registry; a paste into a bare shell would execute the text as a command, so a missing agent is a failure, never a paste.

WHEN delivery succeeds, THEN one message in the format below is pasted (`block.event` paste) and Enter is pressed (`rex send-key enter`); the message is sent without further user action.

WHEN delivery fails (origin closed, agent gone, API error, message over the 1 MiB request cap), THEN the wrapper reports an error and the annotations are lost. Delta: Herdr keeps the draft for the next open; this port has no persistence.

### Comment message format

Entries are ordered: files alphabetical (Unicode code point), within a file ascending by line, file-level (line 0) first. Entries join with `\n\n`, parts within an entry with `\n`. No preamble or postamble.

A line entry: `## path:LINE (TYPE)` (or `## path:LINE-END (TYPE)` for a range; context omits the parentheses: `## path:LINE`), then a fenced code block with exactly the annotated line(s) from the snapshot, then the annotation text. `-` entries quote the old content, everything else the new content. Lines are 1-based; an empty slice emits no block at all (header + text only).

The fence language matches the file's extension: lowercased basename; `dockerfile` → `dockerfile`; `makefile`/`gnumakefile` → `makefile`; else the last extension if it is in the set {js, jsx, ts, tsx, mjs, cjs, json, md, markdown, css, scss, html, xml, py, go, rs, rb, php, java, kt, swift, c, h, cpp, hpp, cs, sh, bash, zsh, fish, ps1, sql, yaml, yml, toml, ini, lua, vim, el, clj, ex, exs, erl, hs, ml, dart, r, jl, scala, groovy, tf, hcl, dockerfile, makefile}; unknown → a plain block.

The context fence is longer than any backtick run that starts a quoted line: scan each quoted line for up to 3 leading spaces then backticks; the fence length is `max(3, longest run + 1)`. Body lines of the annotation that look like headers (`## `) or fences (` ``` `) with up to 3 leading spaces carry one leading space.

A file-level entry: `## path (file-level)` then the text, no code block.

Canonical example:

````text
## src/app.js:2 (+)
```js
const b = 3;
```
Rename this
````

### Configuration

`~/.config/revue/config.toml` is read at open. Keys: `filter` (enum above, default `unstaged`), `scheme` (`light`|`dark`, used only as the detection fallback). Explicit color overrides exist only as a user option (flags/config), never by default. Unknown keys are reported as a warning, not a failure.

### Color scheme

The scheme is strictly adaptive; the default background belongs to the user and is never written (no SGR 48, ever).

Layer 1 — ANSI-16 role mapping, fully viable on its own: added = green, removed = red, accent = cyan, muted = dim, selected line = SGR 7 reverse; syntax roles (applied by the `syntect` scope→role theme): keyword = magenta, key = blue, string = green, comment = dim, number = yellow.

Layer 2 — best-effort OSC 10/11 probing (kitty's OSC 996 too) with a total timeout ≤200ms; on timeout or refusal, silently fall back to layer 1. Truecolor tones are derived by blending the probed fg/bg, not taken from a palette file. Fact: the Rex terminal does not respond to OSC 10/11/996 queries (verified on app 0.1.0-preview.38), so layer 1 is the working path inside Rex.

The wrapper detects the scheme: `defaults read -g AppleInterfaceStyle` returns `Dark` → dark; the key exists with another value → light; the read fails or the key is absent → config `scheme`; no config → dark. The result is passed to the TUI as `--scheme light|dark`, which overrides detection. Delta: no Rex API query — see [Rex deltas](#rex-deltas) item 7.

## Binary distribution

The wrapper SHALL provide the TUI binary itself; the user installs no package manager formula.

- The version is a constant in the wrapper (`REVUE_VERSION`), updated by the maintainer with each release. There is no version key in the config.
- The binary is cached at `~/.local/share/revue/bin/<version>/revue`. When the cached binary exists, it runs; no network request happens at launch.
- When it is missing, the wrapper downloads `https://github.com/alexeyco/revue/releases/download/v<version>/revue-<version>-<target>.tar.gz` with `curl` over https, where `<target>` is `aarch64-apple-darwin` or `x86_64-apple-darwin` by `uname -m`, verifies the archive against the release's `.sha256` asset, and extracts it into the cache. A failed download or checksum mismatch is an error: nothing runs, the tab closes.
- `REVUE_BIN` (environment) points at a local binary and skips the download entirely — the development path (`cargo build`).
- Alternatives documented in INSTALL.md: `cargo install` and building from source. There is no brew tap. Delta: Herdr needed no binary; see [Rex deltas](#rex-deltas) item 16.

## Keymap

| Key             | Action                                                                                      |
| --------------- | ------------------------------------------------------------------------------------------- |
| `↓`/`↑`         | down/up (tree: moving onto a file selects it; diff: line rows only, comments/folds skipped) |
| `PgDn`/`PgUp`   | page down/up                                                                                |
| `Home`/`End`    | first/last                                                                                  |
| `←`/`→`         | horizontal scroll ±8, moves focus into diff                                                 |
| `]`/`[`         | next/previous hunk                                                                          |
| `ctrl-p`, `Tab` | flip pane tree↔diff                                                                         |
| `<`/`>`         | tree width ∓2 columns (16–60)                                                               |
| `a`             | annotate line (editor under cursor)                                                         |
| `A`             | annotate file (editor at top)                                                               |
| `@`             | annotation list popup                                                                       |
| `?`             | cheat-sheet popup (Esc closes)                                                              |
| `}`/`{`         | next/previous annotation across files                                                       |
| `d`             | delete annotation at cursor                                                                 |
| `v`             | collapsed view                                                                              |
| `C`             | compact context                                                                             |
| `w`             | line wrap                                                                                   |
| `t`             | hide/show tree                                                                              |
| `L`             | line numbers                                                                                |
| `.`             | fold/unfold hunk under cursor                                                               |
| `Space`         | mark reviewed (diff pane: also advance to next visible file)                                |
| `f`             | annotated-only filter                                                                       |
| `u`             | untracked toggle (unstaged only)                                                            |
| `F`             | hide reviewed                                                                               |
| `1`/`2`         | changed/all                                                                                 |
| `i`             | info popup                                                                                  |
| `R`             | reload snapshot                                                                             |
| `q`             | quit and send                                                                               |
| `ctrl+c`        | quit without sending                                                                        |
| `Enter`         | contextual: folder toggle / annotate / jump / submit / retry                                |
| `Esc`           | contextual: close popup / cancel edit; inert at top level                                   |

Explicitly unbound: vim motions, `O`, side-by-side and every other out-of-scope feature.

## Out of scope

Ref comparison (`base..against`), side-by-side diff (unified with full context is the only view), stdin input, file compare, annotations round-trip, `--description`, hg and jj repositories, themes, editor integration, search, blame, word-diff, flush-without-quit, review history.

Rex-port exclusions (delta): mouse support of any kind, draft persistence, source memory, agent picker, remote machines, icon packs and nerd-font glyphs, brew tap, Windows/Linux.
