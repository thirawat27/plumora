#!/bin/sh
# What differs between the distributions: system.sh kind | system.sh install <build | test | machine>...
# `kind` says how the one in which this runs makes its packages. `install` installs what package/needs lists for it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. /etc/os-release
case " $ID ${ID_LIKE:-} " in
*" debian "*) kind=debian ;;
*" arch "*) kind=arch ;;
*" fedora "*) kind=fedora ;;
*) echo "there is no package for $ID yet" >&2; exit 1 ;;
esac

[ "$1" != kind ] || { echo $kind; exit 0; }
[ "$1" = install ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
shift
needs=
for purpose; do
    for list in "$here/needs/$kind-$purpose" "$here/needs/$ID-$purpose"; do
        [ ! -e "$list" ] || needs="$needs $(grep -v '^#' "$list")"
    done
done
# The names are words without spaces. Each line hangs on the one before it: `set -e` does not count in front of `||`.
# shellcheck disable=SC2086
case $kind in
debian)
    export DEBIAN_FRONTEND=noninteractive
    apt-get --quiet=2 update &&
    apt-get --quiet=2 --yes --no-install-recommends install $needs &&
    rm -rf /var/lib/apt/lists/* ;;
arch)
    # The container leaves the languages away.
    sed -i '/^NoExtract/d' /etc/pacman.conf &&
    pacman -Syu --noconfirm --needed --noprogressbar $needs &&
    rm -rf /var/cache/pacman/pkg/* ;;
fedora)
    dnf --quiet install --assumeyes --setopt=install_weak_deps=False $needs &&
    dnf --quiet clean all ;;
esac > /tmp/install.log 2>&1 || { tail -n 40 /tmp/install.log >&2; exit 1; }
rm /tmp/install.log
