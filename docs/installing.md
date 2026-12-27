# Installing Plumora

Plumora is the package `undora-desktop`. The login screen then offers "Plumora", beside the desktops that are there already,
and nothing changes for them. There is no release with these packages yet; until then
[take them out of the container](#packages-out-of-the-container) or [build them](#build-the-package-yourself).

| Distribution | Package | Install it | Remove it |
|---|---|---|---|
| Debian 13 | `undora-desktop_…_amd64.deb` or `…_arm64.deb` | `sudo apt install ./undora-desktop_….deb` | `sudo apt purge undora-desktop` |
| Ubuntu 26.04 | `undora-desktop_…-ubuntu26.04_amd64.deb` | `sudo apt install ./undora-desktop_….deb` | `sudo apt purge undora-desktop` |
| Arch | `undora-desktop-…-x86_64.pkg.tar.zst` | `sudo pacman -U undora-desktop-….pkg.tar.zst` | `sudo pacman -R undora-desktop` |
| Fedora 44 | `undora-desktop-….fc44.x86_64.rpm` | `sudo dnf install ./undora-desktop-….rpm` | `sudo dnf remove undora-desktop` |
| openSUSE Tumbleweed | `undora-desktop-….tw.x86_64.rpm` | `sudo zypper install --allow-unsigned-rpm ./undora-desktop-….rpm` | `sudo zypper remove undora-desktop` |

A package is for the version of the distribution in its name, because our labwc uses the libraries of that version. Arch and
Tumbleweed get new libraries all the time. When our labwc does not start after such an update, the session takes the labwc
of the distribution, without our changes to it, until there is a new package.

What only [Undora OS](https://github.com/thirawat27/undora-os) has, such as restore points and guests, is not shown.
[What Plumora asks of the system](plumora.md) has the list.

**What is different:**

- **Arch:** the lock screen speaks English in the languages that gtklock itself does not know. Pacman would refuse a later
  gtklock that brings a file which is there already.
- **openSUSE** has neither Galculator nor Xarchiver. The start menu does sums itself, and archives open with another program.

## Try it in a container

`ghcr.io/thirawat27/plumora` is Debian with Plumora and a page that shows it, for x86-64 and ARM. It needs only Docker: no
graphics card and no Wayland.

```sh
docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora:main
```

Open http://localhost:6080. The desktop takes the size of the page. Add `-e LANG=th_TH.UTF-8` before the name of the image for
Thai, or the same for another language.

- **There is no password.** `127.0.0.1` in the command lets only your own computer in; do not leave it out.
- The keys that your own system or the browser takes, such as the Windows key, do not arrive. The bar and the menus open with the
  pointer.
- There is no sound, and nothing in the panel about networks: these need a real computer.
- `main` is the newest code that has passed all checks. When there is a release, `latest` and its number are that release.

## Packages out of the container

The image also has the packages of all distributions, from the same build:

```sh
docker run --rm ghcr.io/thirawat27/plumora:main package ubuntu > undora-desktop.deb
```

The names are `debian`, `ubuntu`, `arch`, `fedora` and `opensuse`; the file must end in `.deb`, `.pkg.tar.zst` or `.rpm`. `package`
alone lists them. In Windows PowerShell, which changes such files, use `cmd /c "docker run … > undora-desktop.deb"`.
The table above has the command that installs the file.

## Build the package yourself

`cargo plumora package` makes the one for Debian 13. For the others, there are two steps:

1. `cargo plumora parts <new folder>` builds what is the same on all of them. It needs [the tools](../README.md#build-it), on any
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
built, and `files/usr/libexec/undora-fit` runs after the installation and, with `undo`, before the removal. The session needs
systemd and glibc 2.39 or newer.
