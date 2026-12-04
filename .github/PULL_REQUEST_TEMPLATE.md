## Summary

<!-- What changed and why. Prefer a small picture over prose: a diff sketch, a file tree, a call tree or a Mermaid diagram. Call out anything non-obvious in the diff. -->

## Checklist

- [ ] `cargo fmt --check` passes
- [ ] `cargo clippy --all-targets --locked -- -D warnings` passes
- [ ] `cargo test --locked` passes
- [ ] `npx --yes prettier@3.9.6 --check "**/*.md"` passes
- [ ] The README and CHANGELOG match the change
