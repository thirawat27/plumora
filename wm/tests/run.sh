#!/bin/sh
# Builds the window manager twice, as it is given away and with the memory checkers, and runs its tests with both. It
# runs in a container of package/Dockerfile and leaves nothing in the project.
set -eu
wm=$(cd "$(dirname "$0")/.." && pwd)
# The libraries that the distribution does not have: those of package/libraries.sh, or of the desktop Plumora.
own=/usr/lib/luminus
[ -d $own/lib ] || own=/usr/lib/plumora
export PKG_CONFIG_PATH=$own/lib/pkgconfig:$own/share/pkgconfig
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
run() {
    meson setup "$work/$1" "$wm" "-Db_sanitize=$2" -Db_lundef=false -Dc_link_args=-Wl,-rpath,$own/lib \
        > "$work/$1.log" 2>&1 && ninja -C "$work/$1" >> "$work/$1.log" 2>&1 &&
        meson test -C "$work/$1" --print-errorlogs >> "$work/$1.log" 2>&1 && return
    tail -n 60 "$work/$1.log"
    return 1
}
run plain none & plain=$!
run checked address,undefined & checked=$!
failed=0
wait $plain || { echo "the tests have failed"; failed=1; }
wait $checked || { echo "the tests with the memory checkers have failed"; failed=1; }
[ $failed != 0 ] || grep -h '^Ok:' "$work/plain.log" "$work/checked.log"
exit $failed
