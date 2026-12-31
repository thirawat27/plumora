# Scripts

```sh
luminus do workspace next, maximize   # do something
luminus get windows                   # ask for something
luminus watch                         # hear what changes
```

This works in every program that runs in Luminus, such as a terminal.

## Do

`luminus do` takes the same [actions](keys.md#all-actions) as a key:

```sh
luminus do use firefox else run firefox
luminus do size 50%x100%, place 0 0
luminus do "run foot -e sh -c 'date; read x'"
```

Put quotes around it when there is something in it that your shell would change, such as `*` or `;`.

It says nothing when it was understood, and ends with 0. Otherwise it says what is wrong, and ends with 1:

```text
$ luminus do maximise
Nothing is called "maximise". Perhaps it is "maximize"
```

`windows next` is for a key that is held with Alt. In a script, use `use` with the name of a program or the `id` of a
window.

## Get

`luminus get windows` answers with one line. Here it is with room between the parts:

```json
[
  {
    "id": "9af5b5b7db2aff8ade3c084d7a5022eb",
    "program": "firefox",
    "title": "A page",
    "screen": "HEADLESS-1",
    "workspace": 1,
    "x": 440, "y": 228, "width": 400, "height": 300,
    "active": true,
    "seen": true,
    "hidden": false,
    "maximized": false,
    "fullscreen": false,
    "on-top": false,
    "everywhere": false,
    "aside": false,
    "rolled": false,
    "arranged": false,
    "calls": false,
    "dialog": false,
    "tabs": 0
  }
]
```

| | |
|---|---|
| `id` | Says which window it is, as long as it is there. `luminus do use` takes it as well |
| `program`, `title` | What a [rule](rules.md) compares |
| `screen`, `workspace` | Where it is. Both are missing while there is no screen |
| `x`, `y`, `width`, `height` | In points, without the title, across all screens |
| `active` | It has the keyboard |
| `seen` | It is on a workspace that a screen shows, and was not put away. Another window may still cover it |
| `hidden` | It was put away |
| `aside`, `rolled` | It was put aside, or only its title is seen |
| `arranged` | It has its place from the workspace, not from you |
| `calls` | It wants somebody to look at it |
| `dialog` | It belongs to another window |
| `tabs` | How many windows share its place, or 0 |

The window that was used last comes first.

`luminus get screens` tells of the screens and their workspaces:

```json
[
  {
    "name": "HEADLESS-1",
    "description": "Headless output 1",
    "x": 0, "y": 0, "width": 1280, "height": 720,
    "scale": 1,
    "active": true,
    "stage": false,
    "workspaces": [
      {"number": 1, "shown": true, "windows": 2, "arranged": "free"},
      {"number": 2, "shown": false, "windows": 0, "arranged": "free"}
    ]
  }
]
```

`active` is the screen that was used last. `arranged` is one of `free`, `halves`, `main`, `row` and `one`.

With `jq` you take out what you need:

```sh
luminus get windows | jq -r '.[] | select(.active) | .title'
```

## Watch

`luminus watch` first tells how everything is, and then writes a line for each thing that changes. It ends when Luminus
does.

| Line | When |
|---|---|
| `{"event":"screens","screens":[…]}` | A screen or a workspace has changed. It is the same as `luminus get screens` |
| `{"event":"window","window":{…}}` | A window is new, or something about it has changed. It is the same as in `luminus get windows` |
| `{"event":"gone","id":"…"}` | A window has closed |
| `{"event":"settings"}` | The settings were read again |

More of these may come, and more names in each of them. Leave out what you do not know.

## A whole script

[status.py](../examples/status.py) needs nothing but Python. It writes a line for a bar whenever something changes:

```sh
python3 examples/status.py
```

```text
[1] · · ·  A page
1 [2] · ·  notes
```

A script can start together with Luminus. For this one, copy it to that folder first:

```conf
start = python3 ~/.config/luminus/status.py > /tmp/status
```

## Without the command

The command talks to a socket, `$LUMINUS_SOCKET`. Write one line, such as `get windows`, and read until the end:

- `get` answers with a line of JSON.
- `do` answers with `done`.
- `watch` goes on with one line for each thing.
- If something is wrong, the answer is `wrong` and the reason.

```python
import json, os, socket

with socket.socket(socket.AF_UNIX) as luminus:
    luminus.connect(os.environ["LUMINUS_SOCKET"])
    luminus.sendall(b"get windows\n")
    print(json.loads(luminus.makefile().read()))
```

Only programs of the same person can use it. A question has at most 4095 letters, and 64 programs can ask at the same
time. There is no such socket when a desktop has started Luminus with `--trusted`.
