#!/bin/sh
# Makes the package with the login screen: make.sh <version> <folder with the programs> <new folder>
# package/make.sh calls it. The package needs that of the desktop with the same version, and switches nothing on.
set -eu
umask 022
[ $# -eq 3 ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
version=$1 programs=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
kind=$(sh "$here/../system.sh" kind)
. /etc/os-release
work=$(mktemp -d)
chmod 755 "$work"
root=$work/root
papers=$root/usr/share/doc/plumora-greeter
mkdir -p "$out" "$root/usr/bin" "$papers"
install -m 755 "$programs/plumora-greeter" "$root/usr/bin/"
strip --strip-unneeded "$root/usr/bin/plumora-greeter"
install -m 644 "$here/config.toml" "$here/../../docs/greeter.md" "$here/../../LICENSE" "$papers/"

number=$(echo "$version" | sed 's/-/~/')
case $kind in
debian)
    place=$ID$VERSION_ID architecture=$(dpkg --print-architecture)
    mkdir "$root/DEBIAN"
    size=$(du -sk "$root/usr" | cut -f1)
    sed -e "s/@version@/$number+$place/" -e "s/@architecture@/$architecture/" -e "s/@size@/$size/" \
        "$here/control" > "$root/DEBIAN/control"
    dpkg-deb --root-owner-group -Zxz --build "$root" "$out/plumora-greeter_$version-${place}_$architecture.deb" \
        > /dev/null ;;
fedora | suse)
    place=fc$VERSION_ID
    [ $kind = fedora ] || place=tw
    rpmbuild -bb --quiet --define "_topdir $work/rpm" --define "_rpmdir $work/rpms" --define "ready $root" \
        --define "number $number" --define "place $place" "$here/plumora-greeter.spec" > "$work/log" 2>&1 ||
        { tail -n 40 "$work/log" >&2; exit 1; }
    cp "$work"/rpms/*/*.rpm "$out/" ;;
arch)
    # package/make.sh has made the user.
    cp -r "$here/arch" "$work/arch"
    chown -R builder "$work"
    (cd "$work/arch" && PLUMORA_ROOT=$root PLUMORA_VERSION=$(echo "$version" | tr -d -) \
        setpriv --reuid builder --regid builder --init-groups env HOME=/home/builder makepkg --nodeps > "$work/log" 2>&1) ||
        { tail -n 40 "$work/log" >&2; exit 1; }
    cp "$work"/arch/*.pkg.tar.zst "$out/" ;;
alpine)
    # package/make.sh has made the user and the key.
    cp -r "$here/alpine" "$work/alpine"
    chown -R builder "$work"
    (cd "$work/alpine" && setpriv --reuid builder --regid builder --init-groups env HOME=/home/builder \
        PLUMORA_ROOT="$root" PLUMORA_VERSION="$(echo "$version" | sed 's/-\([a-z]*\)\./_\1/')" REPODEST="$work/made" \
        abuild -d -m rootpkg) > "$work/log" 2>&1 || { tail -n 40 "$work/log" >&2; exit 1; }
    find "$work/made" -name 'plumora-greeter-*.apk' -exec cp {} "$out/" \; ;;
*) echo "there is no package of the login screen for $kind" >&2; exit 1 ;;
esac
rm -rf "$work"
