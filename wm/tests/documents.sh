#!/bin/sh
# Compares the documents with the program: documents.sh [--write] <luminus>
# The tables of settings, actions and keys have to be those of the program, and all examples and links have to be right.
# With --write the tables are written anew, between their two remarks. Everything else is still checked.
set -eu
write=no
[ "${1:-}" != --write ] || { write=yes; shift; }
[ $# -eq 1 ] || { sed -n '2,/^set/s/^# \{0,1\}//p' "$0" >&2; exit 2; }
luminus=$1
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/tables" "$work/blocks"
failed=0

wrong() {
    echo "$*"
    failed=1
}

"$luminus" example > "$work/example"
"$luminus" actions > "$work/actions"
[ -s "$work/example" ] && [ -s "$work/actions" ] || { echo "$luminus says nothing"; exit 1; }

# A setting stands alone below its help, and what the program says about nonsense is what it takes. Lines such as "key", of
# which there can be many, say something else, or nothing.
awk '
    function finish() {
        if (count == 1) print name "\t" value "\t" help
        count = 0
        help = ""
    }
    /^# These keys/ { exit }
    /^# / { help = help (help != "" ? " " : "") substr($0, 3) }
    /^#[^ ].*=/ {
        name = substr($0, 2)
        sub(/ *=.*/, "", name)
        value = substr($0, index($0, "=") + 2)
        count++
    }
    /^$/ { finish() }' "$work/example" > "$work/single"
cut -f1 "$work/single" | sed 's/$/ = ?/' > "$work/nonsense"
"$luminus" check "$work/nonsense" > "$work/said" || true
awk -F '\t' '
    FNR == NR { if (match($0, /^Line [0-9]+: /)) said[substr($0, 6, RLENGTH - 7) + 0] = substr($0, RLENGTH + 1); next }
    {
        takes = FNR in said ? said[FNR] : "text"
        if (FNR in said ? index(takes, "\"" $1 "\" ") != 1 : $1 ~ /^(start$|environment )/) next
        sub(/^"[^"]*" (is either|has to be) /, "", takes)
        sub(/^a number from /, "", takes)
        sub(/^a color .*/, "a color", takes)
        print $0 "\t" takes
    }' "$work/said" "$work/single" > "$work/settings"
# Below the actions and an empty line stands what `if` and `each` can ask for.
awk '/^$/ { exit } { name = substr($0, 1, 24); sub(/ +$/, "", name); print name "\t" substr($0, 26) }' "$work/actions" \
    > "$work/list"
sed -n '/^$/,$s/^Behind [^:]*: *//p' "$work/actions" | sed 's/, */\n/g' > "$work/asked"
[ -s "$work/asked" ] || { echo "$luminus does not say what \"if\" can ask for"; exit 1; }
# The nine keys for nine workspaces are one line.
sed -n '/^# These keys/,$s/^#\([^ ].*[^ ]\)  *=  *\(.*\)$/\1	\2/p' "$work/example" | awk -F '\t' '
    function finish() { if (from != "") print from (count > 1 ? "\t" till : "\t"); from = "" }
    {
        shape = $0
        digits = gsub(/[1-9]/, "#", shape)
        if (digits == 2 && shape == last) { till = $0; count++; next }
        finish(); from = $0; count = 1; last = digits == 2 ? shape : ""
    }
    END { finish() }' > "$work/keys"

# For the pages

page='
    function code(text) { gsub(/\|/, "\\|", text); return text ~ /`/ ? "`` " text " ``" : text != "" ? "`" text "`" : "" }
    function plain(text) { gsub(/</, "\\&lt;", text); gsub(/\*/, "\\*", text); gsub(/\|/, "\\|", text); return text }'
awk -F '\t' "$page"'
    BEGIN { print "| Setting | It takes | Without it | What it is |\n|---|---|---|---|" }
    { print "| " code($1) " | " $4 " | " ($2 != "" ? code($2) : "empty") " | " plain($3) " |" }' \
    "$work/settings" > "$work/tables/settings"
awk -F '\t' "$page"'
    BEGIN { print "| Action | What it does |\n|---|---|" }
    { print "| " code($1) " | " plain($2) " |" }' "$work/list" > "$work/tables/actions"
awk -F '\t' "$page"'
    BEGIN { print "| Key | Action |\n|---|---|" }
    { sub(/^key /, "", $1); sub(/^key /, "", $3) }
    { print "| " code($1) ($3 != "" ? " to " code($3) : "") " | " code($2) ($4 != "" ? " to " code($4) : "") " |" }' \
    "$work/keys" > "$work/tables/keys"
awk "$page"'{ all = all (NR > 1 ? ", " : "") code($0) } END { print all }' "$work/asked" > "$work/tables/asked"

# For man

man='
    function plain(text) { gsub(/\\/, "\\e", text); gsub(/-/, "\\-", text); gsub(/`/, "\\(ga", text); return text }
    function line(text) { text = plain(text); return text ~ /^[.\047]/ ? "\\\\&" text : text }'
awk -F '\t' "$man"'
    { print ".TP\n\\fB" plain($1) "\\fR = " ($4 == "text" || $4 == "a color" ? $4 : "\\fI" plain($4) "\\fR") }
    { print line($3) ".\n" ($2 != "" ? "Without it: " plain($2) "." : "Without it: empty.") }' \
    "$work/settings" > "$work/tables/man-settings"
awk -F '\t' "$man"'{ print ".TP\n\\fB" plain($1) "\\fR\n" line($2) "." }' "$work/list" > "$work/tables/man-actions"
awk "$man"'{ all = all (NR > 1 ? ", " : "") plain($0) } END { print all }' "$work/asked" > "$work/tables/man-asked"
{
    printf '.nf\n'
    awk -F '\t' "$man"'{ printf "%-34s= %s\n", plain($1), plain($2) ($4 != "" ? " and so on to " plain($4) : "") }' "$work/keys"
    printf '.fi\n'
} > "$work/tables/man-keys"

# Puts the tables between their remarks.
find "$root/README.md" "$root/CHANGELOG.md" "$root/CONTRIBUTING.md" "$root/SECURITY.md" "$root/docs" "$root/data" \
    -name '*.md' -o -name 'luminus*.[1-9]' | sort > "$work/pages"
while read -r file; do
    awk -v tables="$work/tables" -v used="$work/used" '
        inside && /^(<!--|\.\\") end/ { inside = 0 }
        !inside { print }
        match($0, /^(<!--|\.\\") [a-z-]+: written by /) {
            name = $2
            sub(/:$/, "", name)
            path = tables "/" name
            count = 0
            while ((getline text < path) > 0) { print text; count++ }
            close(path)
            if (count == 0) print "there is no table " name
            print name >> used
            inside = 1
        }
        END { if (inside) print "the table has no end" }' "$file" > "$work/new"
    cmp -s "$file" "$work/new" && continue
    if [ $write = yes ]; then
        cat "$work/new" > "$file"
        echo "${file#"$root/"} is written anew"
    else
        wrong "${file#"$root/"} is not what the program says. \"documents.sh --write\" writes its tables again:"
        diff "$file" "$work/new" | head -n 20 || true
    fi
done < "$work/pages"
for table in "$work/tables"/*; do
    grep -qx "${table##*/}" "$work/used" || wrong "No page has the table ${table##*/}"
done
awk -F '\t' '
    FNR == NR { is_setting[$1] = 1; next }
    /^#[^ ].*=/ {
        name = substr($0, 2)
        sub(/ *=.*/, "", name)
        if (!(name in is_setting)) { sub(/ .*/, "", name); print name }
    }' "$work/settings" "$work/example" | sort -u > "$work/words"
while read -r word; do
    grep -Eq "^\| \`$word .*=" "$root/docs/settings.md" || wrong "docs/settings.md does not tell of lines with \"$word\""
    grep -Eq "^\.B $word .*=" "$root/data/luminus.conf.5" || wrong "data/luminus.conf.5 does not tell of lines with \"$word\""
done < "$work/words"

# Examples: whole files, blocks of settings in the pages, and what "luminus do" is asked for there.
check() { # <file> <what to call it> <the line before its first one>
    said=$("$luminus" check "$1") && return
    wrong "$(echo "$said" | sed -n 's/^Line \([0-9]*\): /\1 /p' | while read -r line rest; do
        echo "$2:$(($3 + line)): $rest"
    done)"
}
for file in "$root"/examples/*.conf; do
    check "$file" "examples/${file##*/}" 0
done
while read -r file; do
    name=${file#"$root/"}
    case $name in *.md) ;; *) continue ;; esac
    awk -v out="$work/blocks/$(echo "$name" | tr / ,)" '
        /^ *```/ { kind = kind == "" ? $0 : ""; sub(/^ *```/, "", kind); block = kind == "" ? "" : out "@" NR; next }
        kind == "conf" { print > block }
        kind == "sh" && /^(\$ )?luminus do / && !/\$[({A-Za-z]/ {
            sub(/^(\$ )?luminus do /, "")
            sub(/ +# .*/, "")
            gsub(/["\047]/, "")
            print "key f1 = " $0 > (out "@" (NR - 1))
        }
        END { if (kind != "") print "a block has no end" > "/dev/stderr" }' "$file"
done < "$work/pages"
blocks=0
for block in "$work/blocks"/*@*; do
    name=$(basename "$block" | tr , /)
    check "$block" "${name%@*}" "${name##*@}"
    blocks=$((blocks + 1))
done

# Links: a file, a heading in it, or both. protocol and package lie beside this folder in the repository of Plumora.
heads() {
    awk '/^ *```/ { inside = !inside } !inside && /^#+ / {
        text = tolower($0)
        sub(/^#+ /, "", text)
        gsub(/[^a-z0-9 _-]/, "", text)
        gsub(/ /, "-", text)
        print text
    }' "$1"
}
links=0
while read -r file; do
    case $file in *.md) ;; *) continue ;; esac
    awk '/^ *```/ { inside = !inside } !inside {
        gsub(/`[^`]*`/, "")
        while (match($0, /\]\([^) ]+\)/)) { print substr($0, RSTART + 2, RLENGTH - 3); $0 = substr($0, RSTART + RLENGTH) }
        }' "$file" > "$work/links"
    while read -r link; do
        case $link in *://* | mailto:*) continue ;; esac
        links=$((links + 1))
        path=${link%%#*} head=
        case $link in *#*) head=${link#*#} ;; esac
        target=$file
        [ -z "$path" ] || target=$(dirname "$file")/$path
        if [ ! -e "$target" ]; then
            beside=$(realpath -m "$target")
            case ${beside#"$root/"} in
            protocol/* | protocol | package/* | package) target=$root/../${beside#"$root/"} ;;
            esac
        fi
        if [ ! -e "$target" ]; then
            wrong "${file#"$root/"}: $link leads nowhere"
        elif [ -n "$head" ] && ! heads "$target" | grep -qxF -- "$head"; then
            wrong "${file#"$root/"}: there is no heading for $link"
        fi
    done < "$work/links"
done < "$work/pages"

[ $failed = 1 ] || echo "$(wc -l < "$work/settings") settings, $(wc -l < "$work/list") actions, $blocks blocks of examples" \
    "and $links links are right"
exit $failed
