<p align="center"><img src="assets/logo/plumora.svg" width="128" alt="The logo of Plumora"></p>
<h1 align="center">Plumora</h1>
<p align="center">A calm desktop for Linux: a floating bar, a start menu that also finds files and does sums, windows that arrange themselves, separate workspaces on every screen, and settings in one place.</p>
<p align="center"><b><a href="https://thirawat27.github.io/plumora/">Try it in the browser</a></b></p>
<p align="center">Made by <a href="https://github.com/thirawat27">Thirawat27</a> · The desktop of <a href="https://github.com/thirawat27/undora-os">Undora OS</a></p>

![Half a minute with Plumora: the start menu, windows that arrange themselves, the overview, the panel, dark mode and the accent color](docs/screenshots/tour.webp)

> [!NOTE]
> Plumora has been tested in virtual machines only, never on a real computer. There is no release yet.

## Showcase

All pictures are of the running desktop, in Thai unless they say something else.

<table>
<tr>
<td width="50%"><img src="docs/screenshots/desktop-light.png" alt="The desktop"><br>The desktop, with a clock that fits the wallpaper</td>
<td width="50%"><img src="docs/screenshots/desktop-dark.png" alt="Dark mode"><br>Dark mode: one switch for the desktop and the programs</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/menu.png" alt="The start menu"><br>The start menu</td>
<td width="50%"><img src="docs/screenshots/search.png" alt="The search has the result of a sum"><br>Type to find a program, a file or a setting, or to do a sum</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/panel.png" alt="The control panel, with the Thai calendar"><br>The panel, with the calendar of your language</td>
<td width="50%"><img src="docs/screenshots/notices.png" alt="Three messages"><br>Messages, each with an icon of its own</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/overview.png" alt="The overview with three windows and four workspaces"><br>All windows at once as they look now, and the workspaces</td>
<td width="50%"><img src="docs/screenshots/tiled.png" alt="Two windows side by side"><br>Windows that arrange themselves, if you want</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/settings.png" alt="The settings"><br>The settings in one place, with a search</td>
<td width="50%"><img src="docs/screenshots/settings-dark.png" alt="The settings in dark mode with a teal accent"><br>Any color for the accent, here in dark mode</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/settings-bar.png" alt="The settings of the bar"><br>The bar above or below, at the start or in the middle</td>
<td width="50%"><img src="docs/screenshots/languages.png" alt="The list of languages"><br>The languages, with a search</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/clipboard.png" alt="The clipboard history"><br>Clipboard history</td>
<td width="50%"><img src="docs/screenshots/send.png" alt="A QR code for a file"><br>Send a file to a phone with a QR code</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/lock.png" alt="The lock screen"><br>The lock screen, in your color</td>
<td width="50%"><img src="docs/screenshots/arabic.png" alt="The desktop in Arabic"><br>Languages written from right to left, here Arabic</td>
</tr>
</table>

## What sets it apart

- The bar, the menu, the panel, the overview and the settings are one program in Rust, so they look and behave alike.
- Every screen is a desktop of its own, with its own workspaces, bar and overview.
- Windows stay where you put them, or arrange themselves in halves, in a row or one at a time.
- Text typed in the wrong keyboard layout is repaired with one shortcut.
- It speaks 26 languages. 12 of them were translated by a machine and wait for native speakers.
- It stands beside the desktops that are there already, and changes nothing for them.

[The desktop](docs/desktop.md) has every page of the settings and all keys.

## Try it with Docker

```sh
docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora:main
```

Then open http://localhost:6080: that is the real desktop, in a page. Nothing on your computer changes, and nothing stays when
you stop it. [More about the container](docs/installing.md#try-it-in-a-container).

## Install it

A container cannot be the desktop of a computer, so to use Plumora every day you install its package, `undora-desktop`. Version 0.1 is in the package repository of Undora OS, for
[Debian 13](https://github.com/thirawat27/undora-os/blob/main/docs/installing.md#install-only-the-desktop-on-debian-13).

From 0.2 on there are also packages for Ubuntu 26.04, Arch, Fedora 44 and openSUSE Tumbleweed. Until that version is released,
you can [take them out of the container](docs/installing.md#packages-out-of-the-container) or build them. [Installing Plumora](docs/installing.md) has the steps, and says what is different on each one.

## Build it

On Debian 13, or on Windows through WSL2 with Debian. It needs:

- [Rust](https://rustup.rs/) 1.92 or newer, and [Zig](https://ziglang.org/download/) (0.17.1 is used here), which only links the desktop
  for Linux
- In Debian:

```sh
sudo apt install --no-install-recommends ca-certificates curl gcc libc6-dev librsvg2-bin mkosi
rustup target add x86_64-unknown-linux-musl x86_64-unknown-linux-gnu
```

| Command | What it does |
|---|---|
| `cargo plumora package` | Builds the package in `~/.cache/plumora`. The first time it also builds labwc, which takes some minutes and has to run as root |
| `cargo plumora unit` | Runs the tests of the command `undora` |
| `cargo plumora parts <new folder>` | Builds what is the same on all distributions, for [the package of another one](docs/installing.md#build-the-package-yourself) |
| `cargo plumora words` | Brings the files with translations up to date with the texts in the code |
| `sudo sh tools/check-desktop-package.sh <undora-desktop.deb> <new folder>` | Installs the package on a plain Debian 13 in a folder, removes it, and compares |
| `tools/check-package.sh`, `tools/machine/start` | The same in a container of another distribution, and its use in a virtual machine. Their first lines say how |
| `sh tools/make-site.sh <new folder>` | Puts the web page together |

The last word can be the architecture, `amd64` or `arm64`. If WSL has more than one system, set `UNDORA_WSL_DISTRO` to the
one to use.

## What is where

| Folder | What it holds |
|---|---|
| `crates/undora-desktop` | The bar, the menu, the panel, the settings, the icons on the desktop and the login screen |
| `crates/undora` | The command `undora` with the tools: pictures, recording, text out of pictures, typing |
| `crates/undora-shared` | Windows and what else the tools share with the rest of Undora OS |
| `crates/undora-words` | Reads the translations that are files, one for each language |
| `crates/undora-cursors`, `undora-sounds`, `undora-wallpapers` | Make the pointers, the sounds and the wallpapers from code |
| `crates/undora-icons-screen` | Lets the desktop icons of Xfce work with labwc, for those who want them back |
| `labwc` | The sources of labwc and wlroots, with our patches |
| `files` | Settings and scripts, as they lie on the computer |
| `package` | `collect` puts all files together, `make` builds the package of the distribution on which it runs, and each family has a folder |
| `web` | [The web page](https://thirawat27.github.io/plumora/) |
| `experiments` | A compositor of our own, which is not a part of Plumora yet |

[What Plumora asks of the system](docs/plumora.md) is the contract with the rest of Undora OS, and [the plan](docs/ROADMAP.md) says
what comes next.

## License

[GPL-3.0-only](LICENSE), as Undora OS.
