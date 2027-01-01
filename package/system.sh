#!/bin/sh
# What differs between the distributions: system.sh kind | system.sh install <build | test | machine>...
# `kind` says how the one in which this runs makes its packages. `install` installs what package/needs lists for it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. /etc/os-release
case " $ID ${ID_LIKE:-} " in
# The oldest C library that has everything: what is built here runs on all others.
*" almalinux "*) kind=any ;;
*" debian "*) kind=debian ;;
*" arch "*) kind=arch ;;
*" fedora "*) kind=fedora ;;
*" suse "*) kind=suse ;;
*" alpine "*) kind=alpine ;;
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
# A server that does not answer at once is asked again.
patient() {
    for pause in 5 20; do
        "$@" && return
        sleep $pause
    done
    "$@"
}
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
any)
    dnf --quiet install --assumeyes epel-release dnf-plugins-core &&
    dnf config-manager --set-enabled crb &&
    dnf --quiet install --assumeyes --setopt=install_weak_deps=False $needs &&
    # Its own meson is too old.
    echo "meson==1.13.1 --hash=sha256:a00d772ab99f1388b360f9641563927261b27856f61d0f34e3efee791967acf7" > /tmp/meson &&
    pip3.12 install --quiet --root-user-action=ignore --require-hashes --requirement /tmp/meson &&
    rm /tmp/meson &&
    dnf --quiet clean all ;;
fedora)
    dnf --quiet install --assumeyes --setopt=install_weak_deps=False $needs &&
    dnf --quiet clean all ;;
suse)
    # Without its lists zypper goes on, and only says of every name that it is not found.
    patient zypper --non-interactive refresh &&
    zypper --non-interactive install --no-recommends $needs &&
    zypper clean --all ;;
alpine) apk add --no-cache $needs ;;
esac > /tmp/install.log 2>&1 || { tail -n 40 /tmp/install.log >&2; exit 1; }
rm /tmp/install.log
