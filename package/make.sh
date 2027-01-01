#!/bin/sh
# Makes the package of the distribution on which it runs: make.sh <version> <folder with the programs> <new folder>
# It runs in a container of package/Dockerfile, with the project at /work, and leaves nothing in the project.
set -eu
umask 022
[ $# -eq 3 ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
version=$1 programs=$2 out=$3
here=$(cd "$(dirname "$0")" && pwd)
kind=$(sh "$here/system.sh" kind)
. /etc/os-release
work=$(mktemp -d)
chmod 755 "$work"
root=$work/root
mkdir -p "$out" "$root/usr/bin" "$root/usr/lib/plumora/lib" "$root/usr/share/doc/plumora"

cp -r /opt/luminus/. "$root/"
cp -r "$here/../files/." "$root/"
# Those languages that the programs have inside are not among them.
mkdir -p "$root/usr/share/plumora/words"
for words in "$here"/../assets/words/*.po; do
    grep -q "/$(basename "$words")\"" "$here/../crates/words/src/words.rs" || cp "$words" "$root/usr/share/plumora/words/"
done
cp -r /usr/lib/plumora/licenses "$here/../LICENSE" "$root/usr/share/doc/plumora/"
# The icons of the basic tools. Each drawing is there once, and has many names.
icons=$root/usr/share/icons/Plumora
mkdir "$icons/drawings"
grep -v '^#' "$here/icons" | while read -r folder drawing names; do
    mkdir -p "$icons/scalable/$folder"
    cp "$here/../assets/icons/$drawing.svg" "$icons/drawings/"
    for name in $names; do
        ln -s "../../drawings/$drawing.svg" "$icons/scalable/$folder/$name.svg"
    done
done
sh "$here/themes.sh" "$root/usr/share/themes"
# On a disk of Windows every file looks like a program.
find "$root/usr/share" -type f -exec chmod 644 {} +
install -m 755 "$programs"/plumora-* "$root/usr/lib/plumora/"
# The login screen has a package of its own. The archive brings it along, and switches nothing on either.
rm "$root/usr/lib/plumora/plumora-greeter"
[ $kind != any ] || {
    install -m 755 "$programs/plumora-greeter" "$root/usr/bin/"
    install -D -m 644 -t "$root/usr/share/doc/plumora-greeter" "$here/greeter/config.toml" "$here/../docs/greeter.md"
}
mv "$root/usr/lib/plumora/plumora-session" "$root/usr/bin/"
install -m 755 "$programs/plumora" "$root/usr/bin/"
[ $kind != any ] || {
    name=plumora-$version-$(uname -m)
    sh "$here/any/bring.sh" "$root/usr"
    find "$root/usr/bin" "$root/usr/lib" -type f -perm -100 -exec sh "$here/glibc.sh" {} +
    echo "$(uname -m) with glibc $(sed -n 's/^limit=//p' "$here/glibc.sh") or newer" > "$root/usr/lib/plumora/built-for"
    cp "$here/any/install.sh" "$here/any/uninstall.sh" "$root/usr/"
    install -m 644 "$here/any/uninstall.sh" "$root/usr/lib/plumora/"
    mv "$root/usr" "$work/$name"
    tar -cJf "$out/$name.tar.xz" -C "$work" --owner=0 --group=0 --sort=name "$name"
    rm -rf "$work"
    exit 0
}
# Only what a program loads. The links without a number are there to build with, but some libraries have no number.
find /usr/lib/plumora/lib -maxdepth 1 \( -name 'lib*.so.*' -o -type f -name 'lib*.so' \) \
    -exec cp -P {} "$root/usr/lib/plumora/lib/" \;
find "$root/usr/lib/plumora" -type f -exec strip --strip-unneeded {} +

number=$(echo "$version" | sed 's/-/~/')
case $kind in
debian)
    place=$ID$VERSION_ID architecture=$(dpkg --print-architecture)
    mkdir -p "$work/debian" "$root/DEBIAN"
    echo "Source: plumora" > "$work/debian/control"
    # Those that ours take from the system, with the versions that they need. What the package brings has no owner.
    libraries=$(cd "$work" && find root/usr -type f | xargs file | sed -n 's/: *ELF.*//p' | sed 's/^/-e/' |
        xargs dpkg-shlibdeps -O --ignore-missing-info -lroot/usr/lib/plumora/lib 2> /dev/null | sed -n 's/^shlibs:Depends=//p')
    size=$(du -sk "$root/usr" | cut -f1)
    sed -e "s/@version@/$number+$place/" -e "s/@architecture@/$architecture/" -e "s/@size@/$size/" \
        -e "s/@libraries@/$libraries/" "$here/debian/control" > "$root/DEBIAN/control"
    dpkg-deb --root-owner-group -Zxz --build "$root" "$out/plumora_$version-${place}_$architecture.deb" > /dev/null ;;
fedora | suse)
    place=fc$VERSION_ID
    [ $kind = fedora ] || place=tw
    (cd "$root" && {
        find usr ! -type d -printf '"/%p"\n'
        # A folder that is not here stays behind, empty, when the package is removed.
        find usr/lib/plumora usr/share/doc/plumora usr/share/icons/Plumora usr/share/plumora usr/share/themes/* \
            -type d -printf '%%dir "/%p"\n'
        # Others need it too, but not every system has a package for it.
        echo '%dir "/usr/share/wayland-sessions"'
        printf '%%dir "/usr/share/xdg-desktop-portal%s"\n' '' /portals
        # openSUSE makes it by itself for all icons.
        echo '%ghost "/usr/share/icons/Plumora/icon-theme.cache"'
    }) > "$work/files"
    # The libraries that it brings are for nobody else.
    private=$(find "$root/usr/lib/plumora/lib" -name '*.so*' -printf '%f\n' | sed 's/\.so.*//' | sort -u | paste -sd'|')
    rpmbuild -bb --quiet --define "_topdir $work/rpm" --define "_rpmdir $work/rpms" --define "ready $root" \
        --define "list $work/files" --define "number $number" --define "place $place" \
        --define "private $private" "$here/rpm/plumora.spec" > "$work/log" 2>&1 || { tail -n 40 "$work/log" >&2; exit 1; }
    cp "$work"/rpms/*/*.rpm "$out/" ;;
arch)
    # makepkg does not work as root.
    id builder > /dev/null 2>&1 || useradd --create-home builder
    cp -r "$here/arch" "$work/arch"
    chown -R builder "$work"
    (cd "$work/arch" && PLUMORA_ROOT=$root PLUMORA_VERSION=$(echo "$version" | tr -d -) \
        setpriv --reuid builder --regid builder --init-groups env HOME=/home/builder makepkg --nodeps > "$work/log" 2>&1) ||
        { tail -n 40 "$work/log" >&2; exit 1; }
    cp "$work"/arch/*.pkg.tar.zst "$out/" ;;
alpine)
    # abuild does not work as root either, and signs what it makes: the key is a new one each time.
    id builder > /dev/null 2>&1 || adduser -D builder
    cp -r "$here/alpine" "$work/alpine"
    chown -R builder "$work"
    (cd "$work/alpine" && setpriv --reuid builder --regid builder --init-groups env HOME=/home/builder \
        PLUMORA_ROOT="$root" PLUMORA_VERSION="$(echo "$version" | sed 's/-\([a-z]*\)\./_\1/')" REPODEST="$work/made" \
        sh -c 'abuild-keygen -a -n -q && abuild -d -m rootpkg') > "$work/log" 2>&1 ||
        { tail -n 40 "$work/log" >&2; exit 1; }
    find "$work/made" -name 'plumora-*.apk' -exec cp {} "$out/" \; ;;
esac
sh "$here/greeter/make.sh" "$version" "$programs" "$out/greeter"
rm -rf "$work"
