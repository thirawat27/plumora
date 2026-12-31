# Screens and workspaces

```conf
key super+tab       = workspace next
key super+shift+tab = workspace take next
key super+o         = screen take next
```

## Workspaces

Each screen has its own workspaces, four at first, and shows one of them. The setting `workspaces` changes how many.
When you change the workspace on one screen, the others stay as they are.

- Super+1 to Super+9 go to a workspace. With Shift the window comes along.
- Super+Ctrl+Right and Super+Ctrl+Left go to the next one. After the last one comes the first one.
- Super+Ctrl+D makes another one, up to 32, and Super+Ctrl+F4 takes this one away. Its windows go to the one before it.

A key for a workspace that is not there does nothing. A [rule](rules.md) makes those that are missing.

## Several screens

New screens stand to the right of the others. "Next" is the one to the right, and after the last one comes the first
one.

- Super+` goes to the next screen, with the pointer and the keyboard.
- Super+O takes the window to the next screen.
- Super+Shift+O swaps the windows of two screens.

If you pull a screen out, its windows go to another one. Plug it in again, and they go back, to the same workspace.

## Size, scale and place

At first a screen has its best size, and a scale that fits how large it is. A line for the screen changes that, as soon
as you save the file:

```conf
screen eDP-1    = scale 1.5, place 0 0
screen HDMI-A-1 = size 2560x1440, rate 144, place 1280 0
screen DP-2     = turn left, adaptive on
screen DP-3     = off
```

| Behind the `=` | What it does |
|---|---|
| `size 2560x1440` | How many dots it shows |
| `rate 144` | How many pictures it shows in a second. Luminus takes the nearest that the screen has for this size. With a `size` and no `rate` it takes the fastest |
| `scale 1.5` | How large everything is, from 0.5 to 8 |
| `turn left` | For a screen that stands on its side: `left`, `right`, `over` or `none` |
| `place 1280 0` | Where its upper left corner is, in points, among all screens |
| `adaptive on` | The screen waits for the pictures of a game, if it can |
| `off`, `on` | Whether it is used |

- `luminus get screens` has the names in `name`. Instead of the socket you can also write the maker, the model and the
  serial number, with a `*` for what you leave out: `screen *U2720Q* = scale 1.5` is for this model on any socket.
- A `*` alone is for all screens: `screen * = scale 2`.
- What a line does not name stays as it is from the beginning. If several lines fit, all count, from the first to the
  last.
- A place counts after the scale: a screen with 1920 dots and the scale 1.5 is 1280 points wide, so the next one stands
  at `1280 0`.
- The last screen that is on cannot be turned off.

A program that speaks `wlr-output-management`, such as `wlr-randr` or `kanshi`, can change all of this as well. What it
changed stays until you change the line for that screen.

## Show something to others

```conf
key super+p       = stage
key super+shift+p = stage hold
```

With two screens, press Super+P on the one that others look at, such as a projector. It becomes a **stage**: bars leave
it, and only windows are on it. With Super+Shift+P its picture stands still, while you prepare the next window there.
Press it again, and the others see what is there now.

> [!NOTE]
> All of this was tried with screens that exist only in a test, and not with real ones.
