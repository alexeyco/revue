#!/bin/sh
# revue install — single-source installer for the Rex review plugin.
# Copies the Lua glue + wrapper, builds the TUI binary, and wires the dofile
# line into the Rex config. Idempotent: re-running refreshes the install.
set -eu

SRC=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
DEST="${REVUE_HOME:-$HOME/.local/share/revue}"

mkdir -p "$DEST/lua" "$DEST/wrapper" "$DEST/bin"
cp "$SRC/lua/revue.lua" "$DEST/lua/revue.lua"
cp "$SRC/wrapper/revue-run.sh" "$DEST/wrapper/revue-run.sh"
chmod +x "$DEST/wrapper/revue-run.sh"

# Build the TUI binary (requires Rust). Without cargo, place a prebuilt binary
# at $DEST/bin/revue yourself (see README).
if command -v cargo >/dev/null 2>&1; then
  (cd "$SRC" && cargo build --release)
  cp "$SRC/target/release/revue" "$DEST/bin/revue"
else
  echo "note: cargo not found; build the binary and place it at $DEST/bin/revue" >&2
fi

# Wire the glue into the Rex config (replace any previous revue dofile line).
INIT="${REX_CONFIG:-$HOME/.config/rex/init.lua}"
mkdir -p "$(dirname "$INIT")"
if [ -f "$INIT" ]; then
  sed '/dofile(.*revue\.lua/d' "$INIT" > "$INIT.tmp"
  mv "$INIT.tmp" "$INIT"
fi
printf 'dofile("%s/lua/revue.lua")\n' "$DEST" >> "$INIT"

echo "revue installed to $DEST"
echo "next: rex config check && rex config reload"
echo "then press cmd+shift+r in a tab running a coding agent"