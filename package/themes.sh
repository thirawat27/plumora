#!/bin/sh
# Makes the themes for GTK, one for each accent, light and dark: themes.sh <folder for the themes>
# They are Plumora, Plumora-dark, Plumora-blue, Plumora-blue-dark and so on.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
grep -v '^#' "$here/accents" | while read -r accent light dark; do
    middle=-$accent
    [ "$accent" != purple ] || middle=
    for kind in light dark; do
        if [ $kind = light ]; then
            name=Plumora$middle end= color=$light link=$light ground=F7F6FB view=FFFFFF line=DCDCE3 control=FFFFFF
        else
            # Letters need a lighter one there.
            name=Plumora$middle-dark end=-dark color=$dark link=$dark ground=2A2B33 view=23242B line=4A4B57 control=3A3B45
        fi
        mkdir -p "$1/$name/gtk-3.0" "$1/$name/gtk-4.0"
        for version in 3.0 4.0; do
            sed -e "s/@dark@/$end/" -e "s/@kind@/$kind/" -e "s/@accent@/$color/" -e "s/@link@/$link/" \
                -e "s/@ground@/$ground/" -e "s/@view@/$view/" -e "s/@line@/$line/" -e "s/@control@/$control/" \
                "$here/gtk/gtk-$version.css" > "$1/$name/gtk-$version/gtk.css"
        done
        printf '[Desktop Entry]\nType=X-GNOME-Metatheme\nName=%s\n' "$name" > "$1/$name/index.theme"
    done
done
