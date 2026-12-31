#!/bin/sh
# Makes the package of the distribution on which it runs: make.sh <new folder>
# See package/run.sh for the system that it needs. It leaves nothing in the project.
set -eu
umask 022
[ $# -eq 1 ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
out=$1
here=$(cd "$(dirname "$0")" && pwd)
version=$(sh "$here/version.sh")
kind=$(sh "$here/system.sh" kind)
sh "$here/libraries.sh"
. /etc/os-release
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
chmod 755 "$work"
root=$work/root own=/usr/lib/luminus
mkdir -p "$out" "$root$own/lib" "$root/usr/share/doc/luminus"

{ meson setup "$work/build" "$here/.." --prefix=/usr --buildtype=release -Dc_link_args=-Wl,-rpath,$own/lib &&
    DESTDIR=$root meson install -C "$work/build"; } > "$work/log" 2>&1 || { tail -n 60 "$work/log" >&2; exit 1; }
cp -r $own/licenses "$here/../LICENSE" "$root/usr/share/doc/luminus/"
# On a disk of Windows every file looks like a program.
find "$root/usr/share" -type f -exec chmod 644 {} +
# Only what a program loads. The links without a number are there to build with, but some libraries have no number.
find $own/lib -maxdepth 1 \( -name 'lib*.so.*' -o -type f -name 'lib*.so' \) -exec cp -P {} "$root$own/lib/" \;
find "$root$own" "$root/usr/bin" -type f -exec strip --strip-unneeded {} +

# A version before the first one, such as 1.0.0-alpha.0, comes before 1.0.0.
number=$(echo "$version" | sed 's/-/~/')
case $kind in
debian)
    place=$ID$VERSION_ID architecture=$(dpkg --print-architecture)
    mkdir -p "$work/debian" "$root/DEBIAN"
    echo "Source: luminus" > "$work/debian/control"
    # Those that ours take from the system, with the versions that they need. What the package brings has no owner.
    libraries=$(cd "$work" && find root/usr -type f -exec file {} + | sed -n 's/: *ELF.*//p' | sed 's/^/-e/' |
        xargs dpkg-shlibdeps -O --ignore-missing-info -lroot$own/lib 2> /dev/null | sed -n 's/^shlibs:Depends=//p')
    [ -n "$libraries" ] || { echo "nobody knows which libraries it needs" >&2; exit 1; }
    size=$(du -sk "$root/usr" | cut -f1)
    sed -e "s/@version@/$number+$place/" -e "s/@architecture@/$architecture/" -e "s/@size@/$size/" \
        -e "s/@libraries@/$libraries/" "$here/debian/control" > "$root/DEBIAN/control"
    dpkg-deb --root-owner-group -Zxz --build "$root" "$out/luminus_$version-${place}_$architecture.deb" > /dev/null ;;
fedora)
    (cd "$root" && {
        find usr ! -type d -printf '"/%p"\n'
        find usr/lib/luminus usr/share/doc/luminus -type d -printf '%%dir "/%p"\n'
    }) > "$work/files"
    # The libraries that it brings are for nobody else.
    private=$(find "$root$own/lib" -name '*.so*' -printf '%f\n' | sed 's/\.so.*//' | sort -u | paste -sd'|')
    rpmbuild -bb --quiet --define "_topdir $work/rpm" --define "_rpmdir $work/rpms" --define "ready $root" \
        --define "list $work/files" --define "number $number" --define "place fc$VERSION_ID" \
        --define "private $private" "$here/rpm/luminus.spec" > "$work/log" 2>&1 || { tail -n 40 "$work/log" >&2; exit 1; }
    cp "$work"/rpms/*/*.rpm "$out/" ;;
arch)
    # makepkg does not work as root.
    id builder > /dev/null 2>&1 || useradd --create-home builder
    cp -r "$here/arch" "$work/arch"
    chown -R builder "$work"
    (cd "$work/arch" && LUMINUS_ROOT=$root LUMINUS_VERSION=$(echo "$version" | tr -d -) \
        setpriv --reuid builder --regid builder --init-groups env HOME=/home/builder makepkg --nodeps > "$work/log" 2>&1) ||
        { tail -n 40 "$work/log" >&2; exit 1; }
    cp "$work"/arch/*.pkg.tar.zst "$out/" ;;
esac
