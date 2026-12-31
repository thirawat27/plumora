#!/bin/sh
# Builds the libraries of package/libraries that this distribution does not have, into /usr/lib/plumora. Their licenses
# go to /usr/lib/plumora/licenses. What a version still lacks is in package/patches/<name>-*.patch. It runs in a
# container: see package/Dockerfile.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
place=/usr/lib/plumora
export PKG_CONFIG_PATH=$place/lib/pkgconfig:$place/share/pkgconfig PATH="$place/bin:$PATH"
work=$(mktemp -d)
grep -v '^#' "$here/libraries" > "$work/list"
while read -r name enough version _ address sum options; do
    if [ "$enough" != always ] && pkg-config --exists "$name >= $enough"; then
        echo "$name: that of the system, $(pkg-config --modversion "$name")"
        continue
    fi
    echo "$name: $version"
    file=$work/$name.tar
    for pause in 5 20 0; do
        curl --fail --silent --show-error --location --max-time 120 --output "$file" "$address" && break
        [ $pause != 0 ] || exit 1
        sleep $pause
    done
    echo "$sum  $file" | sha256sum --check --quiet
    mkdir "$work/$name"
    tar -xf "$file" -C "$work/$name" --strip-components=1
    # One that does not fit any more ends the build: the new version may have it already.
    for patch in "$here/patches/$name"-*.patch; do
        [ ! -e "$patch" ] || patch --directory="$work/$name" --strip=1 --forward --fuzz=0 --input="$patch"
    done
    # The options are words without spaces.
    # shellcheck disable=SC2086
    (cd "$work/$name" && {
        meson setup build --prefix=$place --libdir=lib --buildtype=release --wrap-mode=nofallback -Dwerror=false \
            -Dc_link_args=-Wl,-rpath,$place/lib $options &&
        ninja -C build install
    }) > "$work/log" 2>&1 < /dev/null || { tail -n 60 "$work/log" >&2; exit 1; }
    mkdir -p "$place/licenses/$name"
    for license in LICENSE COPYING; do
        [ ! -e "$work/$name/$license" ] || cp "$work/$name/$license" "$place/licenses/$name/"
    done
done < "$work/list"
rm -rf "$work"
