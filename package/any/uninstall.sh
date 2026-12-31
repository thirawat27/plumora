#!/bin/sh
# Removes what install.sh has installed, and nothing else: uninstall.sh [--prefix <folder>]
#   --prefix <folder>   where it is, /usr/local if nothing else is said. The one that lies there knows it by itself
# The settings of each person stay.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
case $#${1:-} in
0) list=$here/installed; [ -e "$list" ] || list=/usr/local/lib/plumora/installed ;;
2--prefix) list=${2%/}/lib/plumora/installed ;;
1--prefix=*) list=${1#*=}; list=${list%/}/lib/plumora/installed ;;
*) sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
esac
[ -f "$list" ] || { echo "uninstall.sh: there is no Plumora: $list does not exist" >&2; exit 1; }
[ -w "$list" ] || { echo "uninstall.sh: you may not remove it" >&2; exit 1; }
! grep -qE '^[^/]|^$|/\.\.(/|$)' "$list" || { echo "uninstall.sh: $list is broken" >&2; exit 1; }

all=$(cat "$list")
echo "$all" | grep -v '/$' | while IFS= read -r file; do rm -f "$file"; done
rm -f "$list"
# The folders that it has made, the inner ones first. One that holds something else by now stays.
echo "$all" | grep '/$' | sort -r | while IFS= read -r folder; do rmdir "$folder" 2> /dev/null || true; done
echo "Plumora is gone."
