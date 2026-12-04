# Behavior specification

What revue does, as observable scenarios. Each file is a capability with WHEN/THEN scenarios; exact values live in [constraints](../constraints.md), terms in [glossary](../glossary.md). How it is built lives in [design](../design.md).

If a scenario and the implementation disagree, the implementation is wrong.

## Scenarios

1. [Launch](01-launch.md) — hotkey, agent detection, opening and focusing the review tab.
2. [Modes and filters](02-modes.md) — changed/all, untracked, annotated-only, hide-reviewed.
3. [File tree](03-file-tree.md) — hierarchy, navigation, selection cursor, width.
4. [Diff view](04-diff-view.md) — line numbers, color-only marking, syntax, wrap, scrolling.
5. [Annotations](05-annotations.md) — line/file note cards, in-place editor, list.
6. [Reviewed](06-reviewed.md) — mark and advance, review-complete prompt.
7. [Statusline and help](07-statusline.md) — mode, indicators, counts, cheat sheet.
8. [Leaving and delivery](08-delivery.md) — exit keys, wrapper delivery.
9. [Message format](09-message-format.md) — the exact delivered text.
10. [Install](10-install.md) — Amber installation, binary resolution, releases.
11. [Keyboard layout](11-keyboard.md) — physical-key commands in any layout, raw note text.

## Out of scope

Ref comparison, side-by-side diff, stdin input, file compare, annotation round-trip, hg/jj, themes, editor integration, search, blame, word-diff, review history, mouse support, draft persistence, agent picker, remote machines, Windows/Linux.
