#!/bin/sh
# What differs between the distributions: system.sh kind | system.sh install <build | try>... | system.sh add <package>
# `kind` says how the one in which this runs makes its packages. `install` installs what package/needs lists for it, and
# `add` a package of our own with everything that this one cannot do without.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. /etc/os-release
case " $ID ${ID_LIKE:-} " in
*" debian "*) kind=debian ;;
*" arch "*) kind=arch ;;
*" fedora "*) kind=fedora ;;
*) echo "there is no package for $ID yet" >&2; exit 1 ;;
esac

case ${1:-} in
kind) echo $kind; exit 0 ;;
install)
    shift
    needs=
    for purpose; do
        needs="$needs $(grep -v '^#' "$here/needs/$kind-$purpose")"
    done ;;
add) [ -f "${2:-}" ] || { echo "there is no package ${2:-}" >&2; exit 1; }
    needs=$(realpath "$2") ;;
*) sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
esac

# The names are words without spaces. Each line hangs on the one before it, for `set -e` does not count in front of `||`.
# shellcheck disable=SC2086
{ case $kind-$1 in
debian-*)
    export DEBIAN_FRONTEND=noninteractive
    apt-get --quiet=2 update && apt-get --quiet=2 --yes --no-install-recommends install $needs &&
        rm -rf /var/lib/apt/lists/* ;;
arch-add) pacman -Sy --noconfirm && pacman -U --noconfirm --noprogressbar $needs ;;
arch-*) pacman -Syu --noconfirm --needed --noprogressbar $needs && rm -rf /var/cache/pacman/pkg/* ;;
fedora-*)
    dnf --quiet install --assumeyes --setopt=install_weak_deps=False $needs && dnf --quiet clean all ;;
esac; } > /tmp/install.log 2>&1 || { tail -n 40 /tmp/install.log >&2; exit 1; }
rm /tmp/install.log
