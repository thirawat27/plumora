#!/bin/sh
# Builds Luminus and runs its tests: test.sh [--checked] [test]...
# --checked builds it with the memory checkers. Without a name all tests run. See package/run.sh for the system it needs.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
checkers=none
[ "${1:-}" != --checked ] || { checkers=address,undefined; shift; }
sh "$here/libraries.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
{ meson setup "$work/build" "$here/.." -Db_sanitize=$checkers -Db_lundef=false \
    -Dc_link_args=-Wl,-rpath,/usr/lib/luminus/lib && ninja -C "$work/build"; } > "$work/log" 2>&1 ||
    { tail -n 60 "$work/log" >&2; exit 1; }
# Half of the tests need something that draws with OpenGL, which may not go missing without a word.
[ -e /dev/dri/renderD128 ] || echo "There is no graphics card, so only luminus-plain is tested." >&2
# A computer that others use as well is slower than the one on which the tests were written.
meson test -C "$work/build" --no-rebuild --print-errorlogs --timeout-multiplier 3 "$@"
