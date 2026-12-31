#!/bin/sh
# Builds the libraries of the list `libraries` that this distribution does not have, into /usr/lib/luminus. Their
# licenses go to /usr/lib/luminus/licenses. What a version still lacks is in patches/<name>-*.patch. It needs a system
# with the packages of package/needs, as package/run.sh makes one, and does nothing when all of it is there already.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
place=/usr/lib/luminus
export PKG_CONFIG_PATH=$place/lib/pkgconfig:$place/share/pkgconfig PATH="$place/bin:$PATH"

# The list and the patches lie beside this file, or with those of the desktop Plumora as long as Luminus lives there.
from=$here
[ -e "$from/libraries" ] || from=$here/../../package
[ -e "$from/libraries" ] && [ -d "$from/patches" ] || { echo "there is no list of libraries" >&2; exit 1; }

# What was built fits as long as the list, the patches and the packages of the system stay the same.
installed() {
    case $(sh "$here/system.sh" kind) in
    debian) dpkg-query --show ;;
    arch) pacman --query ;;
    fedora) rpm --query --all | sort ;;
    esac
}
state=$({ cat "$from/libraries" "$from"/patches/*.patch "$0"; installed; } | sha256sum)
[ "$state" != "$(cat "$place/state" 2> /dev/null)" ] || exit 0
mkdir -p "$place"
find "$place" -mindepth 1 -delete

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

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
grep -v '^#' "$from/libraries" > "$work/list"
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
    for patch in "$from/patches/$name"-*.patch; do
        [ ! -e "$patch" ] || patch --directory="$work/$name" --strip=1 --forward --fuzz=0 --input="$patch"
    done
    # The options are words without spaces.
    # shellcheck disable=SC2086
    (cd "$work/$name" &&
        meson setup build --prefix=$place --libdir=lib --buildtype=release --wrap-mode=nofallback -Dwerror=false \
            -Dc_link_args=-Wl,-rpath,$place/lib $options &&
        ninja -C build install) > "$work/log" 2>&1 < /dev/null || { tail -n 60 "$work/log" >&2; exit 1; }
    mkdir -p "$place/licenses/$name"
    for license in LICENSE COPYING; do
        [ ! -e "$work/$name/$license" ] || cp "$work/$name/$license" "$place/licenses/$name/"
    done
    [ -n "$(ls "$place/licenses/$name")" ] || license_of_code "$work/$name" > "$place/licenses/$name/LICENSE"
    [ -s "$(find "$place/licenses/$name" -type f | head -n 1)" ] || { echo "$name: has no license" >&2; exit 1; }
done < "$work/list"
echo "$state" > "$place/state"
