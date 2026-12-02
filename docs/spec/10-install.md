# Install and distribution

## Purpose

Install the plugin and provide the TUI binary locally; no package manager formula. See [constraints](../constraints.md).

## Requirements

### Install script

`install.sh` SHALL install the glue and wrapper and build the binary.

#### Install

- **WHEN** `install.sh` runs from a checkout
- **THEN** it copies the glue and wrapper to `~/.local/share/revue` (override `REVUE_HOME`)
- **AND** builds the binary into `bin/` and writes one idempotent `dofile(...)` line into `~/.config/rex/init.lua` (override `REX_CONFIG`)

#### Re-run

- **WHEN** `install.sh` runs again
- **THEN** it refreshes the install

#### No Rust

- **WHEN** cargo is unavailable
- **THEN** the script skips the build; place a prebuilt binary at `~/.local/share/revue/bin/revue`

### Binary resolution

The wrapper SHALL locate the TUI binary without a network request.

#### Resolution order

- **WHEN** the wrapper starts
- **THEN** it uses `REVUE_BIN`, else the install `bin/`, else a local `target/release` or `target/debug`, else `PATH`

#### Relocatable

- **WHEN** the plugin runs from the repo or any install directory
- **THEN** the glue resolves the wrapper relative to its own file, and the wrapper resolves the binary as above

### Releases

The release workflow SHALL build macOS binaries on a maintainer-pushed tag.

#### Tag build

- **WHEN** the maintainer pushes a `v*` tag
- **THEN** the workflow builds `aarch64`/`x86_64` macOS binaries and publishes `revue-<version>-<target>.tar.gz` plus `.sha256` assets
- **AND** the workflow never picks a version
