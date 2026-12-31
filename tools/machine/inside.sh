#!/bin/sh
# Runs as root in the virtual machine: it installs the package, logs in, looks around, logs out and removes it again.
# `cargo plumora machine` gives it to the machine and answers what it asks for.
set -u
given=/run/given
exec 3<> /dev/virtio-ports/plumora

# ask <word>...: has the computer around the machine do something, such as `shot name`, `key ctrl-alt-f2` or `passed`.
ask() {
    echo "$*" >&3
    read -r answer <&3
    [ "$answer" = ok ] || fail "the computer says: $answer"
}
fail() {
    echo "FAILED: $*"
    echo "--- the session:"; tail -n 60 /tmp/session.log
    echo "--- the system:"; journalctl --boot --no-pager --lines 60 --priority warning
    echo "failed $*" >&3
    read -r answer <&3
    poweroff --force
    exit 1
}
step() { echo "$(cut -d' ' -f1 /proc/uptime) $*"; }
# until <seconds> <command>...
until_so() {
    tries=$(($1 * 10)); shift
    while ! "$@" > /dev/null 2>&1; do
        tries=$((tries - 1))
        [ $tries -gt 0 ] || return 1
        sleep 0.1
    done
}
as_plum() { runuser -u plum -- env XDG_RUNTIME_DIR="/run/user/$(id -u plum)" "$@"; }
socket() { as_plum sh -c 'ls "$XDG_RUNTIME_DIR" | grep -x "wayland-[0-9]*" | head -n 1'; }
has_socket() { [ -n "$(socket)" ]; }
gone() { ! pgrep -x plumora-wm && ! pgrep -x plumora-session && ! pgrep -x plumora-bar && ! pgrep -x plumora-frames; }

# A check that cannot run must not look like one that has passed.
for program in chvt find journalctl pgrep pkill runuser systemctl wayland-info; do
    command -v $program > /dev/null || fail "the machine has no $program"
done

. /etc/os-release
step "install on $PRETTY_NAME"
package=$(ls $given/plumora*.deb $given/plumora*.rpm $given/plumora*.pkg.tar.zst 2> /dev/null)
before=$(find /usr /etc -xdev | sort)
case $package in
*.deb) dpkg --install "$package" ;;
# rpm 6 takes no package without a signature. Only a release has one.
*.rpm) rpm --install --nosignature "$package" ;;
*) pacman --upgrade --noconfirm "$package" ;;
esac > /tmp/install.log 2>&1 || { cat /tmp/install.log; fail "the package does not install"; }
[ "$(plumora-session --version)" = "plumora $(cat $given/version)" ] || fail "it has another version"

step "log in"
systemctl start plumora-login.service || fail "the login does not start"
until_so 20 has_socket || fail "there is no Wayland socket"
display=$(socket)
until_so 5 as_plum env WAYLAND_DISPLAY="$display" wayland-info || fail "no program can come to it"
as_plum env WAYLAND_DISPLAY="$display" wayland-info | grep -q "wl_output" || fail "there is no screen"
until_so 5 sh -c 'runuser -u plum -- env XDG_RUNTIME_DIR=/run/user/$(id -u plum) systemctl --user show-environment |
    grep -qx "WAYLAND_DISPLAY='"$display"'"' || fail "the services do not know of the screen"

step "look at the titles"
until_so 5 pgrep -x plumora-frames || fail "nobody draws the titles"
as_plum env WAYLAND_DISPLAY="$display" wayland-info > /tmp/offers || fail "no program can come to it"
! grep -q plumora_frames /tmp/offers || fail "every program may draw titles"

step "look at the bar"
until_so 5 pgrep -x plumora-bar || fail "there is no bar"
sleep 4 # the first picture takes a while without a graphics card
bar=$(pgrep -x plumora-bar)
ask shot session
pkill -KILL -x plumora-bar
until_so 5 sh -c 'pgrep -x plumora-bar | grep -vx "'"$bar"'"' || fail "the bar does not come back"
sleep 3
! grep -q "left out" /tmp/session.log || fail "the bar or the titles do not stay"

step "go to another console and back"
ask key ctrl-alt-f2
until_so 5 sh -c '[ "$(cat /sys/class/tty/tty0/active)" = tty2 ]' || fail "Ctrl+Alt+F2 does nothing"
chvt 1
until_so 5 sh -c '[ "$(cat /sys/class/tty/tty0/active)" = tty1 ]' || fail "it does not come back"
sleep 0.5
as_plum env WAYLAND_DISPLAY="$display" wayland-info > /dev/null || fail "it has not lived through it"

step "log out"
pkill -TERM -x plumora-session
until_so 10 gone || fail "it does not end"
[ -z "$(socket)" ] || fail "its socket is still there"
until_so 5 sh -c '! systemctl is-active --quiet plumora-login.service'
[ "$(systemctl show --property=ExecMainStatus --value plumora-login.service)" = 0 ] || fail "it did not end well"

step "remove"
case $package in
*.deb) dpkg --purge plumora ;;
*.rpm) rpm --erase plumora ;;
*) pacman --remove --noconfirm plumora ;;
esac > /tmp/remove.log 2>&1 || { cat /tmp/remove.log; fail "the package does not go"; }
after=$(find /usr /etc -xdev | sort)
[ "$before" = "$after" ] || {
    echo "$before" > /tmp/before; echo "$after" > /tmp/after; diff /tmp/before /tmp/after
    fail "removing leaves something behind, or takes something along"
}
step "everything has passed"
ask passed
