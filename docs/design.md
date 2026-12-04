# Revue for Rex — Implementation Design

How the plugin is built on Rex, and the verified mechanics that must not regress. The behavior contract (what the plugin does) lives in [spec/](spec/README.md); this file records how it is achieved.

Architecture: Lua glue (`lua/revue.lua`, loaded directly or through Amber) binds `opts.key` or `cmd+shift+r` by default, validates the agent and opens a tab; the tab runs a shell wrapper (`wrapper/revue-run.sh`) which, after the TUI exits, delivers the annotations back to the originating block via the `rex` CLI. The TUI is Rust (ratatui + crossterm, git2, a fast line lexer). No daemons.

## Verified Rex mechanics

Established by live testing on Rex 0.1.0-preview.25 (API rev 24). Do not regress them.

- **Agent detection targets the origin block explicitly.** `rex.block.call(creator, method, args)` auto-fills `block_id` from the server's active block, which can differ from the app-focused block the hotkey applies to. Detection and cwd reads therefore use `rex.call("block.method", { session_id, block_id = ctx.block_id, method, args })` so they always read the origin block. Using the auto-filled block made detection fail with "No agent in this tab" whenever the server's active window was not the agent's.
- **The app's displayed tab follows client actions, not server focus.** `new_window` with `focus = true` and `session.focus_block` change the server's active window but do not switch the tab the app shows. To show a tab, queue the client action `session.select { session_id, window_id }` via `rex.client.queue`. Re-verified live on a preview.38 app: `rex window focus` on the review window moved the server's active window and left the app's displayed tab alone.
- **Remote Control is NOT required.** RC gates actions from the CLI only; `rex.client.queue` from a hotkey-triggered config action runs without it (customize/actions.md: "The app also only accepts actions from the CLI when Remote Control is turned on"). The plugin must not require RC. Verified live: `client.perform` and `rex do` (even with `--origin key` or `-C <app>`) are all refused with 403 while RC is off — the app-queued action from a hotkey is the only ungated way to switch its displayed tab.
- **Queued client actions run only after `run` returns.** `rex.client.queue` from an action defers to after the Lua `run` returns (in a script it runs immediately, and is RC-gated there); the deferred select can race the app's window-creation event and leave the tab unfocused, which is why the glue gives the event a head start (see the focus lifecycle). Config actions have no `rex.sleep`, so the glue waits on a sleeping `rex.exec` subprocess.
- **A config reload changes the Lua chunk source.** At server boot, `debug.getinfo(1, "S").source` for a dofile'd file is `"@/abs/path.lua"`; after `rex config reload` it is `"/abs/path.lua"` without the `@`. Path resolution must strip the `@` prefix when present and never `sub(2)` the leading slash — otherwise the wrapper path turns relative and the review tab dies with "No such file or directory". Verified live on generation 12+.

## Focus lifecycle

- **Open:** the glue queues `session.select` on the new review window so the app shows and focuses it. The queue fires only after `run` returns, racing the app's window-creation event; the glue waits `FOCUS_HEAD_START` (0.3s) first — a mitigation, not a guarantee, until Rex runs queued selects after the pending window events. The wrapper also sets the terminal title to `revue`, which the app shows for the focused tab.
- **Focus existing:** if a review for the same origin is already open, the glue queues `session.select` on its window instead of opening another — no head start: the window is long since known to the app. The origin→review registry lives in the glue's memory (a server restart forgets it).
- **Close:** the review tab closes itself when the wrapper exits (`exit.on_completion = true`).

## Delivery address

The origin is baked into the tab's command environment at creation (`REVUE_ORIGIN_SESSION`, `REVUE_ORIGIN_BLOCK`); the delivery address is fixed for the tab's lifetime, so focus changes cannot collide. The wrapper finds `rex` on PATH (Rex injects it into every terminal it opens) and falls back to the app-bundled binary.

## UX/UI refinements

Decisions from the UX/UI walkthrough, implemented on top of the M1 skeleton.

- **Nerd fonts, adaptive.** The TUI detects whether the terminal's font renders Nerd Font glyphs and uses the full icon set when it does, plain Unicode otherwise (never tofu). Detection uses the `has-nerd-font` crate (env `NERD_FONT`, terminals with bundled nerd fonts, terminal-config font matching) plus a cursor-position probe for terminals it does not recognize: write `U+E0B0`, query the cursor position (CPR), and treat a one-cell advance as support. Any probe failure or unknown terminal falls back to Unicode. Rex is short-circuited to Nerd (`TERM_PROGRAM=rex`): it bundles Symbols Nerd Font in its renderer, so nerd glyphs always render there regardless of the user's font, and it never reaches the probe. Icons ship as two sets (nerd / unicode fallback): file-type icons, folder, comment, reviewed, mode, the wrap / annotated / hide-reviewed indicators, and the cursor arrow.
- **Borderless, transparent.** No pane borders, no divider between explorer and diff, and no pane header rows — content starts at the top of each pane (the branch/folder and the diff file name are not shown above the panes). The explorer pane is fully transparent (its cursor is a selection strip tapering into an arrow head); the diff pane writes only the line/gutter tints described below, and its cursor is a full-row context-dependent backing (neutral on context, a deeper green on added, a deeper red on removed). The branch name is not shown anywhere.
- **Hierarchical explorer.** The directory hierarchy is shown with plain indentation (no connector lines, no root row), directories before files, each alphabetical. Directories are always expanded and neither selectable nor collapsible; the cursor navigates only files, in visual top-to-bottom order. Directories render in one uniform color; file icons are colored by type. The cursor is a selection strip tapering into an arrow head (bright when focused, dim otherwise). Reviewed files show a check icon and are dimmed. `Space` toggles the reviewed mark: marking advances to the next visible file from its top in either pane (even when the mark hid the current one); unmarking keeps the file selected. The tree scrolls like the diff pane — the selected row stays centered in view, so the cursor never walks off-screen in long listings.
- **Statusline (bottom, transparent, split over the two panes).** No background plate; a thin horizontal rule (`─`, gray) separates it from the panes above. Explorer segment: the file-mode label (`Changed` / `All`, own foreground color + icon) pinned left, `? help` pinned right. Diff segment: the toggle indicators as Nerd icons — `F` hide-reviewed (green), `f` annotated-only (note color), `w` wrap (cyan), gray when off and their own color + bold when on — aligned under the first code column (past the gutter, followed by the error or editor state when active), counts (files / reviewed / annotations) pinned right; with the tree hidden the statusline merges into one segment (mode, indicators, state or `? help`, counts). `?` opens a cheat-sheet popup listing every key grouped into sections (bold headers, dimmed keys, plain descriptions, no color coding; Esc or `?` closes).

## Hexagonal architecture (Rust TUI)

Dependency direction is always inward: adapters -> application -> domain; the domain depends on nothing external. `core/` is pure — no `ratatui`, `crossterm`, `git2`, `std::fs`, or process imports. Rendering and all I/O live in adapters. The rule: pure logic in `core/`, rendering separately.

```text
src/
  lib.rs                 # library target: binary, tests, and benchmarks share one engine
  main.rs                # composition root: clap CLI, adapter wiring, delivery write
  core/                  # PURE: domain + application. No framework / I/O imports.
    domain/
      annotation.rs      # Annotation, AnnotationStore (ordered map + revision counter)
      diff.rs            # DiffLine/DiffFile/Hunk; parse unified diff text; hunk ranges
      filetype.rs        # Lang: one place maps a path to its language kind
      icons.rs           # IconSet: the Nerd and Unicode glyph tables
      message.rs         # format_annotations — the exact delivery contract
      syntax.rs          # syntax Role kinds (keyword, string, comment, number, key)
      tree.rs            # hierarchical file-tree model
      filter.rs          # FilterMode (the Changed/All file modes)
    error.rs             # typed errors (thiserror) crossing the port boundaries
    application/
      ports.rs           # outbound port traits (GitPort, SyntaxPort, LayoutPort)
      session.rs         # review session: use cases over the domain via ports
  adapters/
    git.rs               # git2 implementation of GitPort (returns plain text/lists)
    icons.rs             # icon-set detection (has-nerd-font cascade + cursor probe)
    syntax/              # line-lexer implementation of SyntaxPort (role spans)
      mod.rs             # SyntaxAdapter: size guard, lexer state threading
      lexer.rs           # the character-scanner tokenizer (pure)
      keywords.rs        # keyword tables + per-language comment styles (LangSpec)
    layout.rs            # macOS TIS implementation of LayoutPort (physical-key commands)
    terminal/            # inbound adapter: crossterm events -> session; ratatui rendering
      mod.rs             # Tui state, event loop, draw orchestration
      editor.rs          # the inline editor state (line / file note)
      keys.rs            # key dispatch (layout-aware)
      diff.rs            # diff pane: pure row builder (RowsCtx), DiffCache, rendering
      treeview.rs        # explorer navigation state (rows, cursor, selection)
      explorer.rs        # file-tree pane rendering
      statusline.rs      # mode, indicators, counts
      popups.rs          # annotation list (scrolling), cheat sheet, Popup state
      palette.rs         # schemes and color mapping
      wrap.rs            # colored-span word wrap (pure)
```

Boundaries:

- **Domain** holds the business rules: annotation replace/remove semantics, message ordering and fence/header protection, diff parsing, hunk-range expansion, filter logic. Pure functions and values; tested with no mocks. `AnnotationStore` is a nested ordered map — delivery order falls out of iteration, and a revision counter lets view caches detect changes without cloning note texts. `filetype::Lang` is the single path→language mapping the lexer families, Nerd icons, and icon colors all consume (the delivery fence language stays extension-based per the message contract).
- **Application (session)** orchestrates use cases (open snapshot, annotate, delete, switch filter, mark reviewed, reload, format delivery) against the domain through outbound ports. It never touches git2 or the terminal directly.
- **Outbound ports** model capabilities, not technologies: `GitPort` returns the raw diff text, file lists, and file contents (the core parses the diff, keeping git2 out of the core); `SyntaxPort` returns highlighted spans for a line; `LayoutPort` resolves a typed character to the command on the same physical key in the US layout. Adapters (`git.rs`, `syntax/`, `layout.rs`) implement them; `icons.rs` detects the icon set without a port (only the terminal consumes it).
- **Inbound adapter (terminal)** maps crossterm key events to session use cases and draws the session state with ratatui. It holds no business rules.
- **Errors are typed.** `core::error::Error` (thiserror) crosses the port boundaries; the session stores it for the statusline; the binary propagates with anyhow and renders one line to stderr.
- **Delivery is the wrapper's job, not the TUI's.** The TUI renders to **stdout** (the terminal, standard crossterm) and writes the delivery message to the file named in **`REVUE_MSG_FILE`**, so the terminal stays free for the UI and the cursor probe can query it; with the variable unset (manual runs) the message goes to stdout instead. A failed write is a nonzero exit, never a silent clean send. Exit codes: `0` quit-and-send, `3` discard (ctrl+c), `1` error/crash. The wrapper creates a temp file, passes its path via `REVUE_MSG_FILE`, and only on exit `0` with a non-empty message does it paste the text to the origin (`rex api call block.event`) and press Enter (`rex send-key enter`). The TUI never calls rex.
- **Composition root** (`main.rs`) is the single wiring location: it parses the CLI with clap (`--scheme light|dark`, an optional repository directory, `--help`/`--version`), constructs the git2, syntax, and layout adapters, injects them into the session and the TUI, and runs the terminal loop. No hidden globals.

Testing per boundary: domain and message-format tests are pure `cargo test`; the session is tested with fake ports; the git2 adapter is tested against a real temp repository; the loop is verified end-to-end by `scripts/verify-loop.sh` against a live Rex server. Lexer speed is tracked by `benches/lexer.rs` (`cargo bench`, manual, not a CI gate).

## File modes, filters, refresh (M2)

The session owns the `GitPort` (boxed) so it can re-read the snapshot itself.

- **Modes (`1`/`2`):** `Changed` (working tree vs HEAD — staged and unstaged together — plus untracked) and `All` (every tracked file via `tracked_files`, content read as full context, up front so the gutter width knows the widest file before navigating). Switching re-reads the snapshot; the statusline mode segment reflects it. The staging split is not exposed: a reviewer wants all changes.
- **Untracked (`u`):** toggles untracked files in `Changed` only, re-reading the snapshot; a no-op in `All`.
- **Tree filters:** `f` shows only files with annotations, `F` hides reviewed files; they combine and do not re-read. The tree and navigation are rebuilt from `visible_files()`.
- **Refresh (`R`):** re-reads the snapshot, keeping annotations and reviewed marks.
- **Errors, simplified:** on a failed re-read (mode switch, untracked toggle, refresh) the previous snapshot stays and the error shows in the statusline (red, "R retry"); no modal error panel. A failed first read has no snapshot to keep: the launch aborts with exit `1` and one stderr line, and the wrapper delivers nothing.

## Nested repositories

A repository may contain other git repositories, including inside git-ignored directories (e.g. `/root/foo/bar` where `/foo` is ignored). A plain `git diff` at the root "swallows" those files; revue must show them too.

- **Discovery:** at open, the git adapter walks the filesystem from the root looking for directories that contain a `.git`, descending into every subdirectory — including git-ignored ones and nested working trees — at any depth, but never into `.git` itself. No directories are skipped (thoroughness over speed on huge trees).
- **Aggregation:** each discovered repository contributes its changes; paths are prefixed to be relative to the root (`foo/bar/file.txt`). Diffs have their `---`/`+++` path lines prefixed before parsing; tracked/untracked lists are prefixed likewise. A directory git does not descend into (a nested repository, listed with a trailing slash) is dropped from the untracked list, so it never surfaces as a phantom untracked file of the root — its changes come from that repository itself. `read_file` resolves the full path from the root, so it works across repositories.
- Modes, filters, annotations and delivery all operate on these root-relative paths; the delivery header is `## foo/bar/file.txt:LINE`, which the agent resolves from the root.

## Syntax highlighting

- **Lexer:** a fast character-scanner behind the `SyntaxPort` (keywords per language family, strings, comments, numbers, markdown headings/inline code; block-comment and template-string state carried across lines; unknown extensions use a generic lexer). Keyword sets and per-language comment styles live in one `LangSpec` table keyed by `filetype::Lang`. ~0.2ms for 780 markdown lines, ~2ms for rust (`benches/lexer.rs`). Syntax roles use terminal-friendly ANSI colors (keyword red, string green, number yellow, key blue, comment dim) so they follow the user's terminal palette; plain text uses the scheme's base color. Syntax itself writes no backgrounds (the diff tints are separate, below).
- **Diff display (no signs):** a single right-aligned line number (new side for added/context, old for removed) whose tinted column width is `max(3, digits of the largest line number shown in any visible file)`, recomputed whenever the visible file set changes (open, mode switch, untracked toggle, tree filters, refresh) and never on file navigation, so the column is stable across files (All-mode files load up front so the widest line number is known before navigating), digits flush right with a one-column left pad inside the tint, then a purely visual pad column in the same gutter tint, then the separator space in the line tint before the code; the gutter is tinted only on added/removed lines (context stays transparent) and the number column renders on every row of the pane, never reaching the statusline; the digits are softened and tinted by line kind (added green / removed red / context gray); added/removed are marked by **color only** — a full-width line-background tint plus a distinct gutter tint in a cohesive palette (light pastels `#dce8dc`/`#f2e2df` with `#cddecd`/`#e8d2cf` gutters; dark soft tints `#163024`/`#301a18` with `#20482e`/`#4c2624` gutters), no `+`/`-` signs. Removed lines' syntax is dimmed. Context stays transparent. Syntax highlighting on top; the cursor line's backing is context-dependent (neutral on context, a deeper green on added, a deeper red on removed — same hues as the line tint). Word wrap is on by default (toggle `w`): colored spans wrap at word boundaries to the content width (over-long words hard-split); continuation rows keep the gutter tint and full-width line tint continuous, with an empty number. Scrolling and the cursor operate in **visual rows** (wrapped lines expand to several), so the cursor never drifts off-screen on long wrapped files. Opening the inline editor keeps the view in place; it scrolls only when a long note's caret row would fall below the viewport. The expanded visual rows are cached per (file, snapshot, wrap, width, notes, editor), so cursor moves reuse them instead of re-wrapping the whole file — scrolling stays responsive on large files. `[`/`]` jump to the first line of the previous/next hunk (a run of added/removed lines) in the diff pane; from inside a hunk `[` lands on its start first, and with no hunk in that direction the cursor stays put. The keys are inert in the tree pane.
- **Notes (annotations):** a note renders as a card directly under its annotated line (a file note's card sits at the top of the diff, above the empty-diff placeholder on a line-less file), mirroring the structure of the line tints: the first cells of every row — the same width as a code row's gutter tint — carry the note accent tint (`note_gut`: dark `#544317`, light `#dacfaa`), the rest of the row the soft note wash (`note_bg`: dark `#2a220c`, light `#f0e9d4`); no glyph, no thread markers — the strip marks the note the way the gutter tint marks an added line, and the text starts on the code content column, note-colored, word-wrapped, not italic. Pressing `a` (or `Enter` in the diff pane) opens the editor **in place** — the card becomes the live input with the terminal's own cursor at the caret; an empty editor shows a dim `note…` placeholder; `Enter` saves, `Esc` cancels, `shift+enter` / `ctrl+enter` / `alt+enter` or `ctrl+j` breaks the line (the same set pi and opencode bind: the terminal is queried at startup for the kitty keyboard protocol — the spec's detection handshake — and gets it where confirmed, pushed after the alternate-screen switch because Ghostty (Rex's engine) resets the flags on that switch; xterm modifyOtherKeys is deliberately not pushed, because crossterm cannot parse its reports, which would swallow modified keys — so `ctrl+j`, the raw 0x0A, is the fallback everywhere else; on macOS a terminal that sends a plain Return for Shift+Enter (Rex, Apple's Terminal) still breaks the line, because a physically held Shift key is detected while the event is processed), `←`/`→`/`↑`/`↓` move the caret and `Backspace` deletes at it. `D` deletes a file note. The same-target editor changes (typing, caret moves) splice just the touched block in the row cache; the caret row is always kept on screen — above or below the viewport.
- **Explorer (transparent):** the tree pane has no backing and no divider from the diff; the cursor is a selection strip (bright when the pane is focused, dim otherwise) that tapers into an arrow head (``, U+E0B0; `▶` fallback) in the strip's own color over the transparent pane, with one empty column before the diff. A file's annotation count is right-aligned one column short of the arrow so the arrow never overlaps it.
- **Review complete:** when every file is reviewed and `F` hides them all, the explorer stays empty and the diff pane shows a faint (dim gray), vertically and horizontally centered prompt — "Time to send your comments to the agent" / "Press q". A clean branch (empty diff and no untracked files) gets the same treatment with "No changes to review" / "Press q".
- **Layout-independent commands.** A key unbound as typed retries on the physical key's US command character, resolved through macOS TIS (`UCKeyTranslate` over the active layout and the ASCII-capable layout, cached per layout). Bound characters dispatch as typed, so `?` keeps working where the layout places it on another key; note text is never resolved. TIS is queried on the main thread only (the event loop); without layout data keys pass through unchanged.
- **Scheme adaptation (M3):** the wrapper detects light/dark (`defaults read -g AppleInterfaceStyle`; absent = light) and passes `--scheme light|dark` to the TUI (default dark). Accents, base (Plain) text and gutter digits come from a scheme-dependent palette; syntax roles use terminal ANSI colors and adapt on their own. Layer-2 OSC 10/11 probing is best-effort with silent fallback: Rex does not answer OSC queries, so the scheme palette is the effective adaptation source.
- **Rex SGR quirk (backgrounds):** Rex drops a truecolor background when the same SGR also resets the foreground (`39;48;2;…`), so any blank/background-only span (note wash fill, diff separator/fill, tree selection pad, explorer/statusline backing) carries an explicit foreground instead of `Reset`. For the same reason Plain text and file names use the scheme's base text color (`pal.text`) rather than `Reset`, while syntax roles keep terminal ANSI colors. This keeps the line tints and note cards rendering in Rex as they do in other terminals.
- **Rules:** files over 5000 lines render unhighlighted (`Plain`); unknown file types go through the generic lexer (literal keywords, strings, comments). Highlighting is cached by `(file, snapshot version)` — annotations, reviewed marks and navigation within a file do not re-highlight; only a snapshot reload (mode/untracked/refresh) or a new file does. The diff renders borrowed lines (no per-frame clone) and redraws only on key/resize events. The expanded visual rows are cached per (file, snapshot, wrap, width, gutter, annotation revision, editor) — the annotation store's revision counter keys note changes without cloning texts, and a text-only editor change (typing) splices just that logical line's rows instead of re-wrapping the whole file.

## Packaging / install (M4)

- **Relocatable:** the Lua glue resolves the wrapper relative to its own file (`debug.getinfo`), and the wrapper resolves the binary via `REVUE_BIN`, the install `bin/`, a local `target/`, or `PATH` — so the plugin runs from the repo or any install directory.
- **Amber installation:** Amber runs `scripts/download-release.sh` in the managed checkout. It resolves the exact release tag, downloads the archive and checksum for the macOS architecture, verifies the archive, and installs the binary in `target/release/`. Local checkouts are built separately.
- **Docs:** a README install section (no separate INSTALL.md, no RECIPE.md, no brew tap).
- **Releases:** `.github/workflows/release.yml` builds `aarch64`/`x86_64` macOS binaries on a maintainer-pushed `v*` tag and publishes `revue-<version>-<target>.tar.gz` + `.sha256` assets. The workflow never picks a version.
