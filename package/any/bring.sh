#!/bin/sh
# Copies the C libraries that the programs of Plumora need beside them: bring.sh <folder like /usr with the programs>
# Afterwards all of them find each other wherever that folder lies. It runs in the container for all distributions.
set -eu
root=$1
place=$root/lib/plumora
own=/usr/lib/plumora
mkdir -p "$place/lib"

# has_itself <library>: glibc and what belongs to it, the drivers of the screen, and what those share with us. A copy of
# ours could be older than the driver needs.
has_itself() {
    case $1 in
    ld-linux* | libc.so.* | libm.so.* | libdl.so.* | libpthread.so.* | librt.so.* | libresolv.so.* | libgcc_s.so.*) ;;
    libEGL.so.* | libGLESv2.so.* | libGLdispatch.so.* | libgbm.so.* | libvulkan.so.*) ;;
    libudev.so.* | libexpat.so.* | libstdc++.so.* | libxcb.so.* | libXau.so.* | libXdmcp.so.*) ;;
    *) return 1 ;;
    esac
}
needed_by() { readelf --dynamic "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]$/\1/p'; }

# license <library of the system>: what it says about itself, and its texts.
license() {
    package=$(rpm --query --file --queryformat '%{NAME}\n' "$1" | head -n 1)
    texts=$root/share/doc/plumora/licenses/$package
    [ ! -d "$texts" ] || return 0
    mkdir -p "$texts"
    about='%{NAME} %{VERSION}-%{RELEASE} of AlmaLinux 9: %{LICENSE}\n%{URL}\nMade from %{SOURCERPM}\n'
    rpm --query --queryformat "$about" "$package" > "$texts/ABOUT"
    rpm --query --licensefiles "$package" | while IFS= read -r file; do
        [ ! -f "$file" ] || cp -L "$file" "$texts/"
    done
    [ "$(find "$texts" -type f | wc -l)" -gt 1 ] || echo "$package: has no text of its license, only its name" >&2
}

# The programs look for this one only when they run.
cp -L $own/lib/libwayland-client.so.0 "$place/lib/"
find "$root/bin" "$place" -type f | while IFS= read -r file; do
    ! readelf --file-header "$file" > /dev/null 2>&1 || echo "$file"
done > /tmp/open
while [ -s /tmp/open ]; do
    file=$(head -n 1 /tmp/open)
    sed -i 1d /tmp/open
    for name in $(needed_by "$file"); do
        ! has_itself "$name" || continue
        [ ! -e "$place/lib/$name" ] || continue
        from=$own/lib/$name
        if [ ! -e "$from" ]; then
            from=$(ldconfig -p | awk -v name="$name" '$1 == name && /64/ { print $NF; exit }')
            [ -n "$from" ] || { echo "$name: nobody has it, and ${file##*/} needs it" >&2; exit 1; }
            license "$(readlink -f "$from")"
        fi
        cp -L "$from" "$place/lib/$name"
        chmod 755 "$place/lib/$name"
        echo "$place/lib/$name" >> /tmp/open
    done
done
rm /tmp/open

# Strip comes first: it does not know the files that patchelf has changed.
find "$place" -type f -exec strip --strip-unneeded {} +
find "$place/lib" -type f -exec patchelf --set-rpath '$ORIGIN' {} \;
find "$place" -maxdepth 1 -type f -exec patchelf --set-rpath '$ORIGIN/lib' {} \;
find "$root/bin" -type f -exec patchelf --set-rpath '$ORIGIN/../lib/plumora/lib' {} \;
# How the devices behave that need it, for the version of libinput that is here.
cp -r /usr/share/libinput "$place/"
