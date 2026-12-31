# The protocol luminus-shell-v1

```sh
python3 examples/desktop.py luminus ./titles ./my-bar
```

This starts Luminus as a desktop does, with two programs that it trusts. Only such programs see the protocol
[luminus-shell-v1](../protocol/luminus-shell-v1.xml). It has what no protocol has that others know as well:

| Interface | What it is for |
|---|---|
| `luminus_frames_v1` and `luminus_frame_v1` | [Drawing the titles](titles.md) of windows |
| `luminus_desktop_v1` and `luminus_window_v1` | The menu of a window, the list of Alt+Tab, and what windows can do |

Everything else goes through protocols that you know: `wlr-layer-shell` for bars, `ext-workspace` for workspaces,
`ext-foreign-toplevel-list` and `wlr-foreign-toplevel-management` for windows, `wlr-output-management` for screens, and
`ext-background-effect` for blur. Every program sees these.

## How a program is trusted

1. The desktop makes a pair of sockets, and starts `luminus --ready <number> --trusted <number>` with one of them.
2. Luminus writes two lines to the file of `--ready` once programs may come: the names for `WAYLAND_DISPLAY` and for
   `DISPLAY`. The second line is empty when there is no Xwayland.
3. For each program that it trusts, the desktop makes another pair of sockets. It sends one end through the first
   socket, as an open file (`SCM_RIGHTS`) together with one byte.
4. It starts the program with the number of the other end in `WAYLAND_SOCKET`. Every program with libwayland takes that
   as its connection.

[desktop.py](../examples/desktop.py) does all of this in a few lines. No name and no password is needed, because nobody
else can reach the socket.

With `--trusted` Luminus leaves some things to the desktop:

- It reads no file of settings, unless `--config` names one.
- It draws no titles.
- `luminus do`, `get` and `watch` do not work.
- Only programs that it trusts can lock the screens.
- When it cannot draw on this computer it ends with 3, so that the desktop can start `luminus-plain`.

For a test you can also start it with `--trust-all`. Then every program sees all of this, and may type, click and look
at the screen. Never use that for real work.

## What the desktop hears

A program that binds `luminus_desktop_v1` gets a `window` event for each window, and then on the new
`luminus_window_v1`:

1. `identifier`, the same as in `ext-foreign-toplevel-list`, which has the title and the program.
2. `state` with what it is now and what it can do, and `place` with its screen and workspace.
3. `done`. Only now all of it is right, so draw after `done`.

When something changes, the events for it come, and `done` again. After `gone` you destroy the object.

| Event | What to do |
|---|---|
| `menu` | Somebody wants the menu of a window. Show it at this place |
| `can_choose`, then `chosen` | Alt+Tab is held. Show these windows, with the chosen one marked |
| `choice_end` | Hide them again |
| `ask` | A key has an action that is yours, such as `overview` |

`ask` is how a key reaches your program:

```conf
key super+tab = ask overview
```

If a program has bound `luminus_desktop_v1`, it also gets the actions that Luminus would do with a line for the shell,
such as `launcher`, `terminal`, `picture` and `volume up`.

## What the desktop can ask for

`luminus_window_v1` has `use`, `close`, `set` for the states, `take_side` for halves and quarters, `go_to_space`,
`go_to_output`, `move` and `resize`. What cannot be done now is not done, and no error comes. The bits in `can` say what
makes sense in a menu.

An error ends the connection. It comes only for a number that has no meaning, so it is always a mistake in the program.

## Versions

This is version 1 of each interface. Later versions add to it, and what is there stays as it is. Bind the lower one of
the version that you know and the version that Luminus says.
