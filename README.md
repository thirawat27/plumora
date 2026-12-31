<p align="center"><img src="assets/logo/plumora.svg" width="128" alt="The logo of Plumora"></p>
<h1 align="center">Plumora</h1>
<p align="center">A calm desktop for Linux: a bar wherever you want it, a start menu that also finds files and does sums, windows that arrange themselves, separate workspaces on every screen, and settings in one place.</p>
<p align="center"><b><a href="https://thirawat27.github.io/plumora/">Try it in the browser</a></b></p>
<p align="center">Made by <a href="https://github.com/thirawat27">Thirawat27</a> · The desktop of <a href="https://github.com/thirawat27/undora-os">Undora OS</a></p>

![Half a minute with Plumora: the start menu, windows that arrange themselves, the overview, the panel, dark mode, the accent color and the bar at another edge](docs/screenshots/tour.webp)

> [!IMPORTANT]
> There are two Plumoras at the moment. **0.4.0** is the one that you can install and try, and the one that these pictures
> and this page tell of. **1.0.0** is being written anew on this branch, and is not ready to be used:
> [how far it is](#the-new-one-100).
>
> Both have been tested in virtual machines only, never on a real computer.

## Showcase

All pictures are of the running 0.4.0, in English unless they say something else.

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
<td width="50%"><img src="docs/screenshots/panel.png" alt="The control panel with what plays and the calendar, with points below days that have appointments"><br>The panel, with the calendar of your language</td>
<td width="50%"><img src="docs/screenshots/notices.png" alt="Three messages: a chat with buttons for an answer, a new picture, and files that are being copied"><br>Messages, each with an icon of its own, and answers in place</td>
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
<td width="50%"><img src="docs/screenshots/settings-bar.png" alt="The settings of the bar, with a small view of the screen"><br>The settings of the bar</td>
<td width="50%"><img src="docs/screenshots/languages.png" alt="The list of languages"><br>The languages, with a search</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/clipboard.png" alt="The clipboard history"><br>Clipboard history</td>
<td width="50%"><img src="docs/screenshots/send.png" alt="A QR code for a file"><br>Send a file to a phone with a QR code</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/lock.png" alt="The lock screen with a note, the music and the number of messages"><br>The lock screen, in your color</td>
<td width="50%"><img src="docs/screenshots/arabic.png" alt="The desktop in Arabic"><br>Languages written from right to left, here Arabic</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/bars.png" alt="A large bar at the left edge and a small one above"><br>Several bars, each with its own size and parts</td>
<td width="50%"><img src="docs/screenshots/arrange-bar.png" alt="The page on which a bar is arranged"><br>Arrange a bar: its edge, its size and its parts</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/things.png" alt="A photo, a note, two clocks, what plays and a month on the desktop"><br>Clocks, photos, notes and what plays on the desktop</td>
<td width="50%"><img src="docs/screenshots/extension-ask.png" alt="The weather asks for the internet and to start programs"><br>An extension asks before it is turned on</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/accessibility.png" alt="The settings for accessibility, with a sign above that Shift waits for the next key"><br>Help for seeing, hearing and moving, with a sign for the keys that wait</td>
</tr>
</table>

## What you can do with it

- **Arrange everything.** The bar stands at any edge of the screen, as large as you like, and there can be several, or other
  ones on each screen. You choose what stands on it, and where. Clocks, photos, notes and what plays have a place on the
  desktop.
- **Let the windows make room for each other**, in halves, in a row or one at a time, or put them where you want them. Super+T
  changes between these.
- **Keep windows that belong together in one place.** Rest a window on the title of another one, or press Super+G, and they
  become tabs, whatever programs they are of.
- **Keep a player or your notes at hand.** Super+Alt+S puts a window aside, and Super+S shows it on whatever workspace you are.
- **Go on typing.** A window that wants something gets a dot, and does not take the keyboard from the one that you use.
- **Type to find.** Press Super and type for a program, a file, an open window or a setting, for a sum or for a timer.
- **Answer messages** where they appear. Each program has its own rules, and "Do not disturb" can begin and end by itself.
- **See your appointments** in the calendar, your own and those from the web, with a reminder before they begin.
- **Take back what you did to the files on the desktop**, step by step with Ctrl+Z.
- **Leave the computer with a note**, such as "Back at three". The lock screen is Plumora's own. It shows what plays and how
  many messages have come, but not what is in them, and it stays shut when a part of it crashes.
- **Use it without seeing, or with one hand.** The screen reader Orca reads the desktop aloud, and everything is reached with
  the keyboard. There are sticky keys, a pointer that clicks when it rests, a flash in place of sounds, a magnifier and a
  keyboard on the screen.
- **Add more with extensions.** Each one runs in a closed room, and gets only what you allowed. The weather, breaks and the time
  elsewhere come with Plumora.

[The desktop](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/desktop.md) has every page of the settings and all keys.

## What is different here

- Every screen is a desktop of its own, with its own workspaces, bar and overview.
- A screen that others look at, such as a projector, can be a stage: the bar and the messages leave it, and its picture can be
  held while you prepare the next window.
- Text typed in the wrong keyboard layout is repaired with one shortcut.
- The bar, the menu, the panel, the lock and the settings are of one kind, written in Rust, so they look and behave alike.
- It speaks 128 languages. 114 of them were translated by a machine, and [every correction is welcome](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/desktop.md#languages).
- It stands beside the desktops that are there already, and changes nothing for them.

What 0.4.0 does not have, and what is left out on purpose, is in [its plan](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/ROADMAP.md).

## The new one, 1.0.0

Everything is written anew, so that it can grow: each part of the desktop is a program of its own, and one that crashes comes
back while the others go on. It is meant to look and to work as 0.4.0 does, with more in it. Of that, there are already:

- **The window manager**, [Luminus](https://github.com/thirawat27/luminus): windows that arrange themselves, tabs, real blur
  behind the bar, and round corners. It is a project of its own now.
- **The bar**, one or several at any edge, with your programs, small live pictures of the windows, the icons and numbers of
  programs, the network, the sound, the battery and the clock. It goes away while a window fills the screen.
- **The settings**, with a search and twelve pages: how the desktop looks, the bar, windows, displays, sound, the mouse and the
  touchpad, the keyboard, the network, power, the usual programs, the time, and about the computer. What you choose
  for the desktop is kept [in one file](docs/settings.md).
- **The command** [`plumora`](docs/command.md) for scripts and keys.
- **New icons, cursors and wallpapers**, light and dark.
- **English, Thai and Arabic.** The other languages of 0.4.0 follow.

The start menu, the messages, the panel, the overview, the lock screen and everything else are still to come. What is done, what
is next and why is in [the plan](docs/PLAN.md), in Thai.

## Try it with Docker

```sh
docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora
```

Then open http://localhost:6080: that is the real desktop, 0.4.0, in a page. Nothing on your computer changes, and nothing stays when
you stop it. [More about the container](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/installing.md#try-it-in-a-container).

## Install it

One command installs 0.4.0, the same on Debian 13 and testing, Ubuntu 26.04 and 26.10, Arch, Fedora 44 and 45, openSUSE
Tumbleweed and Leap 16:

```sh
curl -fsSL https://thirawat27.github.io/plumora/install.sh | sh
```

Then log out and choose "Plumora" at the login screen. Your other desktops stay as they are. The same command brings
Plumora up to date later.

[What the command does](https://github.com/thirawat27/plumora/blob/v0.4.0/web/install.sh) is short to read. [Installing Plumora](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/installing.md) has the files to
[download yourself](https://github.com/thirawat27/plumora/releases/latest), and tells how to remove it again.

## Take part

- **Tell what is wrong** in [an issue](https://github.com/thirawat27/plumora/issues). "About" in the settings has a report
  about your computer to copy, without names, addresses and serial numbers.
- **Better a word** in your language: [how that works](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/desktop.md#languages).
- **Write an extension**, in any language: [a first one](https://github.com/thirawat27/plumora/blob/v0.4.0/docs/extensions.md) has two short files.
- **Build the new one**, as below.

## Build the new one

You need [Rust](https://rustup.rs) and Docker, on Linux or Windows. All that Plumora itself needs is in the containers.

```sh
cargo plumora check             # the rules that the code keeps to
cargo plumora test debian       # all tests, with the window manager
cargo plumora package debian    # a package, in target/plumora/debian
cargo plumora machine debian    # installs it in a virtual machine, uses it there and takes pictures
```

Instead of `debian` it can be `ubuntu`, `fedora` or `arch`. The virtual machine needs QEMU, on Windows that of WSL. The CI does
the same for every change. [The plan](docs/PLAN.md) has the folders of the source, and which part may use which.

## License

[GPL-3.0-only](LICENSE), as Undora OS. [Luminus](https://github.com/thirawat27/luminus), the window manager, is a project of its
own with the Apache License 2.0, and so is its protocol `protocol/luminus-shell.xml`.
