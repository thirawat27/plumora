# Rules for windows

```conf
window firefox            = workspace 2, maximize
window foot title *notes* = size 40%x50%, place 100% 0%, on-top
window title *Private*    = title off
window *                  = center
```

A rule says what happens to a window when it comes. On the left stands which one, and on the right what happens to it.

## Which window

- `window firefox` is every window of this program.
- `window foot title *notes*` is only one with such a title.
- `window title *notes*` is any program with such a title.
- `window *` is every window.

A `*` stands for any letters, and a `?` for one. Capital letters make no difference. To see the names, open the program
and ask:

```sh
luminus get windows
```

What stands behind `"program"` is the name. For an X11 program that is its class.

## What happens

All [actions](keys.md#all-actions) work here. They are done with the new window. Three more are only for rules:

| | |
|---|---|
| `workspace 2` | The window goes there, and you stay where you are. If there is no such workspace yet, it is made |
| `screen HDMI-A-1` | It goes to this screen. `luminus get screens` has the names. If that screen is not there, nothing happens |
| `behind` | It does not get the keyboard, so you can go on typing |

```conf
window thunderbird = workspace 4, behind
window mpv         = screen HDMI-A-1, fullscreen
```

If you want to go along with the window, use the action that takes it there:

```conf
window steam = workspace take 3
```

## Good to know

- All rules that fit are used, from the first line to the last. A rule for one program can stand below one for all.
- In a rule `maximize` means `maximize on`, so a window that fills the screen already stays so. The same goes for all
  others with `[on|off]`.
- A rule counts once, when the window comes. If its title changes later, nothing happens.
- A dialog does not go to another workspace. It stays with its window.
- After you save the file, new windows follow the new rules. Those that are there stay as they are.
