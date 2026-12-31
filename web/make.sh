#!/bin/sh
# web/make.sh <folder>: puts the web page together there, with the pictures and icons that the desktop has itself.
set -eu
site="$1"
cd "$(dirname "$0")/.."
mkdir -p "$site/icons" "$site/pictures"
cp -R web/index.html web/style.css web/page.js web/fonts "$site/"
cp assets/logo/plumora.svg "$site/logo.svg"
cp assets/wallpaper/plumora-light.svg "$site/wallpaper-light.svg"
cp assets/wallpaper/plumora-dark.svg "$site/wallpaper-dark.svg"
cp docs/screenshots/*.webp "$site/pictures/"
# A missing picture ends this here, and not on the page.
for icon in $(sed -n 's/.*src="icons\/\([a-z-]*\)\.svg".*/\1/p' web/index.html | sort -u); do
    cp "assets/icons/$icon.svg" "$site/icons/"
done
for picture in $(grep -o 'src="pictures/[^"]*"' web/index.html | cut -d'"' -f2); do
    [ -f "$site/$picture" ] || { echo "$picture is missing" >&2; exit 1; }
done
