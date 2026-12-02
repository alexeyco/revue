# Contributing to Revue

Thanks for helping. Bug reports, fixes and platform support are all welcome. Check the open [issues](https://github.com/alexeyco/revue/issues) and [pull requests](https://github.com/alexeyco/revue/pulls) first, so two people don't build the same thing.

Read the [Code of Conduct](CODE_OF_CONDUCT.md) too. It's short, and it covers AI tools.

## Setup

- Install [rustup](https://rustup.rs); the pinned toolchain comes from `rust-toolchain.toml` on first build.
- Revue is Rust + Lua. The Lua glue needs no build; `rex config check` validates it after install.

## Checks

What CI runs, and what should pass before you push:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
npx --yes prettier@3.9.6 --check "**/*.md"
```

CI runs the Rust checks on Ubuntu and macOS for every pull request, plus the Markdown formatting and PR title checks. These must pass before a PR can merge. A first-time contributor's run waits for a maintainer to approve it, so run them locally too.

Criterion benchmarks (`cargo bench`, `benches/lexer.rs`) cover the lexer. They are not a CI gate; run them when touching the lexer or the wrap path.

Format Markdown with `npx --yes prettier@3.9.6 --write "**/*.md"`; CI enforces the formatting check.

## Commits and branches

- Write the commit subject as one line in English, first person past tense: `Added config`, `Fixed the defaults merge`, `Removed the stale lock`. No `type(scope):` prefix and no full stop at the end, the same style as the PR title.
- Leave the commit body empty. The subject carries the whole message; don't add a description below it.
- Name branches `type/short-description` in lowercase kebab-case, such as `fix/defaults-merge`, `feat/config-loader` or `docs/setup`. Pick the type that matches the change: `feat`, `fix`, `docs`, `refactor`, `test` or `chore`.

## Pull requests

- **One change per PR.** A fix and a feature are two PRs.
- **Fill in the [PR template](.github/PULL_REQUEST_TEMPLATE.md).** Every section, or a line saying why it doesn't apply.
- **Show it working.** A visual change needs a before and after screenshot or recording. Otherwise, the test that failed before and passes after.
- **Say where you tried it.** macOS, Windows or Linux, and whether in the running app or only in tests. "Only tests on Linux" is a fine answer; it tells the reviewer what's left.
- **Update the docs your change makes wrong:** the README, and a line in [CHANGELOG.md](CHANGELOG.md) under the version being prepared.
- **Leave the version alone.** The maintainer bumps it at merge time.
- **Read your own diff top to bottom** before you open the PR.

PRs are squash-merged, so the PR title becomes the commit on `master`. Write the title as one line in English, first person past tense, such as `Fixed the defaults merge`, with no `type(scope):` prefix and no full stop at the end. A check on the PR tells you if the title doesn't fit. The body follows [the template](.github/PULL_REQUEST_TEMPLATE.md), as the bullet above asks. Issues, PRs and documentation are written in English.

**Stacked PRs:** if your PR builds on another open PR, say so at the top. After the lower one is squash-merged, rebase yours onto `master` with `git rebase --onto origin/master <lower-branch>`. Its commits are no longer on `master` under the same names, so a plain rebase conflicts.

## Releases

Versioning follows [semantic versioning](https://semver.org/), recorded in [CHANGELOG.md](CHANGELOG.md) in [Keep a Changelog](https://keepachangelog.com/) format. The maintainer bumps the version at merge time, then tags `v<version>`.

## Reporting bugs

Use the [bug form](https://github.com/alexeyco/revue/issues/new?template=bug.yml): your platform, Revue's version, what you did, and what you expected and got. A screenshot or recording beats a paragraph.

## Security

Don't report a vulnerability in an issue. See [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). By opening a pull request, you agree your contribution is licensed under the same terms.
