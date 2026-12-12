# Contributing to Revue

Bug reports, fixes and platform support are all welcome. Check the open
[issues](https://github.com/alexeyco/revue/issues) and
[pull requests](https://github.com/alexeyco/revue/pulls) first, so two people
don't build the same thing.

Read the [Code of Conduct](CODE_OF_CONDUCT.md) too. It's short, and it covers AI
tools.

## Setup

- Install [rustup](https://rustup.rs); the pinned toolchain comes from
  `rust-toolchain.toml` on first build.
- Revue is Rust + Lua. The Lua glue needs no build; `rex config check` validates
  it after install.

## Proposing a change

- **One change per PR.** A fix and a feature are two PRs.
- **Fill in the [PR template](.github/PULL_REQUEST_TEMPLATE.md).** Every
  section, or a line saying why it doesn't apply.
- **Show it working.** A visual change needs a before and after screenshot or
  recording. Otherwise, the test that failed before and passes after.
- **Say whether you tried it in the running app or only in tests.** "Only tests"
  is a fine answer; it tells the reviewer what's left.
- **Update the docs your change makes wrong:** the README, and a line in
  [CHANGELOG.md](CHANGELOG.md) under the version being prepared.
- **Leave the version alone.** The maintainer bumps it at merge time.
- **Read your own diff top to bottom** before you open the PR.

PRs are squash-merged, so the PR title becomes the commit on `master`. Write the
title as one line in English, first person past tense, such as
`Fixed the defaults merge`, with no `type(scope):` prefix and no full stop at
the end. Write the body in past tense and follow
[the template](.github/PULL_REQUEST_TEMPLATE.md).

**Stacked PRs:** if your PR builds on another open PR, say so at the top. After
the lower one is squash-merged, rebase yours onto `master` with
`git rebase --onto origin/master <lower-branch>`. Its commits are no longer on
`master` under the same names, so a plain rebase conflicts.

## Branch naming

Name branches `type/<kebab-desc>` in lowercase kebab-case, such as
`fix/defaults-merge`, `feat/config-loader` or `docs/setup`. Pick the type that
matches the change: `feat`, `fix`, `docs`, `refactor`, `test` or `chore`.

## Commit messages

- Write the commit subject as one line in English, first person past tense:
  `Added config`, `Fixed the defaults merge`, `Removed the stale lock`. No
  `type(scope):` prefix and no full stop at the end, the same style as the PR
  title. Keep it under 72 characters.
- Leave the commit body empty. The subject carries the whole message; don't add
  a description below it.

## Validation

Run `make check` before opening a pull request; CI runs the same commands:

```sh
make check
```

It runs `cargo fmt --check`,
`cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`,
`cargo build --release --locked`, and the Prettier check of every Markdown file.
`make help` lists the targets.

CI runs the Rust checks on macOS for every pull request, plus the Markdown
formatting check. These must pass before a PR can merge. A first-time
contributor's run waits for a maintainer to approve it, so run them locally too.

Format Markdown with `make format`; CI enforces the formatting check. Prose is
hard-wrapped at 80 columns.

Criterion benchmarks (`cargo bench`, `benches/lexer.rs`) cover the lexer. They
are not a CI gate; run them when touching the lexer or the wrap path.

## Releases

Versioning follows [semantic versioning](https://semver.org/), recorded in
[CHANGELOG.md](CHANGELOG.md) in [Keep a Changelog](https://keepachangelog.com/)
format. The maintainer bumps the version at merge time, then tags `v<version>`.

## Reporting bugs

Use the
[bug form](https://github.com/alexeyco/revue/issues/new?template=bug.yml): your
platform, Revue's version, what you did, and what you expected and got. A
screenshot or recording beats a paragraph.

## Security

Don't report a vulnerability in an issue. See [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). By opening a pull request, you agree your contribution is
licensed under the same terms.
