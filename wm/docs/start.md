# Getting started

```sh
luminus
```

Type this in a console, and Luminus starts. If you are in another Wayland desktop, it starts in a window there, which is
a good way to try it. After [the installation](building.md#install) it is also a session at the login screen.

You see a dark screen and a pointer. That is all of it: Luminus brings no bar, no wallpaper and no launcher. You choose
them yourself, [below](#make-it-yours).

## The first keys

Super is the key with the Windows sign.

| Key | What happens |
|---|---|
| Super+Enter | A terminal opens |
| Super | A list of all programs, if a launcher is installed |
| Alt+Tab | Another window. Hold Alt and press Tab again for the next one |
| Alt+F4 | The window closes |
| Super+Left, Super+Right | The window takes half of the screen |
| Super+Up | It fills the screen. On a half it goes to the upper quarter |
| Super+Down | Back again, and then away |
| Super+D | All windows go away, or come back |
| Super+1 to Super+9 | Another workspace. There are four at first |
| Super+Shift+1 to Super+Shift+9 | The window comes along to that workspace |
| Super+T | The windows arrange themselves in the next way |

[All keys](keys.md#the-usual-keys) are on their own page.

## The mouse and the finger

- Hold the title to move a window, and its edge to change its size.
- Hold **Super** and drag anywhere on the window to move it. With the right button you change its size.
- Drag a window to the left or right edge of the screen for a half, to a corner for a quarter, and to the upper edge for
  all of it.
- Click twice on the title to fill the screen.
- Rest a window on the title of another one for a moment, and let go: now they are tabs.
- Three fingers on a touchpad that go to the left or right change the workspace.
- A finger does the same as a mouse. Where a program knows nothing of fingers, one that rests is the right button.

More of these, and the corners of the screen, are in [Keys and actions](keys.md#mice-touchpads-corners-and-edges).

A window without a title draws its own, as those of GNOME do.

## Your settings

The first time, Luminus writes `~/.config/luminus/luminus.conf` with every setting and every key in it. Each line begins
with a `#`, which means that it does not count. Take the `#` away, change what is behind the `=`, and save:

```conf
gap = 12
key super+b = run firefox
```

There is nothing to start again. If you made a mistake, ask what is wrong:

```sh
luminus check
```

```text
/home/you/.config/luminus/luminus.conf
Line 1: There is no setting "gapp". Perhaps it is "gap"
```

[Settings](settings.md) has all of them. To begin with more, copy one of the [examples](../examples/windows.conf).

## Make it yours

Programs that begin together with Luminus stand behind `start`, one in each line. These are such as many people use.
None of them is a part of Luminus, so install them first:

```conf
start = waybar
start = swaybg -i ~/Pictures/wallpaper.jpg
start = mako
```

Luminus speaks the protocols that bars, wallpapers and messages need: `wlr-layer-shell`, `ext-workspace`,
`wlr-foreign-toplevel-management` and `wlr-output-management`.

## Lock the screen

Luminus speaks `ext-session-lock`, so a program such as `swaylock` can do it:

```conf
key super+l = run swaylock
```

While the screen is locked nothing else is seen and no key does anything else, also if that program crashes. Nobody has
tried it with `swaylock` itself yet.

A program such as `swayidle` can do it when nobody is there, and `wlopm` can switch the screens off. Nobody has tried
these two here yet either:

```conf
start = swayidle timeout 300 "swaylock -f" timeout 600 "wlopm --off '*'" resume "wlopm --on '*'"
```

## Leave

```sh
luminus do end
```

This ends all programs too, so save your work first. If you want a key for it:

```conf
key ctrl+alt+delete = end
```

Ctrl+Alt+F1 to Ctrl+Alt+F12 always lead to another console, whatever your settings are.

Next: [Keys and actions](keys.md), or [what to do when something does not work](problems.md).
