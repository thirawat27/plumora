#!/bin/sh
# Installs the package of Plumora on the distribution on which this runs, with the program of that distribution,
# and removes it again. It compares all files in between: check-package.sh <package>
# Run it as root in a new container, because it changes the system. For Debian 13 there is a stricter one,
# tools/check-desktop-package.sh.
set -eu
[ $# -eq 1 ] || { sed -n '2,/^set/s/^# //p' "$0" >&2; exit 2; }
package=$(readlink -f "$1")
export LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive
. /etc/os-release
echo "== $PRETTY_NAME"
log=/tmp/check.log
quiet() { "$@" > "$log" 2>&1 || { tail -n 40 "$log"; echo "failed: $*"; exit 1; }; }
case " $ID ${ID_LIKE:-} " in
*" debian "*)
    ready() { apt-get --quiet=2 update; }
    add() { apt-get --yes --no-install-recommends install "$1"; }
    drop() { dpkg --purge plumora; }
    owned() { dpkg --listfiles plumora; } ;;
*" arch "*)
    ready() { pacman -Syu --noconfirm; }
    add() { pacman -U --noconfirm "$1"; }
    drop() { pacman -R --noconfirm plumora; }
    owned() { pacman -Qlq plumora | sed 's|/$||'; } ;;
*" fedora "*)
    ready() { dnf --assumeyes install diffutils findutils; }
    add() { dnf --assumeyes --setopt=install_weak_deps=False install "$1"; }
    drop() { rpm --erase plumora; }
    owned() { rpm --query --list plumora; } ;;
*" suse "*)
    ready() {
        for pause in 15 45 90; do zypper --non-interactive --gpg-auto-import-keys refresh && break; sleep $pause; done
        zypper --non-interactive install diffutils findutils
    }
    add() { zypper --non-interactive install --allow-unsigned-rpm --no-recommends "$1"; }
    drop() { rpm --erase plumora; }
    owned() { rpm --query --list plumora; } ;;
*) echo "this does not know $ID"; exit 1 ;;
esac
shot() {
    folders=$(printf -- '-path %s -o ' /proc /sys /dev /run /tmp /work /root /var/cache /var/log /var/lib/dpkg /var/lib/apt \
        /var/lib/pacman /var/lib/rpm /var/lib/dnf /var/lib/zypp /usr/lib/sysimage)
    # shellcheck disable=SC2086
    {
        find / \( $folders -false \) -prune -o -printf '%p %y %m %U:%G %l\n'
        find / \( $folders -false \) -prune -o -type f -exec sha256sum {} + | sed 's/^\([^ ]*\)  \(.*\)/\2 \1/'
    } | LC_ALL=C sort > "$1"
}
# A file, because what is behind a pipe cannot change a variable.
fail() { echo "$1"; : > /tmp/failed; }
complain() { # the title; the lines come from the input
    if grep . > /tmp/complaint; then fail "$1:" && head -n 40 /tmp/complaint; fi
}

quiet ready
# Once in and out: then all that it needs is there, and what differs later comes from Plumora itself.
quiet add "$package"
quiet drop
shot /tmp/before
quiet add "$package"
shot /tmp/with
owned | sort > /tmp/owned

labwc=/usr/lib/plumora/labwc/bin/labwc
"$labwc" --version
ldd "$labwc" /usr/bin/plumora | grep 'not found' | complain "libraries are missing"

[ "$(undora fix-layout 'l;ylfu')" = 'สวัสดี' ]
if undora restore-point list 2> /tmp/said; then
    fail "there are restore points without the package that makes them"
fi
grep -qF 'needs the package `undora`' /tmp/said
grep -q zenity_info_image /usr/share/plumora/zenity/zenity.ui || fail "the windows of Zenity are not fitted"
ls /usr/libexec/polkit-mate-authentication-agent-1 /usr/lib/mate-polkit/polkit-mate-authentication-agent-1 \
    /usr/lib/polkit-mate/polkit-mate-authentication-agent-1 2>/dev/null | grep -q . ||
    fail "the window for passwords is in none of the folders of autostart"
[ -r /etc/pam.d/gtklock ] || [ -r /usr/lib/pam.d/gtklock ] || fail "gtklock has no PAM rules: nobody could unlock"
ls /etc/pam.d/system-auth /etc/pam.d/common-auth /etc/pam.d/login /usr/lib/pam.d/system-auth /usr/lib/pam.d/common-auth \
    /usr/lib/pam.d/login 2>/dev/null | grep -q . || fail "PAM has no rules for our lock: nobody could unlock"

for file in /usr/share/plumora/applications/*.desktop; do
    program=$(sed -n 's/^Exec=\([^ ]*\).*/\1/p' "$file" | head -n 1) name=$(basename "$file" .desktop)
    command -v "$program" > /dev/null || ! plumora apps | cut -f 1 | grep -qxF "$name" ||
        fail "the menu shows $name, which is not installed"
done

for language in am ar bn el gu he hi hy ka km kn lo ml my or pa ru si ta te th ug vi; do
    fc-list ":lang=$language" file | grep -q . || fail "no font has the letters of the language $language"
done

# The language and the keyboard of the session, with a compositor that only says how it was started.
mkdir -p /tmp/fake /tmp/home /tmp/etc
printf '#!/bin/sh\necho "$LANG $XKB_DEFAULT_LAYOUT $XKB_DEFAULT_VARIANT $XKB_DEFAULT_OPTIONS"\n' > /tmp/fake/labwc
chmod 755 /tmp/fake/labwc
mv "$labwc" /tmp/ours
for file in default/locale default/keyboard locale.conf vconsole.conf X11/xorg.conf.d/00-keyboard.conf; do
    [ ! -e "/etc/$file" ] && [ ! -L "/etc/$file" ] || mv "/etc/$file" "/tmp/etc/$(echo "$file" | tr / -)"
done
says() { # what it shall say, and the variables of the login
    wanted=$1
    shift
    said=$(env -i HOME=/tmp/home PATH="/tmp/fake:$PATH" "$@" plumora-session)
    [ "$said" = "$wanted" ] || fail "$*: the session says '$said' and not '$wanted'"
}
says "de_DE.UTF-8 de  grp:win_space_toggle" LANG=de_DE.UTF-8
echo LANG=fr_FR.UTF-8 > /etc/locale.conf
printf 'KEYMAP=fr\nXKBLAYOUT=fr\nXKBVARIANT=oss\nXKBOPTIONS=ctrl:nocaps\n' > /etc/vconsole.conf
says "fr_FR.UTF-8 fr oss grp:win_space_toggle,ctrl:nocaps" LANG=
printf 'KEYMAP=th\n' > /etc/vconsole.conf
[ -d /etc/X11/xorg.conf.d ] || { mkdir -p /etc/X11/xorg.conf.d && : > /tmp/etc/new; }
printf 'Section "InputClass"\n        Option "XkbLayout" "gb"\n        Option "XkbVariant" "dvorak"\nEndSection\n' \
    > /etc/X11/xorg.conf.d/00-keyboard.conf
says "fr_FR.UTF-8 gb dvorak grp:win_space_toggle" LANG=
rm /etc/locale.conf /etc/vconsole.conf /etc/X11/xorg.conf.d/00-keyboard.conf
[ ! -e /tmp/etc/new ] || rmdir -p /etc/X11/xorg.conf.d 2>/dev/null || true
for file in default/locale default/keyboard locale.conf vconsole.conf X11/xorg.conf.d/00-keyboard.conf; do
    kept=/tmp/etc/$(echo "$file" | tr / -)
    [ ! -e "$kept" ] && [ ! -L "$kept" ] || { mkdir -p "$(dirname "/etc/$file")" && mv "$kept" "/etc/$file"; }
done
mv /tmp/ours "$labwc"

# A terminal that does not know one of its settings opens with a red line.
said=$(foot --config=/etc/xdg/plumora/foot/foot.ini --check-config 2>&1) || fail "foot does not take its settings: $said"

quiet drop
shot /tmp/after

# What the programs of the distribution write again whenever files come or go.
caches='^/(usr/share/(glib-2\.0/schemas/gschemas\.compiled|icons/[^/]*/icon-theme\.cache|icons/[^/]*|icons|applications/mimeinfo\.cache|applications|mime/.*|mime)|etc/(ld\.so\.cache|\.updated)|var/\.updated|etc|var|usr/lib/fontconfig/cache/.*) '
made='^/usr/share/(plumora/zenity(/.*)?|plumora/lock-words|plumora|locale/[^ ]*(/LC_MESSAGES(/gtklock\.mo)?)?) '
for shot in before with after; do grep -Ev "$caches" "/tmp/$shot" > "/tmp/$shot.lines"; done
LC_ALL=C comm -23 /tmp/before.lines /tmp/with.lines | complain "Plumora changes or removes files that were there"
LC_ALL=C comm -13 /tmp/before.lines /tmp/with.lines > /tmp/new
grep '^/etc/' /tmp/new | grep -Ev '^/etc/xdg/(plumora|mako)[/ ]' | complain "it puts files into /etc that others read" || true
grep -Ev "$made" /tmp/new | cut -d ' ' -f 1 | grep -vxFf /tmp/owned | complain "the package does not know these files" || true
diff /tmp/before.lines /tmp/after.lines | complain "after its removal this is different" || true

# What the desktop offers to install later, by the names that this distribution has for it.
quiet add "$package"
# Wine is for computers with an Intel or AMD processor.
wine=$([ "$(uname -m)" != x86_64 ] || echo wine32)
for set in ja ko zh $wine blueman-manager system-config-printer gnome-software pavucontrol nm-connection-editor \
    xfce4-taskmanager kdeconnect-app; do
    undora add "$set" > "$log" 2>&1 || fail "undora add $set: $(tail -n 5 "$log")"
done
for program in blueman-manager system-config-printer gnome-software pavucontrol nm-connection-editor xfce4-taskmanager \
    kdeconnect-app; do
    command -v $program > /dev/null || fail "there is no $program after undora add $program"
done
[ -z "$wine" ] || command -v wine > /dev/null || fail "there is no wine after undora add wine32"
command -v fcitx5 > /dev/null || fail "there is no fcitx5 after undora add ja"
[ ! -e /tmp/failed ] || exit 1
echo "Plumora brings $(wc -l < /tmp/new) files and folders, changes no other, and leaves nothing behind"
