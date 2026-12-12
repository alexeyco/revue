# Behavior specification

What revue does, as observable scenarios. Each file is a capability with
WHEN/THEN scenarios and the exact values that bind it; terms are in the
[glossary](../glossary.md). How it is built is in the
[architecture document](../architecture/index.md).

If a scenario and the implementation disagree, the implementation is wrong.

## Scenarios

- [Launch](launch.md) — hotkey, agent detection, opening and focusing the review
  tab.
- [Modes and filters](modes.md) — changed/all, untracked, annotated-only,
  hide-reviewed.
- [File tree](file-tree.md) — hierarchy, navigation, selection cursor, width.
- [Diff view](diff-view.md) — line numbers, color-only marking, syntax, wrap,
  scrolling.
- [Annotations](annotations.md) — line/file note cards, in-place editor, list.
- [Reviewed](reviewed.md) — mark and advance, review-complete prompt.
- [Statusline and help](statusline.md) — mode, indicators, counts, cheat sheet.
- [Leaving and delivery](delivery.md) — exit keys, wrapper delivery.
- [Message format](message-format.md) — the exact delivered text.
- [Install](install.md) — Amber installation, binary resolution, releases.
- [Keyboard layout](keyboard.md) — physical-key commands in any layout, raw note
  text.

## Out of Scope

- Ref comparison.
- Side-by-side diff.
- Stdin input.
- File compare.
- Annotation round-trip.
- hg/jj.
- Themes.
- Editor integration.
- Search.
- Blame.
- Word-diff.
- Review history.
- Mouse support.
- Draft persistence.
- Agent picker.
- Remote machines.
- Windows/Linux.
