# Installing Plumora

The package is called `plumora`. Your login screen then offers "Plumora", beside the desktops that are there already,
and nothing changes for them. The files are on
[the page of the releases](https://github.com/thirawat27/plumora/releases/latest).

- [With one command](#with-one-command)
- [Choose the file yourself](#choose-the-file-yourself)
- [The first login](#the-first-login)
- [What the recommended packages are for](#what-the-recommended-packages-are-for)
- [What is different on each distribution](#what-is-different-on-each-distribution)
- [The lock screen and your password](#the-lock-screen-and-your-password)
- [Updates](#updates)
- [Go back](#go-back)
- [Try it in a container](#try-it-in-a-container)
- [Packages out of the container](#packages-out-of-the-container)
- [Build it](#build-it)

## With one command

```sh
curl -fsSL https://thirawat27.github.io/plumora/install.sh | sh
```

It finds the package for your distribution in the newest release, looks whether it has arrived whole, and gives it to `apt`,
`pacman`, `dnf` or `zypper`, which asks before it changes anything. On Arch it also installs [the packages that most people
want](#what-the-recommended-packages-are-for), and brings the whole system up to date, as Arch asks for. On a system without a
package it says so and changes nothing.

To read it first:

```sh
curl -fsSLO https://thirawat27.github.io/plumora/install.sh
less install.sh
sh install.sh
```

## Choose the file yourself

Each release has these files on [its page](https://github.com/thirawat27/plumora/releases). The names are those of version
0.4.0:

| Distribution | File | Install it |
|---|---|---|
| Debian 13 | `plumora_0.4.0_amd64.deb`, for 64-bit ARM `plumora_0.4.0_arm64.deb` | `sudo apt install ./plumora_0.4.0_amd64.deb` |
| Debian testing | `plumora_0.4.0-forky_amd64.deb` | `sudo apt install ./plumora_0.4.0-forky_amd64.deb` |
| Ubuntu 26.04 | `plumora_0.4.0-ubuntu26.04_amd64.deb` | `sudo apt install ./plumora_0.4.0-ubuntu26.04_amd64.deb` |
| Ubuntu 26.10 | `plumora_0.4.0-ubuntu26.10_amd64.deb` | `sudo apt install ./plumora_0.4.0-ubuntu26.10_amd64.deb` |
| Arch | `plumora-0.4.0-1-x86_64.pkg.tar.zst` | `sudo pacman -U plumora-0.4.0-1-x86_64.pkg.tar.zst` |
| Fedora 44 | `plumora-0.4.0-1.fc44.x86_64.rpm` | `sudo dnf install ./plumora-0.4.0-1.fc44.x86_64.rpm` |
| Fedora 45 | `plumora-0.4.0-1.fc45.x86_64.rpm` | `sudo dnf install ./plumora-0.4.0-1.fc45.x86_64.rpm` |
| openSUSE Tumbleweed | `plumora-0.4.0-1.tw.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./plumora-0.4.0-1.tw.x86_64.rpm` |
| openSUSE Leap 16.0 | `plumora-0.4.0-1.lp160.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./plumora-0.4.0-1.lp160.x86_64.rpm` |
| openSUSE Leap 16.1 | `plumora-0.4.0-1.lp161.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./plumora-0.4.0-1.lp161.x86_64.rpm` |

A package is for the version of the distribution in this table, because our labwc uses the libraries of that version. The one of
Debian does not fit Ubuntu, and the other way round. For 64-bit ARM the names end in `arm64.deb` and `aarch64.rpm`; only Arch has
none.

The files on this page are not signed, but those in [the package sources](#updates) are. `SHA256SUMS`, on the same page, tells whether a file has arrived whole:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

## The first login

Log out, and choose "Plumora" at your login screen, where other desktops are chosen too: in GDM behind the wheel at the
bottom, in SDDM in a corner. The login screen itself stays the one that you have. A computer with only a terminal needs one
first, such as GDM or SDDM.

A graphics card with Vulkan is better. Without one the processor draws the desktop, and everything moves less smoothly.

What only [Undora OS](https://github.com/thirawat27/undora-os) has, such as restore points, guests, the firewall in the
settings and our own login screen, is not there. [What Plumora asks of the system](plumora.md) has the list.

## What the recommended packages are for

Plumora starts without all of these. What needs one of them is hidden where it is missing, or says what is missing. `apt`,
`dnf` and `zypper` install them together with Plumora. `pacman` only lists them; most people want at least these:

```sh
sudo pacman -S --needed networkmanager udisks2 gvfs upower power-profiles-daemon brightnessctl gammastep bubblewrap
```

| Package | What it is for |
|---|---|
| `network-manager` (`networkmanager`, `NetworkManager`) | Choosing networks in the panel. `nm-connection-editor` has their details, and `dnsmasq` is needed for a hotspot on Arch, Fedora and openSUSE |
| `udisks2`, `gvfs` | USB drives, cards and discs, the trash, folders in the network. Phones and cameras need `gvfs-backends` on Debian and Ubuntu, `gvfs-mtp` and `gvfs-gphoto2` on Arch and Fedora, `gvfs-backends` and `gvfs-backend-gphoto` on openSUSE |
| `file-roller` | Opening and making packed files, such as `.zip` and `.7z`. A `.rar` can be opened but not made, and one with a password needs `unrar`, which is not free software |
| `tumbler` | Small pictures of files |
| `upower` | The batteries of mouse, headset, phone and UPS |
| `power-profiles-daemon` | The energy mode: saving, balanced or fast |
| `brightnessctl`, `gammastep` | The brightness of the screen, and night light |
| `bubblewrap` | The closed room for extensions and for programs. Without it only the three extensions that come with Plumora run |
| `curl` | The weather, and calendars from the web |
| `orca` | The screen reader. `undora add orca` installs a voice with it |
| `iio-sensor-proxy` | The screen that turns with the computer and follows the light of the room |
| `switcheroo-control` | Starting a program on the other graphics card |
| `bolt` | Thunderbolt devices |
| `wl-mirror` | The same picture on two screens |
| `wf-recorder`, `swappy`, `tesseract` | Recording the screen, drawing on a picture, copying text out of a picture |
| `qrencode` | Sending a file to a phone |
| `pavucontrol`, `xfce4-taskmanager` | Sound in detail, and the running programs |
| Letters for Chinese, Japanese and Korean (`fonts-noto-cjk`, `noto-fonts-cjk`), and emoji | Texts in these languages |

Bluetooth, printers and KDE Connect need programs of their own: `blueman`, `system-config-printer` and `kdeconnect`. The settings offer to install them.

## What is different on each distribution

- **Arch and openSUSE Tumbleweed** get new libraries all the time. When our labwc does not start after such an update, the
  session takes the labwc of the distribution, without our changes to it, until there is a new package. Windows then do not
  arrange themselves, and the lock screen has fewer walls: a program that says it is an input method could read what you type
  into it.
- **Arch:** the older lock screen, gtklock, speaks English in the languages that it does not know itself. Pacman would refuse
  a later gtklock that brings a file which is there already.
- **openSUSE** has no Galculator. The start menu does sums itself.
- **Fedora:** Plumora was not tried with SELinux turned on.

## The lock screen and your password

The lock asks PAM, as the login does, and the package brings no PAM file of its own. It takes the first of these that is
there and that you may read:

| File | Where it is |
|---|---|
| `plumora-lock` | Nowhere at first. Whoever looks after the computer can write one, for example for a finger or a card at the lock only |
| `system-auth` | Arch and Fedora |
| `common-auth`, with `common-account` | Debian, Ubuntu and openSUSE |
| `login` | Elsewhere |

It looks in `/etc/pam.d`, `/usr/lib/pam.d` and `/usr/etc/pam.d`. Without any of them, and where our lock cannot start,
gtklock locks the screen.

## Updates

[The command of the installation](#with-one-command) installs the new version over the old one. Your settings stay.

**By themselves**, with everything else on the computer, come new versions from the package sources. The lists in them are
signed, and `apt`, `pacman`, `dnf` and `zypper` refuse what does not fit the key. They begin as soon as the owner has
set the key that signs them; until then the addresses below do not exist.

Debian 13. In place of `trixie` write `forky` on Debian testing, `resolute` on Ubuntu 26.04 and `stonking` on Ubuntu 26.10:

```sh
site=https://thirawat27.github.io/plumora/packages
curl -fsSL $site/plumora.gpg | sudo tee /usr/share/keyrings/plumora.gpg > /dev/null
curl -fsSL $site/trixie.sources | sudo tee /etc/apt/sources.list.d/plumora.sources
sudo apt update && sudo apt install plumora
```

Fedora 44; on Fedora 45 write `fedora45`:

```sh
curl -fsSL https://thirawat27.github.io/plumora/packages/fedora44.repo | sudo tee /etc/yum.repos.d/plumora.repo
sudo dnf install plumora
```

openSUSE Tumbleweed; on Leap write `leap16.0` or `leap16.1` in place of `tumbleweed`:

```sh
sudo zypper addrepo https://thirawat27.github.io/plumora/packages/tumbleweed.repo
sudo zypper install plumora
```

Arch:

```sh
curl -fsSLO https://thirawat27.github.io/plumora/packages/plumora.asc
gpg --show-keys plumora.asc
sudo pacman-key --add plumora.asc
sudo pacman-key --lsign-key FINGERPRINT
printf '[plumora]\nServer = https://thirawat27.github.io/plumora/packages/arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu plumora
```

`FINGERPRINT` is the long number that `gpg --show-keys` shows. `dnf` and `zypper` show it too, and ask whether you trust it.

### The key of the sources

This part is for the owner of the project. Whoever has the secret key can put any program on every computer that uses the
sources, so it is made on a computer of the owner and never written into the repository.

```sh
export GNUPGHOME=$(mktemp -d)
gpg --batch --passphrase '' --quick-generate-key "Plumora packages" ed25519 sign 3y
gpg --armor --export-secret-keys > plumora-secret.asc
```

1. Keep two copies of `plumora-secret.asc` where no network is, such as on two USB drives, together with the file for taking the
   key back that gpg has made in `$GNUPGHOME/openpgp-revocs.d`.
2. On GitHub, open Settings, Environments, `github-pages`, and add the secret `PACKAGE_KEY` with the text of the file. There, and
   not among the secrets of the repository, only the main branch can read it.
3. Delete the file and the folder `$GNUPGHOME` from the computer.
4. Start the workflow "Web page" by hand, or publish a release.

Before the three years are over, `gpg --quick-set-expire` gives the key more time, and everybody has to fetch the public part again.
If the secret key was lost to somebody else, take it back, make another one and say so in the release: every computer then needs
the new key by hand.

## Go back

**To another desktop:** log out and choose it at the login screen. Plumora does not change it.

**To the usual look:** `plumora usual` brings back the look and the bar of the first day.

**To an older part of Plumora:** `plumora setting old-lock yes` brings back the lock screen gtklock, and
`plumora setting old-messages yes` lets mako show the messages. `no` in place of `yes` ends that.

**Without Plumora:**

| Distribution | Remove it |
|---|---|
| Debian, Ubuntu | `sudo apt purge plumora`, and then `sudo apt autoremove` for what came with it |
| Arch | `sudo pacman -Rs plumora` |
| Fedora | `sudo dnf remove plumora` |
| openSUSE | `sudo zypper remove --clean-deps plumora` |

That takes every file of the package away. What you have set yourself stays in your home folder, in case you come back:
`~/.config/plumora`, `~/.config/labwc`, and `~/.local/share/plumora` with your notes and extensions. If you have set
`XDG_CONFIG_HOME` or `XDG_DATA_HOME`, the last two are in those folders.

## Try it in a container

`ghcr.io/thirawat27/plumora` is Debian with Plumora and a page that shows it, for x86-64 and ARM. It needs only Docker: no
graphics card and no Wayland.

```sh
docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora
```

Open http://localhost:6080. The desktop takes the size of the page. Add `-e LANG=th_TH.UTF-8` before the name of the image for
Thai, or the same for another language.

- **There is no password.** `127.0.0.1` in the command lets only your own computer in; do not leave it out.
- The keys that your own system or the browser takes, such as the Windows key, do not arrive. The bar and the menus open with
  the pointer.
- There is no sound, and nothing in the panel about networks: these need a real computer.
- Without a tag you get the newest release. `:0.4.0` is that version, and `:main` the newest code that has passed all checks.

## Packages out of the container

The image also has the packages of all distributions, from the same build:

```sh
docker run --rm ghcr.io/thirawat27/plumora package ubuntu26.04 > plumora.deb
```

The names are `debian`, `debian-testing`, `ubuntu26.04`, `ubuntu26.10`, `arch`, `fedora44`, `fedora45`, `tumbleweed`, `leap16.0` and
`leap16.1`; the file must end in `.deb`, `.pkg.tar.zst` or `.rpm`.
`package` alone lists them. In Windows PowerShell, which changes such files, use `cmd /c "docker run … > plumora.deb"`. [The
table above](#choose-the-file-yourself) has the command that installs the file.

## Build it

On Debian 13, or on Windows through WSL2 with Debian. It needs:

- [Rust](https://rustup.rs/) 1.92 or newer, and [Zig](https://ziglang.org/download/) (0.17.1 is used here), which only links
  the desktop for Linux
- In Debian:

```sh
sudo apt install --no-install-recommends ca-certificates curl gcc libc6-dev librsvg2-bin mkosi
rustup target add x86_64-unknown-linux-musl x86_64-unknown-linux-gnu
```

| Command | What it does |
|---|---|
| `cargo plumora package` | Builds the package in `~/.cache/plumora`. The first time it also builds labwc, which takes some minutes and has to run as root |
| `cargo plumora unit` | Runs the tests of the command `undora` |
| `cargo plumora parts <new folder>` | Builds what is the same on all distributions, for [the package of another one](#build-the-package-yourself) |
| `cargo plumora words` | Brings the files with translations up to date with the texts in the code |
| `sudo sh tools/check-desktop-package.sh <plumora.deb> <new folder>` | Installs the package on a plain Debian 13 in a folder, removes it, and compares |
| `tools/check-package.sh`, `tools/machine/start` | The same in a container of another distribution, and its use in a virtual machine, also to look for views that jump or flicker. Their first lines say how |
| `sh tools/make-site.sh <new folder>` | Puts the web page together |

The last word can be the architecture, `amd64` or `arm64`. If WSL has more than one system, set `UNDORA_WSL_DISTRO` to the
one to use. [Where everything lies](plumora.md#what-is-where) in the source is in its own list.

## Build the package yourself

`cargo plumora package` makes the one for Debian 13. For the others, there are two steps:

1. `cargo plumora parts <new folder>` builds what is the same on all of them. It needs [the tools](#build-it), on any
   system.
2. `package/make <that folder> <new folder>` builds labwc and makes the package, on the distribution itself. It has to run
   as root and installs what it needs to build, so take a container that can be thrown away:

```sh
cargo plumora parts parts
docker run --rm --volume "$PWD:/work" fedora:44 sh /work/package/make /work/parts /work/out
```

`tools/check-package.sh` installs such a package in a new container, looks for missing libraries, removes it and compares all
files. `tools/machine/start` logs in and uses it in a virtual machine.

**Another distribution:** `package/collect` puts all files together, `package/needs` has the names of what labwc needs to be
built, and `files/usr/libexec/plumora-fit` runs after the installation and, with `undo`, before the removal. The session needs
systemd and glibc 2.39 or newer.
