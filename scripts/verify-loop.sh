#!/bin/sh
# Integration check for the revue loop against a live Rex server.
#
# Usage: scripts/verify-loop.sh ORIGIN_BLOCK [NOTE]
# Press cmd+shift+r in the origin tab first; the wrapper delivers as soon as
# the TUI exits, and this captures the origin block's screen for up to 10s
# looking for the delivered note. The note text defaults to TEST-NOTE.
set -eu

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

REX="$(find_rex)" || { echo "revue: rex binary not found" >&2; exit 1; }
block="${1:?usage: scripts/verify-loop.sh ORIGIN_BLOCK [NOTE]}"
note="${2:-TEST-NOTE}"

attempt=0
while [ "$attempt" -lt 10 ]; do
  if "$REX" capture -b "$block" --trim | grep -qF "$note"; then
    echo "OK: '$note' reached $block"
    exit 0
  fi
  attempt=$((attempt + 1))
  sleep 1
done

echo "FAIL: '$note' not visible in $block after 10s" >&2
exit 1