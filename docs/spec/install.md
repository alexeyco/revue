# Install and distribution

## Purpose

Install the plugin and provide the TUI binary locally; no package manager
formula.

## Global Constraints

- macOS only; Rex is a macOS app.
- Local git repositories only; no remote machines, no hg/jj.
- UI copy and documentation in English.

## Requirements

### Amber installation

The plugin SHALL support installation and updates through Amber with the build
step documented in the README.

#### Install

- **WHEN** Amber installs the configured plugin
- **THEN** it downloads the binary for the checkout's exact release tag and
  macOS architecture, verifies the checksum, and loads the Lua module

#### Update

- **WHEN** Amber updates the configured plugin
- **THEN** it downloads and verifies the binary matching the updated release tag

#### Download failure

- **WHEN** the checkout has no release tag, the platform is unsupported, the
  download fails, or the checksum does not match
- **THEN** the build step fails without installing the downloaded binary

#### Local checkout

- **WHEN** Amber loads a local checkout
- **THEN** the user builds the TUI in that checkout

### Binary resolution

The wrapper SHALL locate the TUI binary without a network request.

#### Resolution order

- **WHEN** the wrapper starts
- **THEN** it uses `REVUE_BIN`, else `bin/`, else a local `target/release` or
  `target/debug`, else `PATH`

#### Relocatable

- **WHEN** the plugin runs from the repo or any install directory
- **THEN** the glue resolves the wrapper relative to its own file, and the
  wrapper resolves the binary as above

### Releases

The release workflow SHALL build macOS binaries on a maintainer-pushed tag.

#### Tag build

- **WHEN** the maintainer pushes a `v*` tag
- **THEN** the workflow builds `aarch64`/`x86_64` macOS binaries and publishes
  `revue-<version>-<target>.tar.gz` plus `.sha256` assets
- **AND** the workflow never picks a version
