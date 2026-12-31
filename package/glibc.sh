#!/bin/sh
# Says which version of glibc each program or library needs, and fails when one needs a newer one than the oldest
# distribution has for which Plumora is built: glibc.sh <program or library>...
set -eu
limit=2.34
[ $# -gt 0 ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }

for file; do
    said=$(readelf --version-info --wide "$file")
    # A weak one does not count: the program starts without it, and asks whether it is there before it uses it.
    echo "$said" | awk -v file="${file##*/}" -v limit=$limit '
        function newer(one, other,   a, b) {
            split(one, a, "."); split(other, b, ".")
            return a[1] != b[1] ? a[1] + 0 > b[1] + 0 : a[2] + 0 > b[2] + 0
        }
        # What a library itself offers stands in a part of its own.
        /^Version needs section/ { needs = 1 }
        /^Version definition section/ { needs = 0 }
        needs && match($0, /Name: GLIBC_[^ ]+/) && !/Flags: .*WEAK/ {
            version = substr($0, RSTART + 12, RLENGTH - 12)
            if (version !~ /^[0-9.]+$/) { print file ": needs GLIBC_" version; bad = 1 }
            else if (newer(version, most)) most = version
        }
        BEGIN { most = "0" }
        END {
            print file ": glibc " most
            if (newer(most, limit)) { print file ": that is newer than " limit; bad = 1 }
            exit bad
        }' || failed=1
done
exit ${failed:-0}
