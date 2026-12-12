# Comment message format

## Purpose

The exact text delivered to the agent.

## Global Constraints

- Annotations are text that may span lines (`shift+enter` or `ctrl+j` breaks a
  line, also where the terminal sends a plain `Enter` while Shift is physically
  held); re-annotating replaces; an emptied editor removes.
- No persistence: annotations and reviewed marks live in memory and end with the
  review.
- Delivered context is exactly the annotated line(s) from the snapshot, no
  surrounding lines.
- Message ordering: files alphabetical by Unicode code point, annotations
  ascending by line, file-level first.
- TUI exit codes: `0` quit-and-send, `3` discard (`ctrl+c`), `1` error/crash.
- Delivery happens only on exit `0` with a non-empty message: one paste plus
  Enter to the origin block.

## Requirements

### Ordering and joining

The message SHALL order files alphabetically by Unicode code point, annotations
ascending by line within a file, file-level (line 0) first.

#### Structure

- **WHEN** the message is built
- **THEN** entries join with a blank line (`\n\n`), parts within an entry with
  `\n`
- **AND** there is no preamble or postamble

#### Two sides of one line

- **WHEN** one line number carries notes on both sides (added and removed)
- **THEN** the new-side entry (added) precedes the old-side one (removed)

### Line entry

The message SHALL render a line entry as a header, a fenced quote of the
annotated line(s), and the note text.

#### Header

- **WHEN** the entry is a line note
- **THEN** the header is `## path:LINE (TYPE)`, or `## path:LINE-END (TYPE)` for
  a range
- **AND** TYPE is `+` or `-`; a context note omits the parentheses
  (`## path:LINE`)

#### Quote

- **WHEN** the entry quotes lines
- **THEN** a fenced code block holds exactly the annotated line(s) from the
  snapshot (`-` notes quote old content, others new)
- **AND** an empty slice emits no block (header + text only); lines are 1-based

#### Example

- **WHEN** the added line 2 of `src/app.js` holding `const b = 3;` carries a
  note
- **THEN** the entry starts with

````text
## src/app.js:2 (+)
```js
const b = 3;
````

### File entry

The message SHALL render a file-level entry as `## path (file-level)` then the
text, no code block.

#### File-level

- **WHEN** the entry is a file note
- **THEN** the header is `## path (file-level)` followed by the text

### Fence language and length

The message SHALL choose the fence language from the file extension and make the
fence longer than any quoted backtick run.

#### Language

- **WHEN** the fence language is chosen
- **THEN** it is the lowercased basename: `dockerfile` → `dockerfile`,
  `makefile`/`gnumakefile` → `makefile`, else the last extension if recognized,
  otherwise a plain block

#### Length

- **WHEN** a quoted line starts with backticks (up to 3 leading spaces)
- **THEN** the fence length is `max(3, longest leading backtick run + 1)`

### Body protection

The message SHALL protect note body lines that look like headers or fences.

#### Leading space

- **WHEN** a note body line starts with `## ` or ` ``` ` (up to 3 leading
  spaces)
- **THEN** it carries one leading space

Rename this

```

```
