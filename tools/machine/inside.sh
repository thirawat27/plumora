#!/bin/sh
# Looks at Plumora from inside of the machine, and asks run.py outside for what only a person can do: `@type`, `@key`
# and `@shot`. The last line is `@passed` or `@failed`.
failed=0
ok() { echo "ok: $1"; }
bad() { echo "BAD: $1"; failed=1; }
check() { # what it is, and a command
    what=$1
    shift
    if said=$("$@" 2>&1); then ok "$what"; else bad "$what: $said"; fi
}
ask() { echo "@$*"; sleep "${pause:-2}"; }
number=$(id -u plum)
person() { runuser -u plum -- env HOME=/home/plum XDG_RUNTIME_DIR="/run/user/$number" WAYLAND_DISPLAY=wayland-0 \
    DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$number/bus" LANG=en_US.UTF-8 "$@"; }
wait_for() { # seconds, and a command
    left=$(($1 * 5))
    shift
    until "$@" >/dev/null 2>&1; do
        left=$((left - 1))
        [ "$left" -gt 0 ] || return 1
        sleep 0.2
    done
}
answers() { person plumora menu && person plumora menu; }
of_session() { tr '\0' '\n' < "/proc/$(pgrep -o -x labwc)/environ" | sed -n "s/^$1=//p"; }
again() { # ends the session; the login begins the next one
    pkill -x labwc
    sleep 2
    wait_for 60 answers && sleep 5
}
sed -n 's/^PRETTY_NAME=//p' /etc/os-release

# It must answer, and not only be there: it starts again when it has ended.
if ! wait_for 90 answers; then
    bad "the desktop does not start"
    ask shot no-desktop
    sort /home/plum/session.log | uniq -c | sort -rn | head -n 40
    journalctl --boot --no-pager | tail -n 60
    echo "@failed"
    systemctl poweroff
    exit 1
fi
sleep 8
first=$(pgrep -o -x plumora)
case $(readlink "/proc/$(pgrep -o -x labwc)/exe") in
/usr/lib/plumora/*) ok "our labwc draws the windows" ;;
*) bad "it is the labwc of the system: $(/usr/lib/plumora/labwc/bin/labwc --version 2>&1)" ;;
esac
check "the session belongs to a seat" sh -c 'loginctl list-sessions --no-legend | grep -q seat0'
messages() { person gdbus call --session --dest org.freedesktop.Notifications --object-path \
    /org/freedesktop/Notifications --method org.freedesktop.Notifications.GetServerInformation | grep -q Plumora; }
check "the desktop shows the messages itself" messages
for program in swayidle wl-paste polkit-mate-aut wireplumber pipewire; do
    check "$program runs" pgrep -u plum "^$program"
done
# Programs open files through it.
portal() { person timeout 20 gdbus call --session --dest org.freedesktop.portal.Desktop --object-path \
    /org/freedesktop/portal/desktop --method org.freedesktop.portal.Settings.ReadOne org.freedesktop.appearance color-scheme; }
check "the portal answers" portal
[ "$failed" = 0 ] || journalctl --boot --no-pager --output=short-monotonic | grep -i portal | tail -n 30
ask shot desktop

# A card goes away when another view opens. So a view that does not open is seen.
card=/run/user/$number/card.png
for view in menu panel overview settings shortcuts emoji; do
    person cp /usr/share/plumora/logo/undora-64.png "$card"
    person plumora card "$card" Card
    sleep 1
    person plumora "$view"
    sleep 1.5
    if [ -e "$card" ]; then bad "$view does not open"; else ok "$view opens"; fi
    ask shot "$view"
done
person plumora emoji
sleep 1

stopped=$(person systemctl --user --failed --no-legend --plain)
if [ -n "$stopped" ]; then bad "parts of the session have stopped: $stopped"; else ok "all parts of the session run"; fi

# Windows of others.
person sh -c 'foot >/dev/null 2>&1 </dev/null & thunar >/dev/null 2>&1 </dev/null & mousepad >/dev/null 2>&1 </dev/null &'
sleep 6
for program in foot mousepad; do check "$program has a window" pgrep -x "$program"; done
check "the file manager has a window" pgrep -i -x thunar
ask shot windows
check "the pictures of the screen" person sh -c 'grim /tmp/picture.png && [ -s /tmp/picture.png ]'
pkill -x foot
pkill -x mousepad
pkill -i -x thunar

# A question of the tools, in the look of Plumora.
printf 'MZ' > /home/plum/program.exe
person sh -c 'undora windows-program /home/plum/program.exe >/dev/null 2>&1 </dev/null &'
sleep 4
check "a question has a window" pgrep -f 'plumora page'
if pgrep -x zenity >/dev/null; then bad "the question comes from Zenity"; pkill -x zenity; fi
ask shot question
pause=2 ask key esc
if pgrep -f 'plumora page' >/dev/null; then bad "Escape does not close a question"; else ok "Escape closes a question"; fi

# The lock: a wrong password and the right one, typed at the keyboard of the machine.
person sh -c 'plumora-lock >/dev/null 2>&1 </dev/null &'
sleep 4
check "the screen is locked" pgrep -x plumora-locked
ask shot lock
ask type wrong-password
pause=5 ask key ret
check "a wrong password does not unlock" pgrep -x plumora-locked
ask type plumora-test
pause=5 ask key ret
if pgrep -x plumora-locked >/dev/null; then
    bad "the right password does not unlock"
    ask shot lock-stays
    # The guard first: it would bring the lock back.
    pkill -KILL -x plumora-guard
    pkill -KILL -x plumora-locked
else
    ok "the right password unlocks"
fi

second=$(pgrep -o -x plumora)
[ -n "$first" ] && [ "$first" = "$second" ] && ok "the desktop never ended" || bad "the desktop ended and began again: $first, $second"
echo "memory of the desktop: $(awk '/^Pss:/ { print $2 " kB" }' "/proc/$second/smaps_rollup")"

# What this distribution writes when somebody chooses another keyboard.
if [ -e /etc/debian_version ]; then
    # Debian keeps it here, and does not let localectl change it.
    printf 'XKBMODEL="pc105"\nXKBLAYOUT="de"\nXKBVARIANT="nodeadkeys"\nXKBOPTIONS=""\n' > /etc/default/keyboard
else
    check "another keyboard can be chosen" localectl set-x11-keymap de pc105 nodeadkeys
fi
again || bad "the session does not come back"
[ "$(of_session XKB_DEFAULT_LAYOUT) $(of_session XKB_DEFAULT_VARIANT)" = "de nodeadkeys" ] && ok "the session takes this keyboard" ||
    bad "the keyboard of the session is $(of_session XKB_DEFAULT_LAYOUT) $(of_session XKB_DEFAULT_VARIANT)"

# Thai, as the settings write it.
person sh -c 'mkdir -p ~/.config/plumora && echo th_TH.UTF-8 > ~/.config/plumora/language'
again || bad "the session in Thai does not start"
[ "$(of_session LANG)" = th_TH.UTF-8 ] && ok "the session is in Thai" || bad "the session is in $(of_session LANG)"
check "the portal answers in the next session too" portal
person plumora menu
ask shot thai

locale -a | grep -qi '^th_TH' || bad "this machine has no Thai, so the date is half in English"

# After a change of a library our labwc may not start. Then that of the system does the work.
mv /usr/lib/plumora/labwc/bin/labwc /usr/lib/plumora/labwc/bin/away
again || bad "without our labwc there is no session"
case $(readlink "/proc/$(pgrep -o -x labwc)/exe") in
/usr/bin/labwc) ok "the labwc of the system takes over" ;;
*) bad "no labwc of the system" ;;
esac
! pgrep -x labnag > /dev/null || bad "the labwc of the system complains above the desktop"
ask shot fallback
mv /usr/lib/plumora/labwc/bin/away /usr/lib/plumora/labwc/bin/labwc

crashes=$(journalctl --boot --no-pager --output=cat --grep='segfault|dumped core|panicked' 2>/dev/null | sort | uniq -c | head -n 20)
[ -z "$crashes" ] && ok "nothing crashed" || bad "programs crashed: $crashes"
echo "--- what the session said"
sort /home/plum/session.log | uniq -c | sort -rn | head -n 40
echo "--- services that failed"
systemctl --failed --no-legend --no-pager
person systemctl --user --failed --no-legend --no-pager
[ "$failed" = 0 ] && echo "@passed" || echo "@failed"
sleep 1
systemctl poweroff
