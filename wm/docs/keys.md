# Keys and actions

```conf
key super+b       = run firefox
key super+q       = close
key super+x       = size 50%x100%, place 0 0
key super+left    = none
key f9 repeat     = volume down
```

A key stands on the left, and what it does on the right. Everything on the right is an **action**. The same actions work
in [rules for windows](rules.md) and with [`luminus do`](scripts.md), so you learn them only once.

## Several things with one key

Commas stand between them, up to 16. They happen from the left to the right:

```conf
key super+c = maximize off, size 1200x800, center
```

`run` takes everything to the end of the line, commas too, so it comes last:

```conf
key super+n = workspace 3, run notify-send "Hello, you"
```

## The names of keys

- Before a `+` stands `super` (or `win`), `ctrl` (or `control`), `alt` or `shift`.
- These keys have names: `return` or `enter`, `escape` or `esc`, `space`, `tab`, `backspace`, `delete`, `insert`,
  `home`, `end`, `page-up`, `page-down`, `left`, `right`, `up`, `down`, `print`, `menu`, `plus`, `equal`, `hash`.
- These are on many laptops: `volume-up`, `volume-down`, `volume-mute`, `microphone-mute`, `play`, `play-next`,
  `play-previous`, `brightness-up`, `brightness-down`.
- Letters, digits and signs stand for themselves, in any language: `super+q`, `super+?`, `super+ก`.
- Any other name of XKB works too, such as `f5` or `XF86Calculator`.
- `super` alone is a tap on the key: it counts when nothing else happens meanwhile.
- With `repeat` behind the key it goes on as long as you hold it.

## Take keys away

```conf
key super+left = none
```

Now Super+Left goes to the program. To begin with no keys at all:

```conf
usual keys = no
```

## Mice, touchpads, corners and edges

They do the same things as keys:

```conf
mouse super+middle    = close
mouse super+scroll-up = volume up
mouse back            = workspace previous
swipe 3 up            = windows next
pinch 4 in            = show-desktop
corner top-left       = show-desktop
touch left            = workspace previous
```

- A mouse has `left`, `middle`, `right`, `back`, `forward`, `scroll-up`, `scroll-down`, `scroll-left` and
  `scroll-right`. Programs need most of them, so only `back` and `forward` can stand without a key.
- `move` and `resize` follow a button as long as it is held on a window.
- A swipe and a pinch have three or four fingers. Programs get those that mean nothing here. A swipe to the next
  workspace moves along with the fingers.
- A corner counts when the pointer rests in it for `corner delay`, and not while a window is fullscreen.
- `none` gives one of the usual ones back to the programs, such as `swipe 3 left = none`.

## On or off

Actions with `[on|off]` in the table change to the other state. With a word behind them they do not:

```conf
key super+m       = maximize
key super+shift+m = maximize on
```

## Sizes and places

```conf
key super+x = size 800x600
key super+y = size 50%x100%, place 0 0
key super+z = place 100% 100%
```

A number is in points, and a `%` is a part of the screen without its bars. The place is counted from the upper left
corner, and `100%` is at the other edge. Windows that fill the screen or arrange themselves keep their place.

## Start a program, or go to it

```conf
key super+f = use firefox else run firefox
```

This goes to a window of Firefox if there is one, and to the next one when you press it again. What you write is the
name of the program, as `luminus get windows` shows it in `program`. A `*` stands for any letters.

## Windows that arrange themselves

```conf
key super+t = arrange next
key super+w = widen
key super+j = join
```

Each workspace has a way of its own, and `arrange next` goes through them:

1. **Free**: each window stays where you put it.
2. **Halves**: each new window takes half of what is left.
3. **Main**: a large one, and all others beside it.
4. **Row**: columns beside each other, in a row that may be longer than the screen. `widen` gives a column another
   width, and `join` puts a window into the column on its left, or takes it out.
5. **One**: one window at a time.

`look left` and its sisters go to the window there, and `snap left` changes places with it. `float` lets one window go
free. Dialogs, windows with only one size, and those that are on top are always free.

## Tabs

```conf
key super+g         = tabs
key super+page-down = tab next
```

`tabs` puts the window together with the one behind it, whatever programs they are of. Press it again to take it out.
With the mouse, rest one window on the title of the other. A click with the middle button on a tab closes it. Up to 16
windows share one place.

## Put a window aside

```conf
key super+alt+s = aside
key super+s     = aside show
```

Put a player or your notes aside. Then `aside show` calls them on whatever workspace you are, and sends them away again.

## Choose a window

As long as you hold Alt after Alt+Tab, the arrows, Tab and Shift+Tab go on to other windows. Enter takes the one that is
chosen, F4 closes it, and Escape leaves all as it was. Luminus itself does not show the list of windows: a desktop [does
that](protocol.md).

With `move` and `resize` the arrows go by 16 points, or with Shift by one.

## The usual keys

They are there without being written down. This table is written by the program itself.

<!-- keys: written by tests/documents.sh -->
| Key | Action |
|---|---|
| `super` | `launcher` |
| `super+return` | `terminal` |
| `super+space` | `layout next` |
| `super+shift+space` | `layout previous` |
| `print` | `picture` |
| `volume-up repeat` | `volume up` |
| `volume-down repeat` | `volume down` |
| `volume-mute` | `volume mute` |
| `microphone-mute` | `microphone mute` |
| `brightness-up repeat` | `brightness up` |
| `brightness-down repeat` | `brightness down` |
| `play` | `play` |
| `play-next` | `play next` |
| `play-previous` | `play previous` |
| `alt+tab` | `windows next` |
| `alt+shift+tab` | `windows previous` |
| `` alt+` `` | `windows same next` |
| `` alt+shift+` `` | `windows same previous` |
| `alt+f4` | `close` |
| `alt+space` | `menu` |
| `alt+f7` | `move` |
| `alt+f8` | `resize` |
| `super+d` | `show-desktop` |
| `super+ctrl+t` | `on-top` |
| `super+ctrl+a` | `everywhere` |
| `super+ctrl+up` | `roll` |
| `super+ctrl+down` | `unroll` |
| `super+left` | `snap left` |
| `super+right` | `snap right` |
| `super+up` | `snap up` |
| `super+down` | `snap down` |
| `super+t` | `arrange next` |
| `super+f` | `float` |
| `super+w` | `widen` |
| `super+j` | `join` |
| `super+alt+left` | `look left` |
| `super+alt+right` | `look right` |
| `super+alt+up` | `look up` |
| `super+alt+down` | `look down` |
| `super+s` | `aside show` |
| `super+alt+s` | `aside` |
| `super+g` | `tabs` |
| `super+page-down` | `tab next` |
| `super+page-up` | `tab previous` |
| `super+shift+page-down` | `tab take next` |
| `super+shift+page-up` | `tab take previous` |
| `super+ctrl+left` | `workspace previous` |
| `super+ctrl+right` | `workspace next` |
| `super+ctrl+shift+left` | `workspace take previous` |
| `super+ctrl+shift+right` | `workspace take next` |
| `super+ctrl+d` | `workspace add` |
| `super+ctrl+f4` | `workspace remove` |
| `` super+` `` | `screen next` |
| `super+o` | `screen take next` |
| `super+shift+o` | `screen swap` |
| `super+shift+right` | `screen take next` |
| `super+shift+left` | `screen take previous` |
| `super+p` | `stage` |
| `super+shift+p` | `stage hold` |
| `super+1` to `super+9` | `workspace 1` to `workspace 9` |
| `super+shift+1` to `super+shift+9` | `workspace take 1` to `workspace take 9` |
| `mouse super+left` | `move` |
| `mouse super+right` | `resize` |
| `swipe 3 left` | `workspace next` |
| `swipe 3 right` | `workspace previous` |
<!-- end -->

## All actions

`luminus actions` shows the same list. A `#` stands for a number from 1 on. This table is written by the program itself.

<!-- actions: written by tests/documents.sh -->
| Action | What it does |
|---|---|
| `windows next` | Choose a window as long as the key beside it is held, such as Alt |
| `windows previous` | The same backwards |
| `windows same next` | Choose among the windows of the same program |
| `windows same previous` | The same backwards |
| `windows all next` | Choose among the windows of all workspaces |
| `windows all previous` | The same backwards |
| `windows here next` | Choose among those of this screen |
| `windows here previous` | The same backwards |
| `close` | Close the window |
| `kill` | End the program of the window at once. What is not saved is lost |
| `menu` | Show the menu of the window |
| `move` | Move the window with the arrows, or the mouse. Enter keeps it, Escape takes it back |
| `resize` | Change the size of the window with the arrows, or the mouse |
| `show-desktop` | Put all windows away, or bring them back |
| `on-top [on\|off]` | Keep the window in front of all others, or no longer |
| `on-bottom [on\|off]` | Keep the window behind all others, or no longer |
| `raise` | Put the window in front of the others, until another one is used |
| `lower` | Put it behind the others. It keeps the keyboard |
| `everywhere [on\|off]` | Show the window on every workspace, or no longer |
| `roll` | Show only the title of the window |
| `unroll` | Show all of the window again |
| `snap left` | Put the window on the left half of the screen |
| `snap right` | On the right half |
| `snap up` | On the upper half, or the whole screen |
| `snap down` | On the lower half, or back to where it was |
| `fill` | Put the window on a half or a quarter of the screen, such as "fill left" or "fill up-right" |
| `back` | Take the window back to where it was before it filled something |
| `go` | Move the window up to the next edge, such as "go left", past all windows with "go left far", or by "go left 50" points or "go up 10%" of the screen |
| `grow` | Move one side of the window out to the next edge, such as "grow left", or by "grow down 50" |
| `shrink` | Move one side of the window in, such as "shrink left" or "shrink down 10%" |
| `fit` | Make a window that is larger than the screen fit on it |
| `arrange next` | Let the windows of the workspace arrange themselves in another way, or not at all |
| `float [on\|off]` | Let the window go free, or arrange it again |
| `widen` | Give the window another width among those that arrange themselves |
| `join` | Put the window into the column beside it, or take it out |
| `look left` | Use the window to the left of this one |
| `look right` | To the right |
| `look up` | Above |
| `look down` | Below |
| `look next` | Use the window that has waited longest, so that all have their turn |
| `look previous` | The one that was used before |
| `look pointer` | The one below the pointer |
| `look nowhere` | No window, so that none gets what is typed |
| `aside show` | Call the windows that were put aside, or send them away |
| `aside [on\|off]` | Put the window aside, or take it back |
| `tabs` | Put the window into the tabs of the one behind it, or take it out |
| `tab next` | Go to the next tab |
| `tab previous` | To the one before |
| `tab take next` | Move the tab to the right |
| `tab take previous` | To the left |
| `workspace previous` | Go to the workspace on the left |
| `workspace next` | To the one on the right |
| `workspace take previous` | Take the window along to the workspace on the left |
| `workspace take next` | To the one on the right |
| `workspace previous used` | Go to the next one on the left that has windows |
| `workspace next used` | On the right |
| `workspace last` | Go back to the workspace that was shown before |
| `workspace take last` | Take the window along there |
| `workspace send previous` | Send the window to the workspace on the left, and stay here |
| `workspace send next` | To the one on the right |
| `workspace send last` | To the one that was shown before |
| `workspace add` | Make another workspace |
| `workspace remove` | Remove the workspace. Its windows go to the one before it |
| `screen next` | Go to the next screen |
| `screen take next` | Take the window to the next screen |
| `screen swap` | Swap the windows of two screens |
| `screen take previous` | Take the window to the screen before |
| `screen go` | Go to the screen "left", "right", "up" or "down" from here, or "screen go HDMI-A-1" |
| `screen take` | Take the window there, such as "screen take right" |
| `screen add` | Add a screen that only programs see, to send its picture away, such as "screen add 1280x720" |
| `screen remove` | Remove the one that was added last |
| `stage` | Make the screen a stage for others to look at, or no longer |
| `stage hold` | Hold the picture of the stage still, or no longer |
| `maximize [on\|off]` | Let the window fill the screen, or not |
| `maximize across [on\|off]` | Only from the left to the right, or not |
| `maximize down [on\|off]` | Only from the top to the bottom, or not |
| `fullscreen [on\|off]` | Without the bars and its title, or not |
| `hide [on\|off]` | Put the window away |
| `title [on\|off]` | Let the window have a title, or none |
| `fixed [on\|off]` | Let neither the pointer nor a bar move the window, or no longer |
| `wishes [on\|off]` | Let the program itself bring the window to the front or move it, or not |
| `listed [on\|off]` | Let bars show the window, or not |
| `choosable [on\|off]` | Let Alt+Tab come to the window, or not |
| `all-keys [on\|off]` | Give all keys and buttons to the window, such as one with another computer in it, except for the key of this |
| `pointer hide` | Hide the pointer until it moves |
| `pointer scroll [on\|off]` | Let the mouse scroll in place of moving the pointer, or not |
| `pointer` | Put the pointer into the middle with "pointer window" or "pointer screen", or somewhere else in it, such as "pointer window 100% 0%" or "pointer screen 10 -10" |
| `zoom in` | Show what is near the pointer larger |
| `zoom out` | Less large, and in the end as usual |
| `zoom [on\|off]` | As large as the last time, or as usual |
| `if` | Do something when the window is so: "if maximized then back else fill left" |
| `each` | Do something with all windows that are so: "each program foot and not used do hide". Behind "else" is what to do when there are none |
| `use` | Go to a window of this program. "use firefox else run firefox" starts it when there is none |
| `center` | Put the window into the middle of the screen |
| `size` | Give the window a size, such as "size 800x600" or "size 50%x100%" |
| `place` | Put the window there, such as "place 0 0" or "place 100% 50%", below the pointer with "place pointer", where it covers the least with "place free", or "place usual" as a new one |
| `workspace #` | Go to the workspace with this number |
| `workspace take #` | Take the window along to the workspace with this number |
| `workspace send #` | Send the window to this workspace, and stay here |
| `layout next` | Type with the next layout of the keyboard |
| `layout previous` | With the one before |
| `terminal` | Open a terminal: that of $TERMINAL, or the first one that is installed |
| `launcher` | Open a list of all programs |
| `picture` | Keep a picture of the screen in the folder Pictures. This needs grim |
| `volume up` | Make it louder |
| `volume down` | Less loud |
| `volume mute` | Turn the sound off or on |
| `microphone mute` | The microphone off or on |
| `brightness up` | Make the screen brighter |
| `brightness down` | Less bright |
| `play` | Let the music play, or pause |
| `play next` | Play what comes next |
| `play previous` | Or what was before |
| `run` | Start a program: everything to the end of the line belongs to it |
| `ask` | Ask the programs of the desktop for something that they know, such as Plumora |
| `reload` | Read the settings again, which also happens whenever they are saved |
| `end` | End Luminus and all programs in it |
| `none` | Nothing: this takes a usual key away |
<!-- end -->

`if` and `each` ask what a window is like. `not` stands before one of these, and `and` or `or` between them:

<!-- asked: written by tests/documents.sh -->
`window`, `maximized`, `maximized across`, `maximized down`, `fullscreen`, `filling up-left`, `hidden`, `rolled`, `on-top`, `on-bottom`, `everywhere`, `aside`, `arranged`, `dialog`, `titled`, `used`, `seen`, `alone`, `program fire*`, `title *mail*`, `workspace 2`, `screen HDMI-A-1`
<!-- end -->

```conf
key super+m = if maximized then back else maximize
key super+k = each program foot and not used do hide
```

Some of these need another program: `volume` and `microphone` use `wpctl`, `brightness` uses `brightnessctl`, `play`
uses `playerctl`, and `launcher` one of `fuzzel`, `wofi`, `rofi`, `wmenu` or `bemenu`. `menu` and `ask` do nothing
without a desktop. `picture` [does not work yet](problems.md#what-does-not-work-yet).
