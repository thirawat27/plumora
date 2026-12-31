#!/bin/sh
# The rules of the code: no file has more than 500 lines, and no two parts need each other. `window.c` and `window.h`
# are one part, which needs every part whose header it includes.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
find src tests package tools -type f \( -name '*.c' -o -name '*.h' -o -name '*.sh' \) > "$work/files"
xargs awk 'FNR == 501 { print FILENAME ": has more than 500 lines"; long = 1 } END { exit long }' < "$work/files"
grep '\.[ch]$' "$work/files" | xargs awk '
    function part(path) { sub(/.*\//, "", path); sub(/\.[ch]$/, "", path); return path }
    /^[ \t]*#include "/ { split($0, word, "\""); if (part(word[2]) != part(FILENAME)) print part(FILENAME), part(word[2]) }' \
    > "$work/needs"
tsort "$work/needs" > /dev/null 2> "$work/circles" || { echo "these parts need each other:"; cat "$work/circles"; exit 1; }
