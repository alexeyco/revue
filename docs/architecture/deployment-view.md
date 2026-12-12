# 7. Deployment View

The plugin is installed as a checkout that Rex loads `lua/revue.lua` from. The
binary comes from one of three places, and the wrapper finds it in a fixed
order.

```mermaid
flowchart LR
  Tag[v tag] --> Release[release workflow: aarch64 and x86_64 tarballs with sha256]
  Release --> Assets[GitHub release assets]
  Amber[Amber-managed checkout] -->|scripts/download-release.sh| Bin[target/release/revue]
  Assets -->|download, verify checksum, extract| Bin
  Clone[manual checkout] -->|cargo build --release| Bin
  Bin --> Wrapper[wrapper/revue-run.sh resolves REVUE_BIN, bin/, target/, PATH]
  Wrapper --> TUI[revue TUI in the tab]
```

- **Release** — a maintainer pushes a `v*` tag; the workflow builds
  `aarch64-apple-darwin` and `x86_64-apple-darwin` on `macos-latest` and
  publishes `revue-<version>-<target>.tar.gz` with a `.sha256` file.
- **Amber installation** — Amber runs `scripts/download-release.sh` in its
  managed checkout; the script resolves the release tag, downloads the archive
  and checksum for the architecture, verifies the archive, and installs the
  binary as `target/release/revue`.
- **Manual installation** — a clone builds with `cargo build --release`; the
  README's install section is the only installation document.
- **Binary resolution** — the wrapper takes `REVUE_BIN` first (development),
  then the install `bin/`, then a local `target/`, then `PATH`, so the same
  checkout runs from the repository or from any install directory.
- **Relocation** — the glue resolves the wrapper relative to its own file, so
  moving the checkout needs no edit; the chunk source loses its `@` prefix after
  a config reload and the glue strips it either way.
