#!/bin/sh
# Makes the repository `luminus` out of that of Plumora: split-luminus.sh <repository of Plumora> <new folder>
# It has wm/ as its root, with protocol/ and, in package/, the patches and the list of the libraries. Their history
# comes along, with its messages, names and dates as they are. Everything else, such as the tags, stays behind. What is
# committed there counts. It works on a clone that it makes itself, changes nothing in the first repository and never
# pushes: the new one does not even know of another one.
set -eu
[ $# = 2 ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
from=$(git -C "$1" rev-parse --show-toplevel) new=$2
for path in wm/meson.build protocol package/patches package/libraries; do
    git -C "$from" cat-file -e "HEAD:$path" || { echo "$from has no $path" >&2; exit 1; }
done
[ ! -e "$new" ] || [ -z "$(ls -A "$new")" ] || { echo "$new is not empty" >&2; exit 1; }

# --no-local copies everything, so that not a single file is shared with the first one.
git -c advice.detachedHead=false clone --quiet --no-local --no-tags --no-checkout "$from" "$new"
cd "$new"
git config core.autocrlf false
git checkout --quiet -B main
git remote remove origin
git for-each-ref --format='%(refname)' | grep -vx refs/heads/main | while read -r ref; do git update-ref -d "$ref"; done

if git filter-repo --version > /dev/null 2>&1; then
    echo "with git filter-repo"
    git filter-repo --force --quiet --preserve-commit-hashes --preserve-commit-encoding \
        --path wm/ --path protocol/ --path package/patches/ --path package/libraries --path-rename wm/:
else
    echo "with plain git, for git filter-repo is not there"
    # Only the names of files change in what git writes out, and never a line of a message.
    git fast-export --no-data --reencode=no --signed-tags=strip refs/heads/main -- \
        wm protocol package/patches package/libraries > .git/all
    LC_ALL=C awk '
        left > 0 { left -= length($0) + 1; if (left < 0) { bad = 1; exit 1 } print; next }
        /^data [0-9]+$/ { left = $2 }
        /^M [0-9]+ [0-9a-f]+ wm\// { sub(/ wm\//, " ") }
        /^D wm\// { sub(/ wm\//, " ") }
        # A name with strange signs stands in quotes, and there is none.
        /^M [0-9]+ [0-9a-f]+ "/ || /^D "/ { bad = 1; exit 1 }
        { print }
        END { exit bad }' .git/all > .git/moved
    git update-ref -d refs/heads/main
    git fast-import --quiet < .git/moved
    rm .git/all .git/moved
fi
git reset --quiet --hard
git reflog expire --expire=now --all
git gc --quiet --prune=now

# Nothing may be lost or changed on the way.
same() { [ "$(git -C "$from" rev-parse "HEAD:$1")" = "$(git rev-parse "HEAD:$2")" ] || { echo "$2 is not what $1 was" >&2; exit 1; }; }
same protocol protocol
same package/patches package/patches
same package/libraries package/libraries
git -C "$from" ls-tree --name-only HEAD:wm | while read -r path; do
    # The folder with the scripts of the package now has the patches as well.
    [ "$path" = package ] || same "wm/$path" "$path"
done
[ -z "$(git status --porcelain)" ] || { echo "$new is not clean" >&2; exit 1; }
echo "$new: $(git rev-list --count HEAD) commits, $(git ls-files | wc -l) files"
