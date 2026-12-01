# AGENTS.md

Revue is a Rust + Lua project, currently scaffolding only: community health files, issue/PR templates and CI. The crate and the Lua code land later — do not invent architecture, commands or dependencies that are not in the repo yet.

[CONTRIBUTING.md](CONTRIBUTING.md) holds the setup, the checks and the PR rules; it applies to agents exactly as to people. Read it and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before the first change.

## Gotchas

- Never push directly to `master` and never merge a PR yourself: every change goes through a branch and a PR the maintainer squash-merges.
- PR titles and commit subjects: one line in English, first person past tense (`Fixed the defaults merge`), no `type(scope):` prefix, no full stop at the end. The `PR title` workflow enforces what a regex can.
- The release version is the maintainer's call: never pick, bump, or assume a version, and never create or push a tag on your own — ask which version is being released first.
- CI's Rust jobs (`lint`, `test`) stay skipped until `Cargo.toml` exists; the `rust` job detects it. Markdown formatting and PR title checks run from day one. The skip is intentional while the repo is scaffolding — do not remove the gate to make the jobs run.
- Format Markdown with `npx --yes prettier@3.9.6 --write "**/*.md"`; CI enforces it. One line per paragraph or list item, never hard-wrapped.
- All documentation, issues, PRs and comments are written in English.
- AI usage is disclosed in the PR template's "AI usage" section; a person stands behind every line and has run the change (CODE_OF_CONDUCT.md).
