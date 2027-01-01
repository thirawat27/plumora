#!/bin/sh
# Runs as root in a container of a distribution of which there is no virtual machine:
# anywhere.sh <package> <its version>
# It installs the archive for all distributions, or the package of Alpine, starts the desktop without a screen, and
# removes it again.
set -eu
unset LD_LIBRARY_PATH
package=$1 version=$2
[ -e /.dockerenv ] || { echo "this is not a container" >&2; exit 1; }
. /etc/os-release
export HOME=/tmp/home XDG_CACHE_HOME=/tmp/home/.cache LC_ALL=C.UTF-8 XDG_RUNTIME_DIR=/tmp/run WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1
fail() { echo "FAILED on $PRETTY_NAME: $*" >&2; [ ! -e /tmp/log ] || tail -n 40 /tmp/log >&2; exit 1; }
step() { echo "$PRETTY_NAME: $*"; }

# The drivers and the few things that every computer with a desktop has, by the names that they have here.
{ case $ID in
# The picture of Linux Mint says that it is the Ubuntu below it.
debian | devuan | linuxmint | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    apt-get -qq update && apt-get -qq -y --no-install-recommends install dbus fonts-noto-core libegl1 libgbm1 \
        libgles2 libudev1 libvulkan1 mesa-vulkan-drivers procps xkb-data xwayland xz-utils ;;
almalinux) dnf -q -y --setopt=install_weak_deps=False install dbus-daemon dbus-tools diffutils findutils \
    google-noto-sans-fonts libglvnd-egl libglvnd-gles mesa-dri-drivers mesa-libEGL mesa-libgbm mesa-vulkan-drivers \
    procps-ng systemd-libs tar vulkan-loader xkeyboard-config xorg-x11-server-Xwayland xz ;;
opensuse-leap) zypper --non-interactive install --no-recommends dbus-1 dbus-1-daemon dbus-1-tools diffutils findutils \
    google-noto-sans-fonts libgbm1 libglvnd libudev1 libvulkan1 libvulkan_lvp Mesa-dri Mesa-libEGL1 procps tar \
    xkeyboard-config xwayland xz ;;
manjaro | cachyos) pacman-key --init && pacman-key --populate && pacman -Syu --noconfirm --needed dbus diffutils \
    findutils libglvnd mesa noto-fonts procps-ng systemd-libs tar vulkan-icd-loader vulkan-swrast xkeyboard-config \
    xorg-xwayland xz ;;
void) xbps-install -Syu xbps && xbps-install -yu && xbps-install -y dbus eudev-libudev findutils libgbm libglvnd \
    mesa mesa-dri mesa-vulkan-lavapipe noto-fonts-ttf procps-ng tar vulkan-loader xkeyboard-config \
    xorg-server-xwayland xz ;;
alpine) apk add --no-cache coreutils findutils procps-ng ;;
*) echo "nobody knows how to install something on $ID"; false ;;
esac; } > /tmp/log 2>&1 || fail "it cannot be made ready"

mkdir -m 700 /tmp/given $HOME $XDG_RUNTIME_DIR
# Nobody answers the questions of the first login here.
mkdir -p "$HOME/.local/state/plumora"; touch "$HOME/.local/state/plumora/welcomed"
machine=$(uname -m)
case $ID/$machine in
alpine/*) loader=/lib/ld-musl-$machine.so.1 ;;
*/aarch64) loader=/lib/ld-linux-aarch64.so.1 ;;
*) loader=/lib64/ld-linux-x86-64.so.2 ;;
esac
everything() {
    find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /tmp -o -path /run \) -prune -o -print | sort
}

# is_theirs <library>: something of the system needs it too, and loads that of the system before ours. That one is newer.
is_theirs() {
    sed -n 's/^[[:space:]]*.* => \(.*\) (0x.*/\1/p' /tmp/loads | grep -v "^$prefix/" | while read -r file; do
        [ "${file##*/}" = "$1" ] || ! grep -qF "$1" "$file" || echo "$file"
    done | grep -q .
}

# whole <prefix>: every library that a program loads is found, and ours are used instead of those of the system.
whole() {
    prefix=$1
    [ "$("$1/bin/plumora-session" --version)" = "plumora $version" ] || fail "it has another version"
    "$1/bin/plumora" --help > /dev/null || fail "the command does not start"
    lacks=$(while read -r file; do [ -x "$1/$file" ] || echo "$file"; done < "$(dirname "$package")/programs")
    [ -z "$lacks" ] || fail "the package lacks $lacks"
    for file in "$1"/bin/plumora* "$1"/lib/plumora/luminus* "$1"/lib/plumora/plumora-* "$1"/lib/plumora/lib/*; do
        "$loader" --list "$file" > /tmp/loads 2>&1 || fail "$file: $(cat /tmp/loads)"
        ! grep 'not found' /tmp/loads || fail "$file lacks a library"
        sed -n 's/^[[:space:]]*\(.*\) => \(.*\) (0x.*/\1 \2/p' /tmp/loads | while read -r name place; do
            [ ! -e "$1/lib/plumora/lib/$name" ] || case $(realpath "$place") in
            "$1"/*) ;;
            *) is_theirs "$name" || fail "$file takes $place" ;;
            esac
        done
    done
    program=$(sed -n 's/^Exec=//p' /usr/share/wayland-sessions/plumora.desktop)
    [ "$program" = "$1/bin/plumora-session" ] || [ "$1/bin/$program" = /usr/bin/plumora-session ] ||
        fail "the login screen starts $program"
}

# drivers <prefix>: those of the screen come late, into a program that has already loaded our libraries. They must be
# content with them: without a screen nothing else here would tell.
drivers() {
    find -L /usr/lib* -maxdepth 4 -type f \( -name '*_dri.so' -o -name 'libgallium*.so*' -o -name 'dri_gbm.so' \
        -o -name 'libEGL_mesa.so.*' -o -name 'libGLX_mesa.so.*' -o -name 'libvulkan_*.so' -o -name 'libgbm.so.*' \) \
        > /tmp/drivers
    [ -s /tmp/drivers ] || fail "it has no drivers"
    while read -r driver; do
        LD_LIBRARY_PATH=$1/lib/plumora/lib LD_BIND_NOW=1 LD_WARN=1 LD_TRACE_LOADED_OBJECTS=1 "$loader" "$driver" 2>&1 |
            grep -E 'not found|undefined symbol' | sed "s|^|$driver: |"
    done < /tmp/drivers | sort -u > /tmp/lacks
    [ ! -s /tmp/lacks ] || { head -n 20 /tmp/lacks; fail "our libraries are too old for the drivers"; }
}

# at_work <program>: the kernel keeps only the first 15 letters of a name.
at_work() { pgrep -x "$(echo "$1" | cut -c 1-15)" > /dev/null; }
# starts <prefix>: the whole desktop, as the login screen does it.
starts() {
    dbus-run-session -- sh -c 'echo $$ > /tmp/session; exec "$0"' "$1/bin/plumora-session" > /tmp/log 2>&1 &
    whole=$!
    left=100
    until [ -n "$(find $XDG_RUNTIME_DIR -name 'wayland-?')" ] && at_work plumora-bar; do
        left=$((left - 1))
        [ $left -gt 0 ] && kill -0 $whole 2> /dev/null || fail "the desktop does not start"
        sleep 0.2
    done
    sleep 6
    for program in plumora-daemon plumora-frames plumora-bar; do
        at_work $program || fail "$program is not at work"
    done
    ! grep -E 'has ended|left out|cannot' /tmp/log || fail "a part of the desktop does not stay"
    step "at work: $(pgrep -l 'luminus|plumora' | cut -d' ' -f2 | tr '\n' ' ')"
    kill "$(cat /tmp/session)"
    wait $whole || fail "it does not end well"
}

if [ "$ID" = alpine ]; then
    step "install"
    apk add --allow-untrusted --no-cache "$package" > /tmp/log 2>&1 || fail "it does not install"
    whole /usr
    starts /usr
    step "remove"
    apk del plumora > /tmp/log 2>&1 || fail "it does not go"
    left=$(everything | grep -i plumora) || true
    [ -z "$left" ] || fail "removing leaves something behind: $left"
    step "everything has passed"
    exit 0
fi

tar -xf "$package" -C /tmp/given --no-same-owner
given=$(echo /tmp/given/plumora-*)
everything > /tmp/before
step "install"
sh "$given/install.sh" || fail "it does not install"
whole /usr/local
drivers /usr/local
starts /usr/local

step "install over it, in another folder, and not over what belongs to others"
sh "$given/install.sh" > /dev/null 2>&1 || fail "it does not install over itself"
whole /usr/local
sh /usr/local/lib/plumora/uninstall.sh > /dev/null
everything | cmp -s /tmp/before - || { everything | comm -3 /tmp/before -; fail "removing leaves something behind"; }
touch /usr/local/bin/plumora
! sh "$given/install.sh" > /tmp/log 2>&1 || fail "it takes the place of a file of others"
rm /usr/local/bin/plumora
everything | cmp -s /tmp/before - || fail "it leaves something although it was not installed"
sh "$given/install.sh" --prefix /opt/of/plumora > /dev/null 2>&1 || fail "it does not install in another folder"
whole /opt/of/plumora
starts /opt/of/plumora
touch /opt/of/mine

step "remove"
sh /opt/of/plumora/lib/plumora/uninstall.sh > /dev/null || fail "it does not go"
[ -e /opt/of/mine ] || fail "removing takes something along that belongs to others"
rm -r /opt/of
everything > /tmp/after
cmp -s /tmp/before /tmp/after || { comm -3 /tmp/before /tmp/after; fail "removing leaves something behind"; }
step "everything has passed"
