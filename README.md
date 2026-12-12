# revue

A [Rex](https://www.superlogical.com/rex) plugin for reviewing Git changes from
a coding agent's terminal, adding annotations, and sending them back to the
agent.

Revue requires macOS, Git, and a Rex tab running OpenCode, Claude Code, Codex,
or Pi.

## Installation

Install [Amber](https://github.com/rawnly/amber), then add the plugin to your
Rex configuration (`~/.config/rex/init.lua` by default):

```lua
local amber = dofile(os.getenv("HOME") .. "/.local/share/rex/amber/amber.lua")

amber.setup({
  plugins = {
    {
      "alexeyco/revue",
      main = "revue",
      version = "v0.2.1",
      opts = { key = "cmd+shift+r" },
      build = "sh scripts/download-release.sh",
    },
  },
})
```

Use the path printed by the Amber installer if it differs from the example. If
Amber is already configured, add the plugin entry to its existing `plugins`
list.

Reload the configuration and install the plugin:

```sh
rex config reload
amber install
```

Amber downloads the matching macOS binary during installation and updates and
verifies its checksum. It records the installed revision in its lockfile; change
`version` and run `amber update alexeyco/revue` to update the plugin. Set
`opts.key` to change the hotkey, or omit it to use `cmd+shift+r`.

To try a local checkout, add `path = "/absolute/path/to/revue"` to the plugin
entry, remove `version` and `build`, and run `cargo build --release --locked` in
the checkout. This requires Rust. Amber does not install, update, or build
plugins configured with a local path.

## Usage

Press the hotkey in a tab running a supported coding agent to open its
repository in a review tab. Press `a` to annotate a line, `A` to annotate a
file, and `Space` to mark a file reviewed. Press `q` to send the annotations to
the agent, or `ctrl+c` to discard them. Press `?` for the keymap.

## Documentation

See the [behavior specifications](docs/spec/index.md),
[architecture](docs/architecture/index.md), [glossary](docs/glossary.md), and
[keymap](docs/keys.md).

## Development

Run `make check` for the Rust checks, the release build, and the Markdown
formatting check; `make help` lists the targets. See
[CONTRIBUTING.md](CONTRIBUTING.md) for the checks and contributor workflow.

## License

See [LICENSE](LICENSE).
