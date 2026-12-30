#!/bin/sh
# Makes the package sources out of the packages of a release: make-sources.sh <packages> <folder> [address]
# Every list in them is signed with the only secret key that gpg has here, or that PLUMORA_KEY names. What apt, dnf,
# zypper and pacman install is in a list with its sum, so that nobody between can change it.
# It needs apt-ftparchive, createrepo_c, repo-add with bsdtar, and gpg.
set -eu
[ $# -ge 2 ] || { sed -n 's/^# //p' "$0" >&2; exit 2; }
packages=$(cd "$1" && pwd)
mkdir -p "$2"
folder=$(cd "$2" && pwd)
address=${3:-https://thirawat27.github.io/plumora/packages}

stop() {
    echo "make-sources: $1" >&2
    exit 1
}

[ -z "$(ls -A "$folder")" ] || stop "$folder is not empty"
key=${PLUMORA_KEY:-$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" && was == "sec" { print $10 } $1 != "fpr" || was == "sec" { was = $1 }')}
[ "$(echo "$key" | wc -w)" = 1 ] || stop "there has to be one secret key, or a name in PLUMORA_KEY"
sign() { gpg --batch --yes --local-user "$key" "$@"; }

# Puts the one package with such a name into the place. A source without it would look whole and bring nothing.
only() { # what the name looks like
    file=$(cd "$packages" && printf "%s\n" * | grep -x "$1") || stop "there is no $1"
    [ "$(echo "$file" | wc -l)" = 1 ] || stop "more than one is a $1"
    cp "$packages/$file" "$place/"
}

# A release from before a system had a package has no file for it, and then there is no source either.
if_there() { # the command and its name of the source, then what the names look like
    command=$1 name=$2
    shift 2
    for wanted; do
        shift
        if printf "%s\n" "$packages"/* | sed 's|.*/||' | grep -qx "$wanted"; then
            set -- "$@" "$wanted"
        else
            echo "make-sources: there is no $wanted for $name" >&2
        fi
    done
    [ $# -eq 0 ] || "$command" "$name" "$@"
}

gpg --batch --armor --export "$key" > "$folder/plumora.asc"
gpg --batch --export "$key" > "$folder/plumora.gpg"

# apt. Debian and Ubuntu have the same names of versions with other files.
apt_source() { # the distribution, then what the names look like
    suite=$1
    shift
    place=$folder/apt/pool/$suite
    mkdir -p "$place"
    machines=
    for name; do
        only "$name"
        machine=${file##*_}
        machines="$machines ${machine%.deb}"
    done
    for machine in $machines; do
        lists=dists/$suite/main/binary-$machine
        mkdir -p "$folder/apt/$lists"
        (cd "$folder/apt" && apt-ftparchive --arch "$machine" packages "pool/$suite") > "$folder/apt/$lists/Packages"
        [ "$(grep -c '^Package: plumora$' "$folder/apt/$lists/Packages")" = 1 ] || stop "$suite has no plumora for $machine"
        gzip --best --no-name --keep "$folder/apt/$lists/Packages"
    done
    apt-ftparchive -o "APT::FTPArchive::Release::Origin=Plumora" -o "APT::FTPArchive::Release::Label=Plumora" \
        -o "APT::FTPArchive::Release::Suite=$suite" -o "APT::FTPArchive::Release::Codename=$suite" \
        -o "APT::FTPArchive::Release::Components=main" -o "APT::FTPArchive::Release::Architectures=${machines# }" \
        release "$folder/apt/dists/$suite" > "$folder/Release"
    mv "$folder/Release" "$folder/apt/dists/$suite/Release"
    sign --clearsign --output "$folder/apt/dists/$suite/InRelease" "$folder/apt/dists/$suite/Release"
    sign --armor --detach-sign --output "$folder/apt/dists/$suite/Release.gpg" "$folder/apt/dists/$suite/Release"
    cat > "$folder/$suite.sources" <<END
Types: deb
URIs: $address/apt
Suites: $suite
Components: main
Signed-By: /usr/share/keyrings/plumora.gpg
END
}
apt_source trixie 'plumora_[0-9.]*_amd64\.deb' 'plumora_[0-9.]*_arm64\.deb'
for suite in resolute:ubuntu26\\.04 forky:forky stonking:ubuntu26\\.10; do
    file="plumora_[0-9.]*-${suite#*:}"
    if_there apt_source "${suite%:*}" "${file}_amd64\\.deb" "${file}_arm64\\.deb"
done

# dnf and zypper. The packages have no mark of their own: the signed list has the sum of each.
rpm_source() { # the name, what the files look like: one for each kind of computer
    system=$1
    shift
    place=$folder/rpm/$system
    mkdir -p "$place"
    for name; do only "$name"; done
    createrepo_c --quiet "$place"
    sign --armor --detach-sign --output "$place/repodata/repomd.xml.asc" "$place/repodata/repomd.xml"
    gpg --batch --armor --export "$key" > "$place/repodata/repomd.xml.key"
    cat > "$folder/$system.repo" <<END
[plumora]
name=Plumora
baseurl=$address/rpm/$system
enabled=1
gpgcheck=0
repo_gpgcheck=1
gpgkey=$address/plumora.asc
END
}
for system in fedora44:fc44 fedora45:fc45 tumbleweed:tw leap16.0:lp160 leap16.1:lp161; do
    file="plumora-.*\\.${system#*:}"
    if_there rpm_source "${system%:*}" "$file\\.x86_64\\.rpm" "$file\\.aarch64\\.rpm"
done

# pacman wants a mark for each package too.
place=$folder/arch
mkdir -p "$place"
only 'plumora-.*-x86_64\.pkg\.tar\.zst'
(
    cd "$place"
    for file in *.pkg.tar.zst; do sign --detach-sign "$file"; done
    repo-add --quiet --sign --key "$key" plumora.db.tar.gz ./*.pkg.tar.zst
    # The page has no links from one file to another.
    for file in db files; do
        rm -f "plumora.$file" "plumora.$file.sig"
        mv "plumora.$file.tar.gz" "plumora.$file"
        mv "plumora.$file.tar.gz.sig" "plumora.$file.sig"
    done
)
