# AGENTS.md

Revue is a Rust + Lua plugin for [Rex](https://www.superlogical.com/rex): a Lua
glue opens a review tab, a shell wrapper runs the Rust TUI and delivers
annotations back to the agent. Install and usage live in [README.md](README.md),
the architecture in [docs/architecture/](docs/architecture/index.md) with the
verified Rex mechanics in its [constraints](docs/architecture/constraints.md),
the behavior contract in [docs/spec/](docs/spec/index.md), and the contributor
workflow in [CONTRIBUTING.md](CONTRIBUTING.md), which applies to agents exactly
as to people. Read it and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before the
first change. Do not invent architecture, commands, or dependencies that are not
in the repo.

## Working in this repository

- All documentation, issues, PRs, and comments are written in English.
- When a behavior changes, update the matching scenario in `docs/spec/` and the
  design note, and keep each requirement backed by a test; the spec is the
  contract, so keep it true.
- Commit subjects and PR titles follow the rules in
  [CONTRIBUTING.md](CONTRIBUTING.md): first person past tense, no `type(scope):`
  prefix.

## Checks

- Run `make check` before reporting a change as verified; CI runs the same
  commands. It runs `make lint` (`cargo fmt --check` and clippy), `make test`,
  `make build`, `make format-check`, and `make spec-check`.
- `make format` rewrites every Markdown file; prose is hard-wrapped at 80
  columns.
- `cargo bench` covers the lexer and is not a CI gate; run it when touching the
  lexer or the wrap path.

## Git boundaries

- Never push directly to `master`. Submit changes through a branch and a PR.
  Squash-merge the PR with explicit user approval after CI passes.
- The release version is the maintainer's call: never pick, bump, or assume a
  version, and never create or push a tag on your own — ask which version is
  being released first.
