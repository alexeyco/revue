#!/bin/sh
set -eu

fail() {
  echo "revue: $*" >&2
  exit 1
}

tag=$(git describe --tags --exact-match --match 'v[0-9]*' HEAD 2>/dev/null) \
  || fail "checkout must be at a release tag"
case "$tag" in
  *[!a-zA-Z0-9.+-]*) fail "invalid release tag: $tag" ;;
esac

[ "$(uname -s)" = Darwin ] || fail "release binaries require macOS"
case "$(uname -m)" in
  arm64) target=aarch64-apple-darwin ;;
  x86_64) target=x86_64-apple-darwin ;;
  *) fail "unsupported architecture: $(uname -m)" ;;
esac

name="revue-${tag#v}-${target}.tar.gz"
url="https://github.com/alexeyco/revue/releases/download/$tag/$name"
tmp=$(mktemp -d) || fail "could not create a temporary directory"
trap 'rm -rf "$tmp"' EXIT

curl -fsSL "$url" -o "$tmp/$name" || fail "could not download $name"
curl -fsSL "$url.sha256" -o "$tmp/$name.sha256" || fail "could not download checksum"
expected=$(awk 'NR == 1 { print $1 }' "$tmp/$name.sha256")
actual=$(shasum -a 256 "$tmp/$name" | awk '{ print $1 }')
case "$expected" in
  *[!0-9a-f]*|'') fail "invalid checksum for $name" ;;
esac
[ "${#expected}" -eq 64 ] || fail "invalid checksum for $name"
[ "$expected" = "$actual" ] || fail "checksum mismatch for $name"

tar -xzf "$tmp/$name" -C "$tmp" revue || fail "could not extract $name"
[ -f "$tmp/revue" ] || fail "release archive has no binary"
chmod +x "$tmp/revue"
mkdir -p target/release
mv "$tmp/revue" target/release/revue
