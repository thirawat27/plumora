#!/bin/sh
# Installs a package in a system that has nothing of Luminus yet, starts it without a screen and opens a window of a
# real program: try.sh <package>. Never run it on a computer that you use: it is for a container of package/run.sh.
set -eu
[ -e /.dockerenv ] || { echo "this is not a container" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
sh "$here/system.sh" add "$1"
[ -e /usr/share/wayland-sessions/luminus.desktop ] || { echo "it cannot be chosen at the login screen" >&2; exit 1; }
for file in /usr/bin/luminus /usr/bin/luminus-plain; do
    ! ldd "$file" | grep 'not found' || { echo "$file lacks a library" >&2; exit 1; }
done
# The package has to do without what is only there to try it.
luminus example > /dev/null
sh "$here/system.sh" install try

export XDG_RUNTIME_DIR=/tmp/try WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 LC_ALL=C.UTF-8
mkdir --mode 700 $XDG_RUNTIME_DIR
manager=
trap '[ -z "$manager" ] || kill "$manager" 2> /dev/null || true' EXIT

# until <seconds> <command>...
until_true() {
    left=$(($1 * 5))
    shift
    until "$@"; do
        left=$((left - 1))
        [ $left -gt 0 ] && kill -0 "$manager" 2> /dev/null || return 1
        sleep 0.2
    done
}
has_window() { luminus get windows 2> /dev/null | grep '"program":"trial"'; }
fail() { echo "$1" >&2; tail -n 40 $XDG_RUNTIME_DIR/log >&2; exit 1; }

# A window with the program that has to run in the end: that with effects or the plain one.
open_window() {
    : > $XDG_RUNTIME_DIR/ready
    luminus --ready 3 3> $XDG_RUNTIME_DIR/ready > $XDG_RUNTIME_DIR/log 2>&1 &
    manager=$!
    until_true 20 test -s $XDG_RUNTIME_DIR/ready || fail "Luminus does not start"
    WAYLAND_DISPLAY=$(head -n 1 $XDG_RUNTIME_DIR/ready)
    export WAYLAND_DISPLAY
    [ "$(readlink /proc/$manager/exe)" = "/usr/bin/$1" ] || fail "it is not $1 that runs"
    foot --app-id trial sleep 60 >> $XDG_RUNTIME_DIR/log 2>&1 &
    until_true 20 has_window || fail "$1 shows no window"
    kill $manager
    wait $manager || fail "$1 does not end well"
    manager=
    echo "$1 has shown a window"
}

if [ -e /dev/dri/renderD128 ]; then
    # The Mesa of Debian 13 refuses LIBGL_ALWAYS_SOFTWARE with a card.
    WLR_RENDERER_ALLOW_SOFTWARE=1 MESA_LOADER_DRIVER_OVERRIDE=kms_swrast open_window luminus
    rm -r /dev/dri
else
    echo "There is no graphics card, so only luminus-plain is tried." >&2
fi
# Without a card Luminus goes on as the plain one by itself.
open_window luminus-plain
