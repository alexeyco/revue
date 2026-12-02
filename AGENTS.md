# AGENTS.md

Revue is a Rust + Lua plugin for Rex: a Lua glue opens a review tab, a shell wrapper runs the Rust TUI and delivers annotations back to the agent. The crate, glue, and wrapper are implemented; the architecture is in [docs/design.md](docs/design.md) and the behavior contract in [docs/spec/](docs/spec/README.md). Do not invent architecture, commands, or dependencies that are not in the repo.

[CONTRIBUTING.md](CONTRIBUTING.md) holds the setup, the checks, and the commit/PR rules; it applies to agents exactly as to people. Read it and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before the first change.

## Gotchas

- Never push directly to `master` and never merge a PR yourself: every change goes through a branch and a PR the maintainer squash-merges.
- The release version is the maintainer's call: never pick, bump, or assume a version, and never create or push a tag on your own — ask which version is being released first.
- Commit subjects and PR titles: one line in English, first person past tense (`Fixed the defaults merge`), no `type(scope):` prefix, no full stop at the end, empty commit body. The `PR title` workflow enforces what a regex can.
- Format Markdown with `npx --yes prettier@3.9.6 --write "**/*.md"`; CI enforces it. One line per paragraph or list item, never hard-wrapped.
- All documentation, issues, PRs, and comments are written in English.
- When a behavior changes, update the matching scenario in `docs/spec/` and the design note; the spec is the contract, so keep it true.
