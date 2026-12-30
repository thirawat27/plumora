#!/bin/sh
# Installs the newest Plumora, or brings it up to date:
#   curl -fsSL https://thirawat27.github.io/plumora/install.sh | sh
# It finds the package for this system, looks whether it has arrived whole, and gives it to the program that installs
# everything else here: apt, pacman, dnf or zypper. That one asks before it changes anything.
set -eu

releases=https://github.com/thirawat27/plumora/releases
steps=https://github.com/thirawat27/plumora/blob/main/docs/installing.md

stop() {
    echo "Plumora: $1" >&2
    exit 1
}

fetch() { # the address, the file
    if command -v curl > /dev/null; then
        curl --fail --silent --show-error --location --retry 3 --output "$2" "$1"
    elif command -v wget > /dev/null; then
        wget --quiet --tries=3 --output-document="$2" "$1"
    else
        stop "this needs curl or wget"
    fi
}

# All of it is a function, so that nothing happens when only a part of this file arrives.
main() {
    # Another place with the files of a release, for tests.
    from=${PLUMORA_FROM:-$releases/latest/download}
    [ -r /etc/os-release ] || stop "this system does not say what it is. $steps"
    . /etc/os-release
    machine=$(uname -m)
    case $machine in
    x86_64) deb=amd64 ;;
    aarch64) deb=arm64 ;;
    *) stop "there is no package for the processor $machine. $steps" ;;
    esac
    # A package fits only the version whose libraries it was built with. One that is made of another distribution says
    # of which.
    case " $ID ${ID_LIKE:-} " in
    *" ubuntu "*)
        with=apt
        case "${UBUNTU_CODENAME:-${VERSION_CODENAME:-}}" in
        resolute) name="plumora_.*-ubuntu26\.04_$deb\.deb" ;;
        stonking) name="plumora_.*-ubuntu26\.10_$deb\.deb" ;;
        *) other ;;
        esac ;;
    *" debian "*)
        with=apt
        case "${DEBIAN_CODENAME:-${VERSION_CODENAME:-}}" in
        trixie) name="plumora_[0-9.]*_$deb\.deb" ;;
        forky | sid) name="plumora_.*-forky_$deb\.deb" ;;
        *) other ;;
        esac ;;
    *" arch "*) name="plumora-.*-$machine\.pkg\.tar\.zst" with=pacman ;;
    *" fedora "*)
        with=dnf
        case $(rpm --eval %fedora) in
        44) name="plumora-.*\.fc44\.$machine\.rpm" ;;
        45) name="plumora-.*\.fc45\.$machine\.rpm" ;;
        *) other ;;
        esac ;;
    *" opensuse-tumbleweed "*) name="plumora-.*\.tw\.$machine\.rpm" with=zypper ;;
    *" opensuse-leap "*)
        with=zypper
        case ${VERSION_ID:-} in
        16.0) name="plumora-.*\.lp160\.$machine\.rpm" ;;
        16.1) name="plumora-.*\.lp161\.$machine\.rpm" ;;
        *) other ;;
        esac ;;
    *) other ;;
    esac
    # Such as Silverblue and Aeon.
    if [ -e /run/ostree-booted ] || command -v transactional-update > /dev/null; then
        stop "the system of ${PRETTY_NAME:-$ID} comes as a whole and takes no package like this one. $steps"
    fi

    root=
    if [ "$(id -u)" != 0 ]; then
        command -v sudo > /dev/null || stop "this needs sudo, or run it as root"
        root=sudo
    fi

    folder=$(mktemp -d)
    trap 'rm -rf "$folder"' EXIT
    trap 'exit 1' HUP INT TERM
    # apt reads it as somebody else.
    chmod 755 "$folder"
    fetch "$from/SHA256SUMS" "$folder/SHA256SUMS" || stop "the list of the files did not arrive"
    file=$(sed -n "s/^[0-9a-f]\{64\}  \($name\)\$/\1/p" "$folder/SHA256SUMS" | head -n 1)
    [ -n "$file" ] || stop "the newest release has no package for ${PRETTY_NAME:-$ID} on $machine. $releases"
    echo "Plumora: downloading $file"
    fetch "$from/$file" "$folder/$file" || stop "$file did not arrive"
    (cd "$folder" && grep -F "  $file" SHA256SUMS | sha256sum --check --status -) || stop "$file is damaged. Try again"

    # The answers come from the person, not from what is left of this file. Without a terminal nobody can answer.
    yes=
    if (: < /dev/tty) 2> /dev/null; then exec 3< /dev/tty; else
        exec 3< /dev/null
        yes=1
    fi
    # shellcheck disable=SC2086
    case $with in
    apt)
        $root apt-get update <&3
        $root apt-get install ${yes:+--yes} "$folder/$file" <&3 ;;
    pacman)
        # Arch wants the whole system to be new when something is added. What the others install by themselves is named here.
        $root pacman -Syu --needed ${yes:+--noconfirm} networkmanager udisks2 gvfs upower power-profiles-daemon \
            brightnessctl gammastep bubblewrap <&3
        $root pacman -U ${yes:+--noconfirm} "$folder/$file" <&3 ;;
    dnf) $root dnf install ${yes:+--assumeyes} "$folder/$file" <&3 ;;
    zypper) $root zypper ${yes:+--non-interactive} install --allow-unsigned-rpm "$folder/$file" <&3 ;;
    esac
    echo
    echo "Plumora is installed. Log out, and choose \"Plumora\" at the login screen."
    [ -e /etc/systemd/system/display-manager.service ] ||
        echo "This computer has no login screen yet: it needs one first, such as GDM or SDDM."
}

other() {
    stop "there is no package for ${PRETTY_NAME:-$ID} yet, only for Debian 13 and testing, Ubuntu 26.04 and 26.10, Arch,
Fedora 44 and 45, openSUSE Tumbleweed and Leap 16. $steps"
}

main "$@"
