#!/bin/sh
# Says the version in meson.build: version.sh
# With a tag it says what CHANGELOG.md tells about it, and refuses one that does not fit: version.sh v1.0.0
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n "s/^[[:space:]]*version: '\([^']*\)',\$/\1/p" "$root/meson.build" | head -n 1)
[ -n "$version" ] || { echo "meson.build has no version" >&2; exit 1; }
[ $# -gt 0 ] || { echo "$version"; exit 0; }
[ "$1" = "v$version" ] || { echo "the tag $1 is not v$version, the version in meson.build" >&2; exit 1; }
[ -e "$root/CHANGELOG.md" ] || { echo "there is no CHANGELOG.md" >&2; exit 1; }
# Its part starts with `## 1.0.0` or `## [1.0.0]`, with or without a date behind it, and goes on to the next one.
notes=$(awk -v version="$version" '
    /^## / { word = $2; gsub(/[][]/, "", word); inside = word == version; next }
    /^\[[^]]*\]: / { next }
    inside' "$root/CHANGELOG.md")
[ -n "$(echo "$notes" | tr -d '[:space:]')" ] || { echo "CHANGELOG.md says nothing about $version" >&2; exit 1; }
echo "$notes" | sed '/./,$!d'
