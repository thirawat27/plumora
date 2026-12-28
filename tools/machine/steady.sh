#!/bin/sh
# Does in the machine what makes views change their size and their place, while the desktop writes down what it says to
# the compositor. Like inside.sh it asks run.py outside for what only a person can do, and ends with `@passed` or
# `@failed`. Outside, steady.py then looks for views that jump or flicker in what was written down.
log=/tmp/steady.log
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
has_switch() { person plumora extension list | grep -q "^org.example.switch.*$1$"; }
# The files are there a moment before the desktop knows them, and until then it does not listen.
switch_on() { person plumora extension on org.example.switch && has_switch on; }
answers() { person plumora menu && person plumora menu; }
end() {
    echo "@$1"
    sleep 1
    trap - EXIT
    systemctl poweroff
    exit
}
over_bar() { # along the bar below, from one place to another
    at=$1
    while [ "$at" -le "$2" ]; do
        echo "@move $at 744"
        sleep 0.8
        at=$((at + 48))
    done
    echo "@move 683 300"
    sleep 1
}
messages() {
    for text in one two three four five; do
        person notify-send "Message $text" "It says $text"
        sleep 0.4
    done
}

# Whatever ends this, the machine ends with it.
trap 'end failed' EXIT
# Only the desktop itself writes it down, not the words that are sent to it.
cat > /usr/local/bin/plumora <<END
#!/bin/sh
[ \$# = 0 ] || exec /usr/bin/plumora "\$@"
WAYLAND_DEBUG=client exec /usr/bin/plumora 2>> $log
END
chmod 755 /usr/local/bin/plumora
wait_for 90 answers || { echo "BAD: the desktop does not start"; end failed; }
sleep 5
# Not even root may write into a file of somebody else there.
rm -f $log
pkill -x plumora
sleep 2
wait_for 60 answers || { echo "BAD: the desktop does not come back"; end failed; }
sleep 6
[ -s $log ] || { echo "BAD: the desktop has written nothing down"; end failed; }
if command -v wf-recorder >/dev/null; then
    person wf-recorder --file /tmp/steady.mkv >/dev/null 2>&1 </dev/null &
fi

# Programs with a sign on the bar, whose names are not equally long.
cat > /tmp/sign.py <<'END'
import dbus, dbus.mainloop.glib, dbus.service, sys
from gi.repository import GLib

KIND = "org.kde.StatusNotifierItem"
class Sign(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, kind):
        return {"Id": sys.argv[1], "Title": sys.argv[1], "Status": "Active", "Category": "ApplicationStatus",
                "IconName": sys.argv[2]}

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, kind, name):
        return self.GetAll(kind)[name]

dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
sign = Sign(bus, "/StatusNotifierItem")
watcher = bus.get_object("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher")
watcher.RegisterStatusNotifierItem(bus.get_unique_name(), dbus_interface="org.kde.StatusNotifierWatcher")
GLib.MainLoop().run()
END
# An extension with a switch in the panel, which comes and goes: the panel becomes higher and lower.
mkdir -p /tmp/org.example.switch
cat > /tmp/org.example.switch/extension.json <<'END'
{"plumora": 1, "id": "org.example.switch", "version": "1.0", "name": "Switch", "text": "Comes and goes", "author": "Test",
 "icon": "smile", "run": ["sh", "switch.sh"], "shows": ["tile"]}
END
cat > /tmp/org.example.switch/switch.sh <<'END'
echo '{"plumora": 1}'
while sleep 0.7; do
    echo '{"type": "tile", "icon": "smile", "text": "Switch"}'
    sleep 0.7
    echo '{"type": "tile", "hidden": true}'
done
END
chmod -R a+rX /tmp/org.example.switch /tmp/sign.py
for sign in "Hi mail-unread" "Something_with_a_much_longer_name folder" "Middle_name edit-find"; do
    # The two words of it.
    # shellcheck disable=SC2086
    person python3 /tmp/sign.py $sign >> /tmp/sign.log 2>&1 </dev/null &
done

echo "names of signs and pictures of windows"
person sh -c 'foot >/dev/null 2>&1 </dev/null & mousepad >/dev/null 2>&1 </dev/null &'
sleep 5
over_bar 24 504
echo "@shot windows"
echo "@move 1010 744"
sleep 1
for at in 1030 1050 1070 1090 1110 1090 1070 1050 1030 1010; do
    echo "@move $at 744"
    sleep 0.5
done
echo "@shot names"
echo "@move 683 300"
sleep 1
cat /tmp/sign.log
pkill -x foot
pkill -x mousepad

echo "the panel, while a switch in it comes and goes"
person plumora extension install /tmp/org.example.switch
wait_for 60 has_switch off || echo "BAD: the extension is not installed"
wait_for 60 switch_on || { echo "BAD: the extension is not on"; person plumora extension list; }
person plumora panel
sleep 8
echo "@shot panel"
person sh -c 'plumora panel; plumora panel; sleep 0.4; plumora panel; sleep 0.2; plumora panel'
sleep 1
echo "messages, beside the panel and alone"
messages
sleep 2
person plumora panel
sleep 9
messages
echo "@shot messages"
for corner in top-left bottom-left bottom-right top-right; do
    person plumora setting message-corner "$corner"
    sleep 1
done
sleep 5

echo "the bar at each edge"
for edge in yes left right no; do
    person plumora setting bar-above "$edge"
    sleep 2.5
done
echo "@shot bar"
echo "the bar at two edges in turn, faster than it can follow"
for _ in 1 2 3 4 5 6 7 8 9 10; do
    person plumora setting bar-above yes
    person plumora setting bar-above no
done
sleep 2
echo "@shot bars"
sleep 1
pkill -INT -x wf-recorder
sleep 2

grep -c 'wl_display[#@]1.get_registry' $log | sed 's/^/programs that wrote it: /'
# Into the folder of the pictures.
cd /tmp || end failed
set -- steady.log
[ ! -s steady.mkv ] || set -- "$@" steady.mkv
tar -c "$@" > /dev/virtio-ports/plumora || end failed
end passed
