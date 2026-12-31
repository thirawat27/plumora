# Settings

```conf
gap         = 12
corners     = 8
title color = #1f3b4d
focus       = pointer
```

The file is `~/.config/luminus/luminus.conf`, or `$XDG_CONFIG_HOME/luminus/luminus.conf`. If there is none, Luminus
writes one with everything in it, and `luminus example` shows the same at any time.

## How the file works

- One line is one thing: a name, a `=`, and what it is.
- It counts as soon as you save it.
- A line that is wrong is left out, and all others still work. `luminus check` says what is wrong.
- A remark begins with `#` and a space, also behind a setting. `#1e90ff` without a space is a color.
- Capital letters make no difference in names. Spaces around the `=` do not matter.
- If the same setting or key is there twice, the last one counts.
- Yes and no can also be `on` and `off`, or `true` and `false`.
- Sizes are in points. On a screen with the scale 2 a point has two dots.
- The file may be a link to one in another folder.

## The lines

| Line | What it does |
|---|---|
| `gap = 8` | A setting: all of them are [below](#all-settings) |
| `key super+b = run firefox` | [A key](keys.md) and what it does |
| `mouse super+middle = close` | [A button or the wheel](keys.md#mice-touchpads-corners-and-edges) of a mouse, with keys beside it |
| `swipe 3 up = windows next` | Three or four fingers on a touchpad that go `left`, `right`, `up` or `down` |
| `pinch 4 in = show-desktop` | Three or four that go closer together, or with `out` apart |
| `corner top-left = show-desktop` | The pointer that rests in a corner of the screen |
| `touch left = workspace previous` | A finger that comes from an edge of a touchscreen |
| `window firefox = workspace 2` | [What happens to the windows](rules.md) of a program |
| `screen HDMI-A-1 = scale 1.5` | [Size, scale and place](screens.md#size-scale-and-place) of a screen |
| `start = waybar` | A program that begins together with Luminus. It does not begin again when you save the file |
| `environment MOZ_ENABLE_WAYLAND = 1` | A variable for all programs that start from then on |

## All settings

This table is written by the program itself.

<!-- settings: written by tests/documents.sh -->
| Setting | It takes | Without it | What it is |
|---|---|---|---|
| `workspaces` | 1 to 32 | `4` | How many workspaces each screen has from the beginning |
| `gap` | 0 to 200 | `8` | The room around windows that share a screen, in points |
| `corners` | 0 to 40 | `12` | How round the corners of windows are |
| `shadows` | yes or no | `yes` | Whether windows have shadows |
| `titles` | yes or no | `yes` | Whether windows that do not draw a title themselves get one, with buttons to hide, fill and close |
| `title height` | 20 to 80 | `36` | How high they are |
| `title color` | a color | `#42434e` | What they are made of |
| `title buttons` | a color | `#f7f7fa` | The color of the buttons and tabs on them |
| `line color` | a color | `#565866` | The color of the thin line around windows with a title |
| `focus` | click or pointer | `click` | Which window has the keyboard: the one that was clicked, or the one below the pointer |
| `focus raise` | 0 to 10000 | `0` | With "focus = pointer", after so many milliseconds that window comes to the front. 0 is never |
| `usual keys` | yes or no | `yes` | Whether the keys, buttons and swipes at the end of this file are there without being written down |
| `keyboard layout` | text | empty | One or more layouts, such as "us, th". Super+Space goes to the next one. Empty is that of the system |
| `keyboard variant` | text | empty | A variant for each of the layouts, such as "dvorak," |
| `keyboard options` | text | empty | Options of XKB, such as "caps:escape, grp:alt_shift_toggle" |
| `keyboard repeat` | 0 to 200 | `25` | How often a key that is held comes again in a second. 0 is never |
| `keyboard delay` | 50 to 5000 | `600` | After how many milliseconds that begins |
| `keyboard numbers` | yes or no | `no` | Whether the keys on the right of a keyboard write numbers from the beginning |
| `mouse speed` | -100 to 100 | `0` | From -100 to 100 |
| `mouse even` | yes or no | `no` | Whether the pointer goes the same way however fast the hand is, which some like for games |
| `mouse natural` | yes or no | `no` | Whether the wheel moves the page and not the view |
| `mouse left-handed` | yes or no | `no` | Whether the buttons are the other way around |
| `mouse scroll` | 10 to 1000 | `100` | How far the wheel scrolls, in percent |
| `mouse middle` | yes or no | `no` | Whether both buttons at once are the middle one |
| `touchpad speed` | -100 to 100 | `0` | From -100 to 100 |
| `touchpad even` | yes or no | `no` | Whether the pointer goes the same way however fast the finger is |
| `touchpad natural` | yes or no | `yes` | Whether two fingers move the page and not the view |
| `touchpad left-handed` | yes or no | `no` | Whether the buttons are the other way around |
| `touchpad scroll` | 10 to 1000 | `100` | How far two fingers scroll, in percent |
| `touchpad tap` | yes or no | `yes` | Whether a tap is a click, one with two fingers the right button and one with three the middle one |
| `touchpad drag` | yes or no | `yes` | Whether a tap and a finger that stays afterwards drag |
| `touchpad typing` | yes or no | `yes` | Whether the touchpad rests while somebody types |
| `cursor theme` | text | empty | The name of the pictures of the pointer. Empty is that of the system |
| `cursor size` | 8 to 256 | `24` | How large they are |
| `corner delay` | 0 to 5000 | `300` | How many milliseconds the pointer has to rest in a corner of the screen before that does something |
<!-- end -->

## Windows and titles

```conf
gap           = 4
corners       = 0
shadows       = no
title height  = 28
title color   = #202020
title buttons = #ffffff
line color    = #3a3a3a
```

Luminus draws a title for each window that does not draw one itself, with three buttons: hide, fill and close. The
titles have no text. A desktop can [draw them in another way](titles.md), and then these colors do not count.

For no titles at all:

```conf
titles = no
```

`luminus-plain`, which needs no graphics card, has no shadows and no blur. Everything else is the same.

## Which window has the keyboard

```conf
focus       = pointer
focus raise = 300
```

With `click` you click a window to use it. With `pointer` it is enough to move there, and the window stays behind
others. With `focus raise` it comes to the front after so many milliseconds.

## Keyboards

```conf
keyboard layout  = us, th
keyboard variant =
keyboard options = caps:escape
keyboard repeat  = 40
keyboard delay   = 300
keyboard numbers = yes
```

Super+Space goes to the next layout. The names are those of XKB, and `man xkeyboard-config` lists them. If there is no
such layout, Luminus says so in its log and keeps the one before. `luminus check` does not know the layouts.

Keys such as Super+Q also work while you type Thai or Russian: where a key has no Latin letter, its place on an English
keyboard counts.

## Mice and touchpads

```conf
mouse speed      = -20
mouse even       = yes
touchpad natural = yes
touchpad tap     = yes
```

> [!NOTE]
> These settings go to libinput, but nobody has tried them on a real mouse or touchpad yet. What a device cannot do is
> left out.

## The pointer

```conf
cursor theme = Adwaita
cursor size  = 32
```

Programs draw their own pointer, and read these when they start. Start them again to see the change there.

## Another file

```sh
luminus --config ~/other.conf
luminus check ~/other.conf
```

With `--config none` there is no file, and also no title on any window.
