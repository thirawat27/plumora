# The code

```sh
./build/luminus actions | head      # these come from src/settings/action.c
grep -n '"gap"' src/settings/settings.c
```

Everything that a person can do is in the first table, and everything that they can set is in the second one. The file
with all settings, `luminus check`, and the tables in these pages come from there. To find your way, begin with them.

## The folders

| Folder | What is in it |
|---|---|
| `src/main.c` | Starts all parts in their order, and ends them |
| `src/base` | `server.h` with the data that all parts share, and small tools that need nobody |
| `src/settings` | The file of settings, keys, rules, and the table of actions |
| `src/screen` | Screens, workspaces, and the stage |
| `src/window` | Windows: their places, arranging, tabs, frames and titles |
| `src/input` | Mouse, keys, fingers and the pointer |
| `src/draw` | Everything that calls SceneFX: shadows, blur, and pictures of windows |
| `src/programs` | What programs talk with: Wayland, X11, bars, desktops and scripts |
| `protocol` | The protocols that are not in wayland-protocols |
| `data` | The session and the pages for `man` |
| `tests` | [One program for each subject](tests.md) |

A header says at its top what its part does. Read the headers of a folder first, and the code only where you need it.

## Two programs from one code

`luminus` draws with SceneFX, and `luminus-plain` with wlroots alone. Nearly all that differs is in `src/draw`:
`LUMINUS_EFFECTS` is 1 or 0 there, and what cannot be done is left out.

## How the parts hear of each other

`struct server` holds lists and signals. A part that changes something sends a signal, and does not know who hears it.
`server->events.spaces_change` says that another workspace is shown. The bar, the arranging and `luminus watch` hear it.
A window has signals of its own: `change`, `placed` and `hidden`.

No part may need another one that needs it as well. A check of the project looks for such circles.

## The way of a key

Somebody presses Super+Left:

1. `on_key` in `input/keyboard.c` gets it from wlroots.
2. `shortcut_use` in `settings/shortcut.c` finds the line for it. If there is none, the program gets the key.
3. `orders_do` in `settings/action.c` does each action of the line. For `snap left` that is `deed_snap` in
   `settings/deed.c`, for the window that is used.
4. `snap_toward` in `window/snap.c` knows that this means the left half, and calls `windows_snap` in `window/windows.c`.
5. `window_place` in `window/window.c` asks the program for a picture of the new size, through `programs/xdg.c` or
   `programs/x11.c`. The window does not move yet.
6. The program sends the picture. `window_answered` moves the window, and sends `placed`.
7. The frame, the title and the tabs hear `placed` and go along. `watch.c` tells the scripts.

## The way of a click

1. `on_button` in `input/pointer.c` gets it.
2. `press` in `input/press.c` asks `below_at` in `input/below.c` what lies there.
3. On a program, that gets the click. On a title, `frame_press` in `window/frame.c` says what begins: a move, another
   size, or a button.
4. While the button is held, `input/grab.c` moves the window. When it is let go, `snap_drop` in `window/snap.c` looks
   whether it is at an edge.

## Add an action

1. Write the function in the part that it belongs to, such as `window/desk.c`.
2. Add a line to the table in `settings/action.c`, with its name and its help.
3. Add a test.
4. Write the tables of the pages again: see [Taking part](../CONTRIBUTING.md#the-documents).

It then works for keys, rules and scripts, and `luminus check` knows it.

## Add a setting

1. Add a field to `struct settings` in `settings/settings.h`.
2. Add a line to the table in `settings/settings.c`, with its name, its limits and its help.
3. Use `settings()->your_field` where it is needed. If something has to be done at once when it changes, listen to
   `server->events.settings_change`.
4. Add a test, and write the tables again.

## What comes from outside

Files, sockets and programs can send anything. Check each size and each number before you use it. Look at
`programs/talk.c` to see how that is done.
