#!/bin/sh
# Gets the locked version of Luminus into /usr/src/luminus, and builds the libraries of its list that this distribution
# does not have into /usr/lib/plumora, with their licenses. Then it builds Luminus for the package, into /opt/luminus. It
# runs in a container: see package/Dockerfile.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
place=/usr/lib/plumora
luminus=/usr/src/luminus
export PKG_CONFIG_PATH=$place/lib/pkgconfig:$place/share/pkgconfig PATH="$place/bin:$PATH"
work=$(mktemp -d)

# get <address> <SHA-256> <new folder>
get() {
    for pause in 5 20 0; do
        curl --fail --silent --show-error --location --max-time 120 --output "$work/file" "$1" && break
        [ $pause != 0 ] || exit 1
        sleep $pause
    done
    echo "$2  $work/file" | sha256sum --check --quiet
    mkdir -p "$3"
    tar -xf "$work/file" -C "$3" --strip-components=1
}

# The license of one that has no file for it stands at the top of its code. Each different text comes once.
license_of_code() {
    find "$1" -name '*.[ch]' ! -path '*/build/*' ! -path '*/tests/*' -exec cat {} + | awk '
        /^[ \t]*\/\*/ { inside = 1; text = "" }
        inside { text = text $0 "\n" }
        inside && /\*\// {
            inside = 0
            if (text ~ /Copyright/ && text ~ /[Pp]ermission/ && !(text in seen)) { seen[text] = 1; print text }
        }'
}

grep -v '^#' "$here/luminus" > "$work/lock"
read -r version commit sum < "$work/lock"
echo "luminus: $version, $commit"
get "https://github.com/thirawat27/luminus/archive/$commit.tar.gz" "$sum" $luminus

own=$here/$(sh "$here/system.sh" kind)
# Those that only this distribution lacks come before wlroots, which needs them.
awk -v more="$own/libraries" '
    /^wlroots/ { while ((getline line < more) > 0) if (line !~ /^#/) print line }
    !/^#/' $luminus/package/libraries > "$work/list"
while read -r name enough version _ address sum options; do
    if [ "$enough" != always ] && pkg-config --exists "$name >= $enough"; then
        echo "$name: that of the system, $(pkg-config --modversion "$name")"
        continue
    fi
    echo "$name: $version"
    get "$address" "$sum" "$work/$name"
    # One that does not fit any more ends the build: the new version may have it already.
    for patch in $luminus/package/patches/"$name"-*.patch "$own/patches/$name"-*.patch; do
        [ ! -e "$patch" ] || patch --directory="$work/$name" --strip=1 --forward --fuzz=0 --input="$patch"
    done
    # The options are words without spaces. Those of X11 do not know meson.
    # shellcheck disable=SC2086
    (cd "$work/$name" && if [ ! -e meson.build ]; then
        ./configure --prefix=$place --libdir=$place/lib --disable-static LDFLAGS=-Wl,-rpath,$place/lib $options &&
        make --jobs 4 install
    else
        meson setup build --prefix=$place --libdir=lib --buildtype=release --wrap-mode=nofallback -Dwerror=false \
            -Dc_link_args=-Wl,-rpath,$place/lib $options &&
        ninja -C build install
    fi) > "$work/log" 2>&1 < /dev/null || { tail -n 60 "$work/log" >&2; exit 1; }
    mkdir -p "$place/licenses/$name"
    for license in LICENSE COPYING; do
        [ ! -e "$work/$name/$license" ] || cp "$work/$name/$license" "$place/licenses/$name/"
    done
    [ -n "$(ls "$place/licenses/$name")" ] || license_of_code "$work/$name" > "$place/licenses/$name/LICENSE"
    [ -s "$(find "$place/licenses/$name" -type f | head -n 1)" ] || { echo "$name: has no license" >&2; exit 1; }
done < "$work/list"

[ ! -e "$own/musl.h" ] || export CFLAGS="-include $own/musl.h"
{
    # An old compiler warns of what it does not know yet.
    meson setup "$work/luminus" $luminus --prefix=/usr --libexecdir=lib --buildtype=release \
        -Dsession=false -Dwerror=false \
        -Dc_link_args=-Wl,-rpath,$place/lib &&
    DESTDIR=/opt/luminus meson install -C "$work/luminus"
} > "$work/log" 2>&1 || { tail -n 60 "$work/log" >&2; exit 1; }
mkdir -p $place/licenses/luminus
cp $luminus/LICENSE $place/licenses/luminus/
rm -rf "$work"
