# Luminus

A Wayland window manager that is easy to set up: one line for each thing, changes at once, tabs, windows that arrange
themselves, blur and round corners.

```conf
# ~/.config/luminus/luminus.conf
key super+return = terminal
key super+q      = close
window firefox   = workspace 2, maximize
gap              = 8
```

Save the file, and it counts. If a line is wrong, Luminus says which one and what you may have meant, and all other
lines still work.

> [!WARNING]
> This is 1.0.0-alpha.0. It is **not released yet**, and there are no packages. The tests run without a real screen.
> Nobody has tried it on real hardware yet: no graphics card, no touchpad, no settings of a real mouse. It also has
> [no screenshots yet](docs/problems.md#what-does-not-work-yet).

## Install

For now you have to [build it](docs/building.md). Then choose "Luminus" at the login screen, or type `luminus` in a
console.

## The first five minutes

1. Press **Super+Enter** for a terminal. It opens the first one that you have, such as `foot` or `kitty`.
2. Tap **Super** alone for a list of all programs. This needs a launcher, such as `fuzzel` or `wofi`.
3. Press **Super+Left** and **Super+Right** to put windows side by side, and **Super+Up** to fill the screen.
4. Press **Super+T**. Now the windows arrange themselves. Press it again for the next way.
5. Open `~/.config/luminus/luminus.conf`. Luminus has written it for you, with every setting and every key in it. Take
   the `#` away from a line, change it, and save.

To leave, type `luminus do end` in a terminal. No key does this from the beginning, so that nobody loses their work.
[Getting started](docs/start.md) goes on from here.

## Ask it for things

What a key can do, a script can do as well, with the same names:

```sh
luminus do workspace 2, maximize   # does it now
luminus get windows                # tells what there is, as JSON
luminus watch                      # a line of JSON whenever something changes
```

## Beside labwc

labwc is a good window manager that wants to stay small. Luminus wants to have more in it. In this table is only what
the tests of Luminus have tried. What stands there about labwc comes from its manual, read on 31 December 2026.

| | Luminus | labwc |
|---|---|---|
| Settings | One file, a line for each thing | XML, with more files for the menu, the start and the variables |
| After a change | Counts when the file is saved | Counts after `labwc --reconfigure` |
| From a script | Every action, the state as JSON, and what changes | Reading the settings again, and ending it |
| Tabs of windows of any program | Yes | No |
| Windows that arrange themselves | Four ways, for each workspace | No. Windows snap to edges and regions |
| Swipes, pinches, corners and edges that do something | Yes, for every action | No |
| A screen for others to look at, whose picture can be held | Yes | No |
| A check of the settings before they count | `luminus check`, with the line and what it may have been | No option for it |
| Text and icons on titles | No, or another program draws them | Yes, with themes |
| A menu of the window and of the desktop | No, or another program shows them | Yes |
| A magnifier | Yes | Yes |
| Screenshots | Not yet | Yes |

If you use labwc now, [Coming from labwc](docs/labwc.md) has the names of everything here.

## Documents

**To use it**

- [Getting started](docs/start.md)
- [Settings](docs/settings.md): each one
- [Keys and actions](docs/keys.md): each one
- [Rules for windows](docs/rules.md)
- [Screens and workspaces](docs/screens.md)
- [Scripts](docs/scripts.md)
- [Coming from labwc](docs/labwc.md)
- [Problems, and what to do](docs/problems.md)

After the installation `man luminus` and `man luminus.conf` have the short form.

**To make a desktop with it**

- [The protocol luminus-shell-v1](docs/protocol.md)
- [Draw the titles yourself](docs/titles.md)

**To change it**

- [Building](docs/building.md)
- [The code](docs/code.md)
- [Tests](docs/tests.md)
- [Taking part](CONTRIBUTING.md), [what has changed](CHANGELOG.md), and [how to tell of a security problem](SECURITY.md)

## Examples

- [windows.conf](examples/windows.conf) for people who come from Windows
- [tiling.conf](examples/tiling.conf) with windows that arrange themselves, and only keys
- [touchscreen.conf](examples/touchscreen.conf) for a laptop with a touchscreen
- [status.py](examples/status.py), a script that follows what happens
- [desktop.py](examples/desktop.py) and [titles.c](examples/titles.c), the beginning of a desktop of your own

## License

[Apache License 2.0](LICENSE). Copyright 2026 Thirawat Sinlapasomsak.

Luminus stands on [wlroots](https://gitlab.freedesktop.org/wlroots/wlroots) and
[SceneFX](https://github.com/wlrfx/scenefx), which both have the MIT license. The patches for them keep their license,
and so does each protocol in `protocol/` that comes from somewhere else.
