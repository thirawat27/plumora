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
    echo "--- what one can type and click with:"; grep '^[NH]:' /proc/bus/input/devices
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
gone() { ! pgrep plumora; }
# Login screens wait for this too: the driver of the screen may come after everything else.
has_screen() { [ "$(loginctl show-seat seat0 --property=CanGraphical --value)" = yes ]; }
# click <across> <down>: in thousandths of the screen, and as slowly as a hand. Libinput takes a button that goes up and
# down again within a few milliseconds for a worn out one.
click() {
    ask move "$1" "$2"; sleep 0.04
    ask down left; sleep 0.04
    ask up left; sleep 0.04
}

# A check that cannot run must not look like one that has passed.
for program in busctl chvt find foot journalctl loginctl pgrep pkill ps runuser systemctl systemd-socket-activate wayland-info xterm; do
    command -v $program > /dev/null || fail "the machine has no $program"
done

. /etc/os-release
step "install on $PRETTY_NAME"
package=$(ls $given/plumora*.deb $given/plumora*.rpm $given/plumora*.pkg.tar.zst 2> /dev/null)
# What is there. systemd itself writes beside its keys, under another name first, whenever it likes.
files() { find /usr /etc -xdev ! -path '/etc/systemd/.import-pubring.*' | sort; }
before=$(files)
# put <package>, take <name>: install and remove it.
put() {
    case $1 in
    *.deb) dpkg --install "$1" ;;
    # rpm 6 takes no package without a signature. Only a release has one.
    *.rpm) rpm --install --nosignature "$1" ;;
    *) pacman --upgrade --noconfirm "$1" ;;
    esac > /tmp/install.log 2>&1 || { cat /tmp/install.log; fail "$1 does not install"; }
}
take() {
    case $package in
    *.deb) dpkg --purge "$1" ;;
    *.rpm) rpm --erase "$1" ;;
    *) pacman --remove --noconfirm "$1" ;;
    esac > /tmp/remove.log 2>&1 || { cat /tmp/remove.log; fail "$1 does not go"; }
}
put "$package"
[ "$(plumora-session --version)" = "plumora $(cat $given/version)" ] || fail "it has another version"
lacks=$(while read -r file; do [ -x "/usr/$file" ] || echo "$file"; done < $given/programs)
[ -z "$lacks" ] || fail "the package lacks $lacks"
[ -e /usr/share/plumora/words/de.po ] || fail "the package lacks the languages"

# A page that tells what happens to it. No other server is on every distribution.
cat > /tmp/page.sh <<'END'
read -r _ path _
while read -r line && [ "${#line}" -gt 1 ]; do :; done
[ "$path" = / ] || echo "$path" >> /tmp/page.log
answer='<!doctype html><title>A page</title><body style="background: #dff5e3; font: 24px sans-serif"><p>It works.
<script>const tell = what => fetch("/" + what); tell("open"); onclick = () => tell("click"); onkeydown = event => tell(event.key)</script>'
printf 'HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: %d\r\nConnection: close\r\n\r\n%s' "${#answer}" "$answer"
END
systemd-socket-activate --listen=127.0.0.1:8000 --accept --inetd sh /tmp/page.sh 2> /dev/null &
mkdir /tmp/profile
cat > /tmp/profile/user.js <<'END'
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.preonboarding.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("termsofuse.bypassNotification", true);
END
chown -R plum /tmp/profile
# This runs in a terminal: it writes down what is typed, and how large the terminal is whenever that changes.
cat > /tmp/typed.sh <<'END'
trap 'stty size > "/tmp/$1.size"' WINCH
stty size > "/tmp/$1.size"
printf 'Type a word: '
while ! read -r word; do :; done
echo "$word" > "/tmp/$1.word"
while :; do sleep 0.1; done
END

# One of the programs that start with the login.
# Nobody answers the questions of the first login here.
as_plum sh -c 'mkdir -p ~plum/.local/state/plumora; touch ~plum/.local/state/plumora/welcomed'
as_plum sh -c 'mkdir -p ~plum/.config/autostart; cat > ~plum/.config/autostart/try.desktop' <<'END'
[Desktop Entry]
Type=Application
Name=Try
Exec=touch /tmp/with-login
END

# log_in <the window manager that has to come>
log_in() {
    systemctl start plumora-login.service || fail "the login does not start"
    until_so 20 has_socket || fail "there is no Wayland socket"
    display=$(socket)
    until_so 5 on_screen wayland-info || fail "no program can come to it"
    on_screen wayland-info | grep -q "wl_output" || fail "there is no screen"
    until_so 5 knows_screen || fail "the services do not know of the screen"
    until_so 10 has_started || fail "the programs of the login do not start"
    rm /tmp/with-login
    # The kernel keeps only the first 15 letters of a name.
    pgrep -x "$(echo "$1" | cut -c 1-15)" > /dev/null || fail "$1 is not at work"
}
on_screen() { as_plum env WAYLAND_DISPLAY="$display" "$@"; }
surroundings() { as_plum systemctl --user show-environment; }
has_started() { [ -e /tmp/with-login ]; }
knows_screen() { surroundings | grep -qx "WAYLAND_DISPLAY=$display"; }

log_out() {
    pkill -TERM -x plumora-session
    until_so 10 gone || fail "it does not end"
    [ -z "$(socket)" ] || fail "its socket is still there"
    until_so 5 sh -c '! systemctl is-active --quiet plumora-login.service'
    [ "$(systemctl show --property=ExecMainStatus --value plumora-login.service)" = 0 ] || fail "it did not end well"
}

# use_programs <name of the pictures>: programs for Wayland and for X11, each with the keyboard and the mouse.
use_programs() {
    x11=$(surroundings | sed -n 's/^DISPLAY=//p')
    [ -n "$x11" ] || fail "programs for X11 have no place"
    rm -f /tmp/*.size /tmp/*.word /tmp/page.log

    on_screen foot --window-size-pixels=700x500 sh /tmp/typed.sh foot > /tmp/foot.log 2>&1 &
    until_so 20 test -s /tmp/foot.size || fail "the terminal does not start: $(cat /tmp/foot.log)"
    sleep 1
    for key in p l u m ret; do ask key $key; done
    until_so 5 grep -qx plum /tmp/foot.word || fail "nothing can be typed in the terminal"
    ask shot "$1-terminal"
    small=$(cat /tmp/foot.size)
    # Two clicks on its title, and two more: it fills the screen and comes back.
    click 500 180; click 500 180
    until_so 5 sh -c "[ \"\$(cat /tmp/foot.size)\" != '$small' ]" || { ask shot "$1-failed"; fail "the title does not react"; }
    sleep 0.6
    click 500 20; click 500 20
    until_so 5 sh -c "[ \"\$(cat /tmp/foot.size)\" = '$small' ]" || { ask shot "$1-failed"; fail "the window does not come back"; }

    as_plum env DISPLAY="$x11" xterm -geometry 80x24+0+0 -e sh /tmp/typed.sh xterm > /tmp/xterm.log 2>&1 &
    until_so 20 test -s /tmp/xterm.size || fail "a program for X11 does not start: $(cat /tmp/xterm.log)"
    sleep 1
    for key in x 1 1 ret; do ask key $key; done
    until_so 5 grep -qx x11 /tmp/xterm.word || fail "nothing can be typed in a program for X11"

    browser=$(command -v firefox || command -v firefox-esr) || fail "the machine has no Firefox"
    on_screen "$browser" --new-instance --profile /tmp/profile --width 900 --height 600 http://127.0.0.1:8000/ \
        > /tmp/firefox.log 2>&1 &
    until_so 90 grep -qx /open /tmp/page.log || fail "Firefox shows no page: $(tail -n 5 /tmp/firefox.log)"
    sleep 3
    click 500 500
    until_so 10 grep -qx /click /tmp/page.log || { ask shot "$1-failed"; fail "Firefox does not hear the mouse"; }
    ask key w
    until_so 10 grep -qx /w /tmp/page.log || fail "Firefox does not hear the keyboard"
    ask shot "$1-programs"

    # Each time the next one below gets the keyboard.
    for program in firefox xterm foot; do
        ask key alt-f4
        until_so 15 sh -c "! pgrep $program" || { ask shot "$1-failed"; fail "$program does not close"; }
        sleep 0.5
    done
}

# Nothing draws in three dimensions here, so the plain window manager has to come by itself.
step "log in"
until_so 20 has_screen || fail "the computer has no screen"
log_in luminus-plain

step "look at the titles"
until_so 5 pgrep -x plumora-frames || fail "nobody draws the titles"
on_screen wayland-info > /tmp/offers || fail "no program can come to it"
! grep -q plumora_frames /tmp/offers || fail "every program may draw titles"

step "look at the bar"
until_so 5 pgrep -x plumora-bar || fail "there is no bar"
sleep 4 # the first picture takes a while without a graphics card
ask shot plain

step "change a setting with the command, and hear of it"
on_screen plumora events > /tmp/events 2>&1 &
sleep 0.5
on_screen plumora setting look.dark on || fail "the command changes nothing"
until_so 5 grep -qxF '{"event":"setting","name":"look.dark","value":true}' /tmp/events || fail "nobody hears of the change"
sleep 2
ask shot dark
as_plum sed -i 's/^dark = true/dark = false/' /home/plum/.config/plumora/settings.toml
until_so 5 grep -qF '"value":false}' /tmp/events || fail "nobody hears of the file"
pkill -f "plumora events"
on_screen plumora setting look.dark usual

step "measure how long it takes to draw"
on_screen plumora trace 6 > /tmp/trace 2>&1 &
sleep 1
for across in 60 300 150 300 60; do ask move $across 950; sleep 0.6; done
wait $! || fail "it cannot be measured: $(cat /tmp/trace)"
cat /tmp/trace
grep -q "^plumora-bar" /tmp/trace || fail "the bar has not been measured"

# Whatever crashes, the others go on, and it is back within two seconds.
# Only the oldest of a name counts: a new one of the window manager is on its way to become another program, such as
# Xwayland.
parts="luminus-plain plumora-frames plumora-desk plumora-bar plumora-daemon"
pids() { for part in $parts; do [ "$part" = "$1" ] || pgrep -o -x "$part"; done; }
for part in plumora-frames plumora-desk plumora-bar plumora-daemon; do
    step "crash $part"
    old=$(pgrep -x $part) || fail "$part is not there"
    others=$(pids $part)
    pkill -KILL -x $part
    until_so 2 sh -c "pgrep -x $part | grep -vx '$old'" || fail "$part does not come back"
    [ "$(pids $part)" = "$others" ] || fail "$part has taken others along"
done
until_so 5 on_screen plumora setting look.dark on || fail "the new daemon does not answer"
on_screen plumora setting look.dark usual
sleep 3
! grep -q "left out" /tmp/session.log || fail "a part of the desktop does not stay"

step "look for the place where programs put their icons"
watcher=org.kde.StatusNotifierWatcher
has_place() {
    as_plum busctl --user get-property $watcher /StatusNotifierWatcher $watcher IsStatusNotifierHostRegistered |
        grep -qx "b true"
}
until_so 5 has_place || fail "programs find no place for their icons"

step "use the bar"
# has_programs <names>: which ones the bar always has.
has_programs() { [ "$(on_screen plumora setting bar.programs)" = "$1" ]; }
on_screen plumora setting bar.programs browser,terminal || fail "the bar takes no other programs"
sleep 2
# The first one to the place of the second.
ask move 111 950; sleep 0.3
ask down left; sleep 0.3
for across in 120 130 140 150 155; do ask move $across 950; sleep 0.2; done
ask up left
until_so 5 has_programs terminal,browser || { ask shot bar-failed; fail "programs cannot be pulled to another place"; }
sleep 2
# The second line of its menu takes it from the bar.
ask move 111 950; sleep 0.3
ask down right; sleep 0.04
ask up right; sleep 2
ask shot bar-menu
for key in down down ret; do ask key $key; sleep 0.2; done
until_so 5 has_programs browser || { ask shot bar-failed; fail "the menu does not hear the keyboard"; }
on_screen plumora setting bar.programs usual

step "use programs"
use_programs plain

step "go to another console and back"
ask key ctrl-alt-f2
until_so 5 sh -c '[ "$(cat /sys/class/tty/tty0/active)" = tty2 ]' || fail "Ctrl+Alt+F2 does nothing"
chvt 1
until_so 5 sh -c '[ "$(cat /sys/class/tty/tty0/active)" = tty1 ]' || fail "it does not come back"
sleep 0.5
on_screen wayland-info > /dev/null || fail "it has not lived through it"

step "log out"
log_out

step "log in again, with blur and shadows drawn by the processor"
systemctl set-environment WLR_RENDERER_ALLOW_SOFTWARE=1
log_in luminus
until_so 5 pgrep -x plumora-bar || fail "there is no bar"
sleep 5
ask shot effects

# With nothing open: what each process has for itself, and its part of what it shares.
step "measure the memory"
until_so 60 sh -c '[ "$(ps -o etimes= -C luminus | tr -d " ")" -ge 45 ]' || fail "the window manager has gone"
memory=0
for process in $(pgrep -u plum); do
    size=$(awk '/^Pss:/ { print $2 }' "/proc/$process/smaps_rollup" 2> /dev/null)
    [ -n "$size" ] || continue
    echo "$((size / 1024)) MB $(cat "/proc/$process/comm")"
    memory=$((memory + size))
done
echo "memory of the desktop: $((memory / 1024)) MB"

step "use programs again"
use_programs effects
log_out

step "log in on the login screen"
put "$(find $given/greeter -type f)"
settings=/etc/greetd/config.toml
# The user that the distribution has made for it. Everything else is as docs/greeter.md says.
guard=$(sed -n 's/^user *= *"\(.*\)".*/\1/p' $settings | tail -n 1)
id "$guard" > /dev/null || fail "the distribution has no user for the login screen: $(cat $settings)"
cp $settings /tmp/greetd.before
printf '[terminal]\nvt = 1\n[default_session]\ncommand = "plumora-greeter"\nuser = "%s"\n' "$guard" > $settings
install -d -o "$guard" -m 700 /var/lib/plumora-greeter
is_asked() { pgrep -u "$guard" -x plumora-greeter; }
greeter_fails() { ask shot greeter-failed; systemctl status --no-pager --lines 40 greetd; fail "$*"; }
systemctl start greetd || greeter_fails "greetd does not start"
until_so 20 is_asked || greeter_fails "there is no login screen"
sleep 5
ask shot greeter
for key in w r o n g ret; do ask key $key; sleep 0.05; done
sleep 6
ask shot greeter-wrong
! pgrep -u plum -x plumora-session || greeter_fails "a wrong password is good enough"
for key in p l u m o r a minus t e s t ret; do ask key $key; sleep 0.05; done
until_so 30 pgrep -u plum -x plumora-bar || greeter_fails "the password is not good enough"
until_so 10 sh -c "! pgrep -x plumora-greeter" || greeter_fails "the login screen stays"
sleep 3
ask shot greeter-in
pkill -TERM -u plum -x plumora-session
until_so 20 is_asked || greeter_fails "the login screen does not come back"
systemctl stop greetd
until_so 10 gone || greeter_fails "the login screen does not end"
cp /tmp/greetd.before $settings
take plumora-greeter

step "remove"
take plumora
after=$(files)
[ "$before" = "$after" ] || {
    # Not every distribution has diff. What is gone stands at the left, what is new further right.
    echo "$before" > /tmp/before; echo "$after" > /tmp/after; comm -3 /tmp/before /tmp/after
    fail "removing leaves something behind, or takes something along"
}
step "everything has passed"
ask passed
