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
    # A package fits only the version whose libraries it was built with.
    case " $ID ${ID_LIKE:-} " in
    *" ubuntu "*)
        [ "$ID ${VERSION_ID:-}" = "ubuntu 26.04" ] || [ "${UBUNTU_CODENAME:-}" = resolute ] || other
        name='plumora_.*-ubuntu26\.04_amd64\.deb' with=apt ;;
    *" debian "*)
        [ "$ID ${VERSION_ID:-}" = "debian 13" ] || [ "${DEBIAN_CODENAME:-}" = trixie ] || other
        name='plumora_[0-9.]*_amd64\.deb' with=apt
        [ "$machine" != aarch64 ] || name='plumora_[0-9.]*_arm64\.deb' machine=x86_64 ;;
    *" arch "*) name='plumora-.*-x86_64\.pkg\.tar\.zst' with=pacman ;;
    *" fedora "*)
        [ "$ID ${VERSION_ID:-}" = "fedora 44" ] || other
        name='plumora-.*\.fc44\.x86_64\.rpm' with=dnf ;;
    *" opensuse-tumbleweed "*) name='plumora-.*\.tw\.x86_64\.rpm' with=zypper ;;
    *) other ;;
    esac
    [ "$machine" = x86_64 ] || stop "there is no package of ${PRETTY_NAME:-$ID} for $machine. $steps"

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
    [ -n "$file" ] || stop "the newest release has no package for ${PRETTY_NAME:-$ID}. $releases"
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
    stop "there is no package for ${PRETTY_NAME:-$ID} yet, only for Debian 13, Ubuntu 26.04, Arch, Fedora 44 and openSUSE Tumbleweed. $steps"
}

main "$@"
