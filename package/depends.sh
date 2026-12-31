#!/bin/sh
# What a package needs from the distribution: depends.sh list <package>, or depends.sh install <file with that list>
set -eu
kind=$(sh "$(dirname "$0")/system.sh" kind)
case $1-$kind in
list-debian) dpkg-deb --field "$2" Depends | sed 's/, */\n/g' ;;
list-fedora | list-suse) rpm --query --requires --package "$2" | grep -v '^rpmlib(' ;;
list-arch) tar -xOf "$2" .PKGINFO | sed -n 's/^depend = //p' ;;
install-*)
    set -- "$2"
    { case $kind in
    debian)
        apt-get --quiet=2 update &&
        DEBIAN_FRONTEND=noninteractive apt-get --quiet=2 --yes --no-install-recommends satisfy "$(paste -sd, "$1")" &&
        rm -rf /var/lib/apt/lists/* ;;
    fedora) tr '\n' '\0' < "$1" | xargs -0 dnf --quiet install --assumeyes --setopt=install_weak_deps=False ;;
    suse) tr '\n' '\0' < "$1" | xargs -0 zypper --non-interactive install --no-recommends && zypper clean --all ;;
    arch) xargs pacman -S --noconfirm --needed --noprogressbar < "$1" ;;
    esac; } > /tmp/install.log 2>&1 || { tail -n 40 /tmp/install.log >&2; exit 1; }
    rm /tmp/install.log ;;
esac
