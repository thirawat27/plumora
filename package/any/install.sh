#!/bin/sh
# Installs Plumora from the folder in which this lies: install.sh [--prefix <folder>] [--check]
#   --prefix <folder>   where it goes, /usr/local if nothing else is said
#   --check             only says what this computer lacks
# lib/plumora/uninstall.sh in that folder removes it again, and nothing else.
set -eu
umask 022
unset LD_LIBRARY_PATH
here=$(cd "$(dirname "$0")" && pwd)
prefix=/usr/local only_check=
while [ $# -gt 0 ]; do
    case $1 in
    --prefix) [ $# -ge 2 ] || { echo "install.sh: --prefix needs a folder" >&2; exit 2; }; prefix=$2; shift ;;
    --prefix=*) prefix=${1#*=} ;;
    --check) only_check=yes ;;
    *) sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
    esac
    shift
done
while [ "${prefix%/}" != "$prefix" ]; do prefix=${prefix%/}; done
# Login screens do not agree on what a quoted name in a session file means.
case $prefix/ in
*[!A-Za-z0-9/._+-]* | */../* | */./* | *//* | / | [!/]*)
    echo "install.sh: the folder needs a plain name that starts with /" >&2; exit 2 ;;
esac

lacks() { echo "missing: $*" >&2; missing=yes; }
advises() { echo "note: $*" >&2; }
missing=

# What it cannot do without.
if ! said=$("$here/bin/plumora" --help 2>&1); then
    echo "$said" | head -n 5 >&2
    lacks "Plumora is for $(cat "$here/lib/plumora/built-for"). This is $(uname -m) with" \
        "$(getconf GNU_LIBC_VERSION 2> /dev/null || echo "another C library")"
else
    # The loader itself says what a program needs. Not every distribution has ldd.
    needs=$(for program in luminus luminus-plain plumora-bar; do
        LD_TRACE_LOADED_OBJECTS=1 "$here/lib/plumora/$program" 2>&1 || true
    done | sed -n '/weak version/d; s/^[[:space:]]*\([^ ]*\) => not found.*/\1/p; /version .* not found/p' | sort -u)
    while IFS= read -r library; do
        case $library in
        '') ;;
        libEGL.* | libGLES* | libGLdispatch.*) lacks "$library: OpenGL (libegl1 and libgles2, libglvnd, or mesa)" ;;
        libgbm.*) lacks "$library: a part of Mesa (libgbm1, mesa-libgbm, libgbm or mesa)" ;;
        libvulkan.*) lacks "$library: the loader of Vulkan (libvulkan1, vulkan-loader or vulkan-icd-loader)" ;;
        libudev.*) lacks "$library: it finds devices (libudev1, eudev-libudev or systemd-libs)" ;;
        *) lacks "$library" ;;
        esac
    done <<END
$needs
END
fi
[ -e /usr/share/X11/xkb/rules/evdev ] || lacks "/usr/share/X11/xkb: the keyboards (xkb-data or xkeyboard-config)"

# What it can do without, but not well.
command -v Xwayland > /dev/null || advises "without Xwayland there is no place for programs that need X11"
command -v dbus-update-activation-environment > /dev/null || command -v dbus-daemon > /dev/null ||
    advises "without D-Bus the settings, the icons of programs and many services do not work"
[ -d /usr/share/polkit-1 ] || advises "without polkit nobody but root may change what belongs to the whole computer"
[ -d /run/systemd/seats ] || [ -S /run/seatd.sock ] ||
    advises "neither logind, elogind nor seatd is at work: without one of them only root can start a desktop"
[ -n "$(ls /dev/dri/card* 2> /dev/null)" ] || advises "there is no /dev/dri/card*: the screen has no driver"
[ -n "$(find /usr/share/fonts /usr/local/share/fonts -name '*.[ot]t[fc]' 2> /dev/null | head -n 1)" ] ||
    advises "there are no fonts: install those of Noto, for example"
command -v gst-launch-1.0 > /dev/null ||
    advises "without GStreamer (its tools, and the plugins base, good and bad) there are no videos of the screen"
command -v pipewire > /dev/null || advises "without PipeWire no program can show the screen to others"
command -v zbarimg > /dev/null || advises "without ZBar (zbar-tools or zbar) no code is read to join a Wi-Fi"

[ -z "$missing" ] || { echo "install.sh: nothing was installed, because of what is missing" >&2; exit 1; }
[ -z "$only_check" ] || { echo "This computer has everything that Plumora cannot do without."; exit 0; }

# may_write <folder>: also one that does not exist yet.
may_write() {
    folder=$1
    while [ ! -d "$folder" ]; do folder=$(dirname "$folder"); done
    [ -w "$folder" ]
}
may_write "$prefix/lib/plumora" || { echo "install.sh: you may not write to $prefix" >&2; exit 1; }
# Not every login screen looks into another folder than this one.
sessions=/usr/share/wayland-sessions
may_write $sessions || {
    sessions=$prefix/share/wayland-sessions
    advises "nobody may write to /usr here, so the session goes to $sessions: not every login screen looks there"
}

list=$prefix/lib/plumora/installed
# The files, each with its new place, and then the folders that are not there yet.
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$here" && find bin lib share ! -type d) | grep -v '^share/wayland-sessions/' > "$work/files"
{ sed "s|^|$prefix/|" "$work/files"; echo "$sessions/plumora.desktop"; } > "$work/list"
while IFS= read -r file; do
    { [ ! -e "$file" ] && [ ! -L "$file" ]; } || grep -qxF "$file" "$list" 2> /dev/null || {
        echo "install.sh: $file is there already, and not from here. Nothing was installed" >&2
        exit 1
    }
done < "$work/list"
# An older one goes first. What each person has set stays.
[ ! -e "$list" ] || sh "$here/uninstall.sh" --prefix "$prefix" > /dev/null
{
    (cd "$here" && find bin lib share -type d ! -path share/wayland-sessions) | sed "s|^|$prefix/|"
    for folder in "$prefix" "$sessions"; do
        while [ "$folder" != / ]; do echo "$folder"; folder=$(dirname "$folder"); done
    done
} | sort -u | while IFS= read -r folder; do [ -d "$folder" ] || echo "$folder/"; done > "$work/folders"

# The list comes first, so that at no moment there is something that nobody can remove.
trap 'rm -rf "$work"; echo "install.sh: this did not work, and is taken back" >&2
    sh "$here/uninstall.sh" --prefix "$prefix"; exit 1' EXIT
trap 'exit 1' INT TERM HUP
mkdir -p "$prefix/lib/plumora"
cat "$work/folders" "$work/list" > "$list"
while IFS= read -r folder; do mkdir -p "$folder"; done < "$work/folders"
while IFS= read -r file; do cp -P "$here/$file" "$prefix/$file"; done < "$work/files"
sed "s|^Exec=.*|Exec=$prefix/bin/plumora-session|" "$here/share/wayland-sessions/plumora.desktop" \
    > "$sessions/plumora.desktop"
# greetd may look for programs in other folders than this one.
sed "s|^command = .*|command = \"$prefix/bin/plumora-greeter\"|" "$here/share/doc/plumora-greeter/config.toml" \
    > "$prefix/share/doc/plumora-greeter/config.toml"
trap - EXIT INT TERM HUP
rm -rf "$work"
echo "Plumora is in $prefix. The login screen lists it as Plumora."
echo "It has a login screen too, for greetd: $prefix/share/doc/plumora-greeter/greeter.md says how to switch it on."
echo "To remove it: sh $prefix/lib/plumora/uninstall.sh"
