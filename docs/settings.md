# The settings

Everything that can be chosen is kept in one file, `~/.config/plumora/settings.toml`. The desktop follows as soon as the file
changes, whether you edit it or use the [command](command.md). There is nothing to restart.

The file has only what you have chosen. Take a line out, and the usual value counts again. Without the file, everything is as
usual.

```toml
[look]
dark = true

[bar]
programs = ["files", "firefox"]
all = [
  { edge = "bottom", hides = "never" },
  { edge = "top", size = 44, middle = ["clock"], screen = "DP-1" },
]
```

A mistake in the file costs only what is wrong: all other settings count, and `plumora check` says what has to be changed.

## All of them

| Setting | Usual | What it does |
| --- | --- | --- |
| `look.dark` | `false` | Dark or light, for the desktop and the titles of the windows |
| `look.accent` | `"purple"` | The color of what is chosen, switched on or open: `"purple"`, `"blue"`, `"teal"`, `"green"`, `"orange"`, `"pink"` or `"gray"` |
| `look.blur` | `true` | Blurs what is behind the bar and the panels. Without it they shine through less |
| `look.wallpaper` | `"Plumora"` | The picture behind the windows, light or dark as the desktop. `"Sky"` follows the time of the day, `"#6A57D5"` is a color, and `"~/Pictures/sea.jpg"` is a picture of yours: JPEG, PNG, WebP, GIF or SVG. As long as that is not there, it is the usual one |
| `look.icons` | `"Plumora"` | The theme of the icons of programs and files |
| `bar.all` | one bar below | Which bars there are, see [below](#bars) |
| `bar.programs` | `["files", "browser", "terminal", "editor", "store"]` | The programs that are always on the bar, see [below](#programs-on-the-bar) |
| `bar.titles` | `false` | Shows the titles of the windows beside their icons, as long as there is room |
| `bar.everywhere` | `true` | Shows the windows of all workspaces, and not only those of the one that you see |
| `bar.joins` | `"full"` | When the windows of a program become one button: `"full"` when there is no room for all, `"always"` or `"never"` |
| `bar.seconds` | `false` | Shows the seconds of the clock |
| `bar.date` | `true` | Shows the date below the time |
| `bar.percent` | `true` | Shows how full the battery is, beside its sign |
| `time.hours` | `"usual"` | `"12"` or `"24"` hours, or `"usual"` for what your language does |

## Bars

`bar.all` is a list with one bar or more. Each has these parts, and what you leave out is as usual.

| Part | Usual | What it is |
| --- | --- | --- |
| `edge` | `"bottom"` | `"bottom"`, `"top"`, `"left"` or `"right"` |
| `hides` | `"covered"` | `"covered"`: goes away while a window fills the screen. `"unused"`: goes away whenever nobody points at it. `"never"`: always stays, and windows leave room for it |
| `size` | `56` | How high it is, or how wide at a side, from 44 to 88. Everything on it grows with it |
| `screen` | all screens | The name of the only screen that has it, such as `"DP-1"` |
| `start`, `middle`, `end` | see below | What stands on it, in that order |

A bar that has gone away comes back when you point at its edge of the screen, and when a window calls for you.

These can stand on a bar, each of them once, but `line` and `space` as often as you like:

| Name | What it is |
| --- | --- |
| `start` | The button of the menu |
| `overview` | The button that shows all windows |
| `programs` | Your programs, and all windows |
| `workspaces` | The workspaces |
| `tray` | The icons of programs that go on without a window |
| `status` | The network, the sound and the battery |
| `clock` | The time and the date |
| `desktop` | Puts all windows away, and brings them back |
| `line`, `space` | A line, or some room, between two others |

The usual bar is `start = ["start", "overview", "line", "programs"]` and `end = ["tray", "status", "clock"]`. A bar that names
any of the three groups has only what you name.

## Programs on the bar

`bar.programs` has the names of `.desktop` files without their end, such as `"org.gnome.Calculator"`. `files`, `browser`,
`terminal`, `editor` and `store` stand for the program that you have chosen for that, and need no change when you choose another.
You can also drag the buttons on the bar, or right-click them.
