# 10. Quality Requirements

Each scenario names its measurement. All of them except Q5 run inside
`make check`; the unit tests are the 154 `#[test]` functions under `src/`.

## Q1 — The message format is exact

`format_annotations` in `src/core/domain/message.rs` is a pure function with its
ordering, fence, and header protection covered by domain tests that need no
mocks; the message specification quotes the output.

## Q2 — Delivery is all or error

`src/main.rs` fixes the exit codes and the message write; its tests cover the
file write and the unset-variable fallback. The wrapper's gate — exit 0 and a
non-empty message — is a four-line shell condition reviewed against the
specification; no test runs the wrapper.

## Q3 — The core stays pure

The domain tests run with no I/O; the session tests use fake ports. The absence
of framework imports under `src/core/` is checked by review and by
`cargo clippy`, which reports nothing because nothing is imported; there is no
explicit gate.

## Q4 — Highlighting is fast

`cargo bench` runs `benches/lexer.rs`; the numbers are tracked by hand and are
not a CI gate.

## Q5 — The loop works in Rex

`scripts/verify-loop.sh` is run by hand against a live Rex server: press the
hotkey, annotate, quit, and the script captures the origin block's screen for up
to 10 seconds looking for the delivered note. It is the only end-to-end check
and it is not in CI.

## Portability

The build and test jobs run on `macos-latest`; the release workflow builds
`aarch64-apple-darwin` and `x86_64-apple-darwin`.

## Documentation Quality

Markdown is checked by Prettier at 80 columns and the specification format by
`scripts/spec-check.mjs`; both run in `make check` and in CI.
