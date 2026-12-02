#!/bin/sh
# Revue tab wrapper — M1: run the TUI, then deliver its message to the origin.
#
# The Lua glue bakes the delivery address into this tab's command at creation:
#   REVUE_ORIGIN_SESSION  session of the originating block
#   REVUE_ORIGIN_BLOCK    the originating block itself
# The address is fixed for this tab's lifetime; focus changes cannot collide.
#
# The TUI renders to stdout (the terminal) and writes the delivery message to
# the file named in REVUE_MSG_FILE, exiting 0 on quit-and-send, 3 on discard,
# 1 on error. We deliver only on a clean send (exit 0) with a non-empty message.
set -eu

fail() {
  echo "revue: $1" >&2
  exit 1
}

find_rex() {
  if command -v rex >/dev/null 2>&1; then
    command -v rex
    return 0
  fi
  bundled="/Applications/Rex.app/Contents/Helpers/Rex Server.rex/Contents/MacOS/rex"
  if [ -x "$bundled" ]; then
    printf '%s\n' "$bundled"
    return 0
  fi
  return 1
}

REX="$(find_rex)" || fail "rex binary not found on PATH or in /Applications/Rex.app"
[ -n "${REVUE_ORIGIN_BLOCK:-}" ] || fail "REVUE_ORIGIN_BLOCK is not set"

# Name the tab: the terminal title is what the app shows for a focused block.
printf '\033]0;revue\007'

# Locate the TUI binary: REVUE_BIN override (dev), else the repo build.
SELF_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO=$(dirname -- "$SELF_DIR")
BIN="${REVUE_BIN:-}"
if [ -z "$BIN" ]; then
  for cand in "$REPO/bin/revue" "$REPO/target/release/revue" "$REPO/target/debug/revue"; do
    if [ -x "$cand" ]; then BIN="$cand"; break; fi
  done
fi
if [ -z "$BIN" ] && command -v revue >/dev/null 2>&1; then
  BIN=$(command -v revue)
fi
[ -n "$BIN" ] && [ -x "$BIN" ] || fail "revue binary not found (run install.sh, build it, or set REVUE_BIN)"

# Detect light/dark for adaptive colors (macOS AppleInterfaceStyle; absent = light).
scheme="dark"
if command -v defaults >/dev/null 2>&1; then
  if [ "$(defaults read -g AppleInterfaceStyle 2>/dev/null)" != "Dark" ]; then
    scheme="light"
  fi
fi

# Run the TUI. It renders to the terminal (stdout) and writes the delivery
# message to REVUE_MSG_FILE.
MSG=$(mktemp) || fail "could not create a temp file"
trap 'rm -f "$MSG"' EXIT
set +e
REVUE_MSG_FILE="$MSG" "$BIN" --scheme "$scheme"
code=$?
set -e

# Deliver only on a clean send with something to send.
if [ "$code" -eq 0 ] && [ -s "$MSG" ]; then
  payload=$(mktemp) || fail "could not create a temp file"
  python3 -c 'import json,os,sys; print(json.dumps({"block_id":os.environ["REVUE_ORIGIN_BLOCK"],"event":{"type":"paste","payload":{"text":open(sys.argv[1]).read()}}}))' "$MSG" > "$payload"
  "$REX" api call -s "$REVUE_ORIGIN_BLOCK" block.event @"$payload" \
    || { rm -f "$payload"; fail "paste to $REVUE_ORIGIN_BLOCK failed"; }
  rm -f "$payload"
  "$REX" send-key -b "$REVUE_ORIGIN_BLOCK" enter \
    || fail "send-key enter to $REVUE_ORIGIN_BLOCK failed"
fi

exit "$code"