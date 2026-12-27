<p align="center"><img src="assets/plumora.svg" width="128" alt="The logo of Plumora"></p>
<h1 align="center">Plumora</h1>
<p align="center">A calm desktop for Debian 13, written in Rust: a floating bar, a start menu that also finds and counts, a panel, an overview, and settings in one place.</p>
<p align="center">Made by <a href="https://github.com/thirawat27">Thirawat27</a> · The desktop of <a href="https://github.com/thirawat27/undora-os">Undora OS</a></p>

![Half a minute with Plumora: the start menu, windows that arrange themselves, the overview, the panel, dark mode and the accent color](docs/screenshots/tour.webp)

> [!NOTE]
> **The code is not here yet.** Plumora is still developed in [thirawat27/undora-os](https://github.com/thirawat27/undora-os), in
> `crates/undora-desktop`, and moves here with its history. Until then, please report problems
> [there](https://github.com/thirawat27/undora-os/issues). It has been tested in virtual machines only, never on a real
> computer.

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

## What it is made of

- The bar, the menu, the panel, the overview and the settings are one program in Rust. [Alovira](https://github.com/thirawat27/Alovira)
  draws them.
- [labwc](https://labwc.github.io/) arranges the windows, on Wayland.
- It speaks 26 languages. 12 of them were translated by a machine and wait for native speakers.
- It works alone on a Debian 13, beside the desktops that are there already. Icons on the desktop are so far only there on
  Undora OS.

## Install it

The packages come with the first release of Undora OS.
[Install only the desktop on Debian 13](https://github.com/thirawat27/undora-os/blob/main/docs/installing.md#install-only-the-desktop-on-debian-13)
has the steps and says whether they work already.

## License

[GPL-3.0-only](LICENSE), as Undora OS.
