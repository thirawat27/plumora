#!/bin/sh
# Puts the web page into a folder: make-site.sh <folder>
# To look at it: python3 -m http.server --directory <folder>
set -eu
[ $# -eq 1 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
mkdir -p "$1/pictures" "$1/icons"
folder=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
cp -R web/. "$folder/"
rm "$folder/fonts/make.py"
cp assets/logo/plumora.svg "$folder/logo.svg"
# The wallpaper without its sky, which the page draws itself.
for look in light dark; do sed 's|<path fill="url(#s)"[^>]*>||' "assets/wallpaper/plumora-$look.svg" > "$folder/wings-$look.svg"; done
# Only what the page names.
grep -o 'pictures/[a-z-]*\.[a-z0-9]*' web/index.html | sort -u | while read -r file; do
    cp "docs/screenshots/${file#pictures/}" "$folder/$file"
done
grep -o 'icons/[a-z-]*\.svg' web/index.html | sort -u | while read -r file; do cp "assets/$file" "$folder/$file"; done
