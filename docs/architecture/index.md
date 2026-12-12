# Architecture

How Revue for Rex is built: a Lua glue action, a shell wrapper, and a Rust TUI
that together open a review tab and deliver its annotations to the agent block
that asked for it. What the plugin does for the user is the
[behavior specification](../spec/index.md); the key names are in
[docs/keys.md](../keys.md).

- **§1 Introduction and Goals** —
  [introduction-and-goals.md](introduction-and-goals.md)
- **§2 Constraints** — [constraints.md](constraints.md)
- **§3 Context and Scope** — [context-and-scope.md](context-and-scope.md)
- **§4 Solution Strategy** — [solution-strategy.md](solution-strategy.md)
- **§5 Building Block View** — [building-block-view.md](building-block-view.md)
- **§6 Runtime View** — [runtime-view.md](runtime-view.md)
- **§7 Deployment View** — [deployment-view.md](deployment-view.md)
- **§8 Crosscutting Concepts** —
  [crosscutting-concepts.md](crosscutting-concepts.md)
- **§9 Architectural Decisions** —
  [architectural-decisions.md](architectural-decisions.md)
- **§10 Quality Requirements** —
  [quality-requirements.md](quality-requirements.md)
- **§11 Risks and Technical Debt** —
  [risks-and-technical-debt.md](risks-and-technical-debt.md)
- **§12 Glossary** — [glossary.md](../glossary.md)
