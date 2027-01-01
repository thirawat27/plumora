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
| `look.blur` | `true` | Blurs what is behind the bar and the panels. Without it they are solid |
| `look.simple` | `"auto"` | Draws less, for slow computers: nothing is blurred, and what nobody uses goes sooner. `"auto"` switches it on when movements come too late, and tells you. `"on"` and `"off"` stay as they are |
| `look.contrast` | `false` | Lines and letters are easier to see |
| `look.still` | `false` | Everything is at its place at once, and nothing glides there |
| `look.wallpaper` | `"Plumora"` | The picture behind the windows, light or dark as the desktop. `"Sky"` follows the time of the day, `"#6A57D5"` is a color, and `"~/Pictures/sea.jpg"` is a picture of yours: JPEG, PNG, WebP, GIF or SVG. As long as that is not there, it is the usual one |
| `look.icons` | `"Plumora"` | The theme of the icons of programs and files |
| `look.font` | `"Noto Sans"` | The font of everything that the desktop writes |
| `look.programs` | `true` | Programs of GTK, Qt and others get the colors, the font and the icons of the desktop, see [below](#programs-of-others) |
| `desktop.icons` | `true` | Shows the files of the desktop folder on the wallpaper, see [below](#icons-on-the-desktop) |
| `desktop.clock` | `false` | Shows a large clock with the date on the wallpaper |
| `desktop.things` | `[]` | The cards on the wallpaper, such as `["calendar", "coming", "music", "computer", "note", "note-2"]`, see [below](#things-on-the-desktop) |
| `shelf.edge` | `"left"` | At which edge of the screens the [shelf](#the-shelf) comes when you pull something there, or `"right"`. With `"never"` only its key opens it, at the right edge |
| `clipboard.most` | `25` | How many of the things that you have copied are kept, up to 100. With `0` it is none, and what you copy goes with the program from which it is |
| `shot.folder` | `"Screenshots"` | Where pictures of the screen are kept: a folder in the one for your pictures, or a whole path. The usual one is called as your language says it |
| `shot.pointer` | `false` | The pointer is in pictures of the screen |
| `shot.copy` | `true` | A picture of the screen that is saved can also be pasted |
| `video.folder` | `"Screen recordings"` | Where videos of the screen are kept: a folder in the one for your videos, or a whole path. The usual one is called as your language says it |
| `video.sound` | `true` | What the computer plays is in videos of the screen |
| `video.microphone` | `false` | The microphone is in videos of the screen |
| `video.pointer` | `true` | The pointer is in videos of the screen |
| `video.rate` | `60` | How many pictures videos have in a second, from 5 to 120. 60 is as in KDE, and 30 as in GNOME is enough for a slow computer |
| `video.quality` | `60` | From 1 to 100. More makes videos sharper, and their files larger. At 100 hardly anybody sees a difference to the screen, and 60 is what x264 takes by itself |
| `video.size` | `100` | How large videos are, from 10 to 100 percent of what is on the screen |
| `video.files` | `"any"` | `"mp4"`, `"webm"`, or `"any"` for what this computer does best |
| `video.after` | `0` | So many seconds are left to get ready, up to 60 |
| `bar.all` | one bar below | Which bars there are, see [below](#bars) |
| `bar.programs` | `["files", "browser", "terminal", "editor", "store"]` | The programs that are always on the bar, see [below](#programs-on-the-bar) |
| `bar.titles` | `false` | Shows the titles of the windows beside their icons, as long as there is room |
| `bar.everywhere` | `true` | Shows the windows of all workspaces, and not only those of the one that you see |
| `bar.joins` | `"full"` | When the windows of a program become one button: `"full"` when there is no room for all, `"always"` or `"never"` |
| `bar.seconds` | `false` | Shows the seconds of the clock |
| `bar.date` | `true` | Shows the date below the time |
| `bar.event` | `false` | The next event of the day stands there instead of the date, as long as there is one. An upright bar has no room for it |
| `bar.percent` | `true` | Shows how full the battery is, beside its sign |
| `menu.favorites` | `["browser", "files", "terminal", "editor", "store"]` | The programs that the start menu shows first, by the same names as `bar.programs` |
| `programs.sets` | `[]` | Programs that are opened together: `["Work = firefox, org.gnome.Geary"]`. The overview makes them. A set of work is a table: `{ name = "Work", programs = ["firefox"], spaces = [2], wallpaper = "Sky", quiet = true }`, where all but the name can be missing. `ask sets` keeps how everything is now as one |
| `network.places` | `[]` | What changes when the computer comes into a Wi-Fi network, see [below](#places) |
| `time.hours` | `"usual"` | `"12"` or `"24"` hours, or `"usual"` for what your language does |
| `time.second_calendar` | `"none"` | Another calendar beside the usual one in the control panel: `"chinese"`, `"thai"` with the Buddhist holy days, or `"islamic"` (Umm al-Qura), see [below](#second-calendar) |
| `alarms.all` | `[]` | Alarms, such as `["07:30 mon tue wed thu fri = Work"]`, see [below](#alarms) |
| `alarms.later` | `10` | After how many minutes an alarm rings again when you choose "Later", from 1 to 60 |
| `language.desktop` | `"system"` | The language of all programs from the next login on, such as `"th_TH.UTF-8"`. It has to be installed |
| `language.formats` | `"system"` | The language whose dates, numbers and money they write |
| `windows.gap` | `8` | The room around windows that share a screen, from 0 to 48 |
| `windows.corners` | `12` | How round their corners are, from 0 to 24 |
| `windows.shadows` | `true` | Windows have shadows |
| `windows.follow` | `false` | The window below the pointer has the keyboard, without a click |
| `windows.raise` | `false` | That window comes to the front as well, after a moment |
| `windows.spaces` | `4` | How many workspaces there are after the login, from 1 to 12 |
| `windows.own_spaces` | `false` | Workspaces come and go by themselves: there is always an empty one behind the last one with a window, and the other empty ones go when you leave them. Those that have a name stay, and so do all before them. `windows.spaces` does not count then |
| `windows.space_names` | `[]` | Names for workspaces by their numbers, such as `["1 = Work", "2 = Mail"]`. The bar, the overview and the menu of a window show them. A name has no comma |
| `windows.place` | `"middle"` | Where new windows open: `"middle"` of the screen, each a little further down than the one before, `"free"` where they cover the least of the others, or `"pointer"` below the pointer. Dialogs stay with their window |
| `windows.double_click` | `"fill"` | What a double click on the title does: `"fill"` fills the screen or goes back, `"down"` makes the window as high as the screen, `"roll"` leaves only the title, `"hide"` puts it away, `"lower"` puts it behind the others, or `"nothing"`. See [below](#titles-of-windows) |
| `windows.middle_click` | `"nothing"` | The same for the middle button: `"lower"`, `"roll"`, `"hide"`, `"fill"` or `"nothing"` |
| `windows.right_click` | `"menu"` | The same for the right button: `"menu"`, `"lower"`, `"roll"`, `"hide"` or `"nothing"` |
| `windows.wheel_rolls` | `false` | The wheel on a title rolls the window up, so that only the title stays, and down again |
| `windows.buttons` | `"usual"` | At which end of the title the buttons are: `"left"`, `"right"`, or `"usual"` for where lines end in your language |
| `windows.hide_button` | `true` | There is a button that puts the window away |
| `windows.fill_button` | `true` | There is a button that fills the screen |
| `windows.remember` | `false` | A program opens its window again where it was the last time, and as large. This counts more than `windows.place` |
| `windows.tearing` | `false` | A game that fills the screen may show each picture at once, which can tear it in two |
| `windows.switcher` | `"pictures"` | How Alt+Tab shows the windows: as `"pictures"`, `"icons"` or `"names"` |
| `windows.top_left` | `"nothing"` | What the pointer does that rests in the corner at the top left: `"desktop"` puts all windows away, `"next"` and `"previous"` go to another workspace, `"overview"` shows all windows, `"arrange"` lets those of the workspace lie side by side, and `"start"` opens the start menu |
| `windows.top_right` | `"nothing"` | What the pointer does that rests in the corner at the top right: `"desktop"` puts all windows away, `"next"` and `"previous"` go to another workspace, `"overview"` shows all windows, `"arrange"` lets those of the workspace lie side by side, and `"start"` opens the start menu |
| `windows.bottom_left` | `"nothing"` | What the pointer does that rests in the corner at the bottom left: `"desktop"` puts all windows away, `"next"` and `"previous"` go to another workspace, `"overview"` shows all windows, `"arrange"` lets those of the workspace lie side by side, and `"start"` opens the start menu |
| `windows.bottom_right` | `"nothing"` | What the pointer does that rests in the corner at the bottom right: `"desktop"` puts all windows away, `"next"` and `"previous"` go to another workspace, `"overview"` shows all windows, `"arrange"` lets those of the workspace lie side by side, and `"start"` opens the start menu |
| `keyboard.layouts` | `[]` | What the keys write, by the names of XKB: `["us", "th"]` or `["us(dvorak)"]`, up to four. Super+Space goes to the next one. Without any it is that of the system |
| `keyboard.caps` | `"usual"` | What Caps Lock is: `"escape"`, `"ctrl"` or `"nothing"` |
| `keyboard.repeat` | `25` | How often a held key comes again in a second, from 0 to 80 |
| `keyboard.delay` | `600` | After how many milliseconds that begins, from 150 to 1500 |
| `keyboard.numbers` | `false` | The keys at the right side write numbers after the login |
| `keyboard.by_window` | `false` | Each window keeps the language that you have written in it last |
| `keyboard.one_by_one` | `false` | Shift, Ctrl, Alt and Super count for the next key when you tap them |
| `keyboard.five_shifts` | `false` | Five quick taps of Shift switch that on and off |
| `keyboard.slow` | `0` | For how many milliseconds a key has to be held until it counts, up to 2000 |
| `keyboard.bounce` | `0` | For how many milliseconds the same key does not count again, up to 2000 |
| `keyboard.pointer` | `false` | The numbers at the right side of the keyboard move the pointer and click |
| `keyboard.pointer_speed` | `600` | How many points in a second it goes then once you have held a key for a second, from 50 to 3000 |
| `keyboard.keys` | `[]` | Keys that do something else than usual, see [below](#keys-and-screens) |
| `screens.all` | `[]` | The size, the scale and the place of screens, see [below](#keys-and-screens) |
| `screens.night` | `"never"` | When the screens are warmer: `"hours"` between the two below, or `"always"`. The graphics card has to know this, and those of virtual computers often do not |
| `screens.night_from` | `19` | The hour at which that begins, from 0 to 23 |
| `screens.night_until` | `6` | The hour at which it ends |
| `screens.night_warmth` | `4000` | How warm they are then, from 1500 to 6000 kelvins. Less is warmer |
| `screen_time.count` | `false` | Counts how long you use the screen today, and with which programs. It stays on this computer, and only until the day is over |
| `screen_time.break` | `0` | After how many minutes without a break the desktop reminds you of one, up to 240. 0 is never. Five minutes away are a break |
| `files.list` | `false` | The program for files shows a list with sizes and times, and not pictures |
| `files.order` | `"name"` | What comes first in a folder: `"name"`, `"time"` with the last one first, `"size"` with the largest first, or `"kind"` |
| `files.turned` | `false` | The other way round |
| `files.hidden` | `false` | Shows files whose names begin with a dot as well |
| `files.preview` | `false` | Shows what is in the chosen file beside the files, in a window that is wide enough and has only one side |
| `crashes.tell` | `true` | Tells you when a program ends by itself, and keeps what is known of it on this computer, for the page "Problems" and `plumora crashes`. Without it nothing is kept |
| `notices.quiet` | `false` | Do not disturb: messages are only kept, and only urgent ones pop up |
| `notices.quiet_hours` | `false` | The same every day between the two hours below |
| `notices.quiet_from` | `22` | The hour at which that begins, from 0 to 23 |
| `notices.quiet_until` | `7` | The hour at which it ends |
| `notices.quiet_shown` | `true` | The same as long as the screen is shared or recorded, so that nobody else sees what is private. Messages are kept meanwhile, and only urgent ones pop up |
| `notices.corner` | `"usual"` | Where messages pop up: `"top-left"`, `"top-right"`, `"bottom-left"`, `"bottom-right"`, or `"usual"` for below where lines end in your language |
| `notices.seconds` | `6` | How long they stay, from 2 to 60 seconds. Urgent ones stay until you close them |
| `notices.fullscreen` | `false` | They show also over a window that fills the screen. Urgent ones always do |
| `notices.programs` | `[]` | Programs with a way of their own, see [below](#messages-of-programs) |
| `lock.after` | `10` | After how many minutes without anybody the screens are locked, up to 120. 0 is never |
| `lock.grace` | `0` | For how many seconds after that a key is enough, without the password, up to 120 |
| `lock.sleep` | `true` | The screens are locked before the computer sleeps |
| `lock.notices` | `"number"` | What locked screens say of new messages: `"number"` for how many there are, `"nothing"`, or `"all"` for who has sent them and what stands in them. Everybody who comes by can read that |
| `power.screens_off` | `15` | After how many minutes without anybody the screens go off, up to 120. 0 is never |
| `power.sleep_on_battery` | `20` | After how many minutes without anybody the computer sleeps while it uses its battery, up to 240. 0 is never |
| `power.sleep_plugged_in` | `0` | The same while it is plugged in, or has no battery |
| `power.sleep_deep` | `false` | When the battery is nearly empty while the computer sleeps, what is open goes to the disk, and it goes off. This needs a computer that can hibernate |
| `power.before_events` | `true` | One notification if the battery will be empty before the next event of the calendar is over. It comes after the battery was used for at least five minutes, and for events that begin within four hours |
| `power.awake` | `false` | As long as it is on, nothing happens by itself when nobody uses the computer: the screens are not locked, do not go off, and it does not sleep. For a film or a talk. The bar has a sign for it, and [`plumora awake`](command.md#staying-awake) turns it on and off |
| `sound.events` | `true` | Short sounds for messages that pop up, for the charger, and for another volume while nothing plays. Programs that make a sound of their own can say so, and then there is only that one |
| `power.lid` | `true` | Closing the lid does what the system is set to, which is to sleep. `false` is nothing |
| `power.button` | `"ask"` | What the button does that switches the computer on: `"ask"` for the panel with all ways to leave, `"sleep"`, `"off"` or `"nothing"` |
| `clean.trash` | `0` | What is in the trash for more days than this goes for good, up to 180. 0 is never |
| `clean.downloads` | `0` | Downloads that nobody has touched for so many days go into the trash |
| `clean.kept` | `0` | What programs keep to be faster, in `~/.cache`, goes for good after so many days. They make it again |
| `mouse.speed` | `0` | From -100 to 100 |
| `mouse.even` | `false` | The pointer goes the same way however fast the hand is |
| `mouse.natural` | `false` | The wheel moves the page and not the view |
| `mouse.left_handed` | `false` | Changes the buttons with each other |
| `mouse.scroll` | `100` | How far the wheel scrolls, from 25 to 400 percent |
| `mouse.middle` | `false` | Both buttons at once are the middle one |
| `mouse.angle` | `0` | How many degrees the mouse lies turned to the right in the hand, up to 359, so that up is up again |
| `mouse.paste` | `true` | The middle button writes what you have marked last |
| `mouse.scroll_button` | `"no"` | A button that scrolls while you hold it and move the mouse, for those without a wheel: `"middle"`, `"right"`, `"back"` or `"forward"` |
| `mouse.scroll_lock` | `false` | You press that button once, and once more at the end, and do not hold it |
| `access.reader` | `false` | Orca reads the screen aloud, see [below](#reading-aloud) |
| `access.screen_keys` | `"tablet"` | When a keyboard comes on the screen by itself: `tablet`, `always` or `never`, see [below](#fingers) |
| `access.tablet` | `"auto"` | Whether everything is made for fingers: `auto` is so without a real keyboard, `on` or `off` |
| `access.zoom_step` | `125` | How much larger the screen gets with each press of Super+=, in percent, from 105 to 400. Super+- goes back |
| `access.zoom_lens` | `0` | How wide the part around the pointer is that gets larger, up to 4000. 0 is the whole screen |
| `access.zoom_smooth` | `true` | The larger picture has soft edges. Without it each point is a square |
| `mouse.rest_click` | `0` | After how many milliseconds a pointer that rests clicks, up to 5000. 0 is never |
| `touchpad.speed` | `0` | From -100 to 100 |
| `touchpad.natural` | `true` | Two fingers move the page and not the view |
| `touchpad.left_handed` | `false` | Changes the buttons with each other |
| `touchpad.scroll` | `100` | How far two fingers scroll, from 25 to 400 percent |
| `touchpad.tap` | `true` | A tap is a click, and one with two fingers the right button |
| `touchpad.drag` | `true` | A tap and a finger that stays drag |
| `touchpad.typing` | `true` | The touchpad rests while you type |
| `touchpad.even` | `false` | The pointer goes the same way however fast the finger is |
| `touchpad.scroll_way` | `"usual"` | With what it scrolls: `"fingers"` are two of them, `"edge"` is one at the right edge, and `"never"` is not at all. `"usual"` is what suits the touchpad |
| `touchpad.click` | `"usual"` | Which button it is when you press the touchpad down: `"areas"` has the buttons at its lower edge, and with `"fingers"` two of them are the right button |
| `touchpad.tap_order` | `"right-middle"` | What two fingers and three fingers are: `"right-middle"` or `"middle-right"` |
| `touchpad.drag_lock` | `"no"` | You can lift the finger while you drag: `"short"` for a moment, `"yes"` until the next tap |
| `touchpad.drag_fingers` | `"no"` | So many fingers drag without a tap: `"three"` or `"four"`. Swipes with as many are gone then |
| `touchpad.rest` | `"never"` | When the touchpad does nothing at all: `"mouse"` while there is a mouse, or `"always"` |
| `touchpad.three_left` | `"next"` | What three fingers do that go to the left, see [below](#swipes) |
| `touchpad.three_right` | `"previous"` | What three fingers do that go to the right |
| `touchpad.three_up` | `"overview"` | What three fingers do that go up |
| `touchpad.three_down` | `"leave"` | What three fingers do that go down |
| `touchpad.four_left` | `"nothing"` | What four fingers do that go to the left |
| `touchpad.four_right` | `"nothing"` | What four fingers do that go to the right |
| `touchpad.four_up` | `"nothing"` | What four fingers do that go up |
| `touchpad.four_down` | `"nothing"` | What four fingers do that go down |
| `pen.all` | `[]` | How the pens of drawing tablets are used, see [below](#pens) |
| `pointer.size` | `24` | How large the pointer is, from 16 to 96. Programs that are open follow when you start them again |
| `pointer.theme` | `"default"` | The look of the pointer. `"default"` is that of the system |
| `pointer.hide_typing` | `false` | The pointer is hidden while you type |
| `pointer.hide_after` | `0` | After how many seconds the pointer is hidden when nobody moves it, up to 60. 0 is never |

The settings that begin with `windows`, `keyboard`, `mouse`, `touchpad` and `pointer` are for the window manager, Luminus.
Lines of your own for it, such as keys and rules, go into `~/.config/luminus/luminus.conf`. What you have chosen here
counts more than a line for the same thing there, and only what differs from the usual is told to it. From both comes the file
that it reads, `$XDG_RUNTIME_DIR/plumora/luminus.conf`. Leave that alone, because it is written again after each change.

## Keys and screens

Both are lists of lines, in the words of the window manager. Its guide has [all actions for
keys](https://github.com/thirawat27/luminus/blob/main/docs/keys.md), and [what a screen can
be](https://github.com/thirawat27/luminus/blob/main/docs/screens.md).

```toml
[keyboard]
keys = ["super+b = run firefox", "super+left = none"]

[screens]
all = ["eDP-1 = scale 1.5, place 0 0", "HDMI-A-1 = size 2560x1440, rate 144, place 1280 0"]
```

The page "Display" writes the lines of the screens, and keeps what it does not know, such as `margin`. HDR has a switch there if
the screen says that it can do it. You can also write it: `"DP-1 = hdr on"`. A color profile is an ICC file of a screen that was
measured: `"eDP-1 = profile /home/emma/.local/share/icc/laptop.icc"`. The page finds those in `~/.local/share/icc` and in
`color/icc` of the folders in `XDG_DATA_DIRS`. Both need a graphics card, so a computer without 3D has neither, and with
either a picture of the whole screen has colors that look wrong elsewhere. Nobody has tried them on a real screen here yet.

With `release` behind them, keys do it when they go up: `"super+b release = run firefox"`. So the same keys can begin something
and end it again.

Some keys ask the desktop itself for something. These are the usual ones, and `none` takes one away:

| Keys | Action | What opens |
| --- | --- | --- |
| `alt+f2` | `ask run` | A field for a command. Enter runs it, and Tab runs it in a terminal |
| none | `ask sets` | The sets of work, to switch to one or to keep a new one. `ask sets Work` switches to this one |
| `super+v` | `ask clips` | What you have copied, to paste it again |
| `super+shift+s` | `ask shelf` | The shelf for files, pictures and texts on their way, see [below](#the-shelf) |
| `super+.` | `ask emoji` | Emoji by their names in English, Thai and Arabic. Enter copies one |
| `ctrl+shift+escape` | `run plumora tasks` | The task manager |
| `print` | `run plumora shot` | A picture of the screen: choose a part or a window, and draw on it |
| `shift+print` | `ask shot screen` | A picture of the whole screen, at once |
| `alt+print` | `ask shot window` | A picture of the window that is used, at once |
| `super+alt+d` | `run plumora draw` | Tools to draw on the screen while everything goes on. The same again ends it |
| `super+ctrl+space` | `ask mend` | Nothing: text that you have typed with the wrong layout and marked is typed anew with the next one of `keyboard.layouts`, such as `l;ylfu` that was meant to be `สวัสดี` |
| `ctrl+alt+delete` | `ask leave` | The panel for logging out and switching off |
| `super+tab` | `ask overview` | All windows and workspaces. Pull a window to another workspace, or between two of them for one of its own |

The page "Shortcuts" also changes the keys, `bar.all` and `windows.buttons` in one go: a bar at the bottom or at the
top, the programs in the middle, or keys for arranging windows. It shows first what changes, and goes back on demand: what was there before is in
`~/.local/state/plumora/hands`. The keys that you have given to programs stay, unless the others need them.

## Swipes

Three fingers on a touchpad go to the workspace beside when they swipe to the left or right, open the overview when they go up,
and close it when they go down. Each way of three and of four fingers can do something else:

| Word | What it does |
| --- | --- |
| `nothing` | The program below the pointer gets the fingers |
| `overview`, `leave` | Opens the overview, or closes it |
| `next`, `previous` | The next workspace, or the one before. It comes along with the fingers when `next` goes to the left and `previous` to the right |
| `desktop` | Puts all windows away, and brings them back |
| `arrange` | The windows of the workspace lie side by side, and once more in another way |
| `fill` | The window fills the screen or not |
| `start` | The start menu |

## Pens

Each line of `pen.all` is the name of a pen and how it is used. A `*` stands for any letters.

```toml
[pen]
all = ["Wacom Intuos Pen = screen DP-1, area 0% 0% 50% 100%, turn over, pressure 10% 90%"]
```

| Word | What it does |
| --- | --- |
| `screen DP-1` | The pen belongs to this screen, and not to all of them |
| `area 0% 0% 50% 100%` | Only this part of the tablet is used, and reaches all of the screen: its left, upper, right and lower end |
| `turn over` | The tablet lies the other way around, such as for the left hand |
| `pressure 10% 90%` | From where on the pressure counts, and where it is all of it |

Super+L [locks the screens](command.md#leaving). It works without the rest of the desktop, so it is `run plumora lock`.

`run plumora microphone on` as the action of a key turns the microphones on only as long as you hold it.

Super+A opens the control panel, and the keys for music reach the program that plays. The lines in here, and those in your own
`luminus.conf`, count more than all these.

The page "Display" of the settings asks whether you can see the screen. Without an answer it goes back after 15 seconds.
What you write into the file yourself has no such way back.

## Titles of windows

The buttons are the same on every window that gets its title from the desktop, and on those of Plumora itself, such as the
settings. Programs that draw a title of their own, as many of GNOME and most browsers do, have their own buttons and clicks.

Those of Plumora itself can fill the screen, put themselves away and show the menu after a click. The window manager lets no
window put itself behind others or roll itself up, so with `"lower"`, `"roll"` and `"down"` a click on their title does nothing.

## Reading aloud

`access.reader`, Super+Ctrl+Enter or [`plumora reader`](command.md#reading-aloud) begins Orca, which speaks what has the
keyboard and what changes. The bar, the menus, the settings, the locked screens and every other part of Plumora tell it what
they show, and so do programs of GTK and Qt from then on. As long as nobody has it on, nothing of that runs. Orca has to be
installed, with a voice such as espeak-ng. The keys that Orca itself has for reading on do not reach it here yet; Tab and the
arrows move, and it speaks what they come to.

## Fingers

A computer with a screen for fingers and no keyboard is a tablet: the bar and the titles of windows get larger, and a keyboard
comes on the screen when you begin to write, and goes when you end. `access.tablet` or
[`plumora tablet`](command.md#fingers) says so without looking. A keyboard that is only folded away is still a keyboard for
Plumora, because the window manager does not tell it of that yet. For such a computer the control panel has a button: turned
back to what the computer would be by itself, it goes on to follow the keyboard.

The keyboard has the layouts of `keyboard.layouts`, and the globe goes to the next one. A key that is held has more signs to
choose from: slide to one of them and let go. Shift is for one letter, and pressed twice for all that follow. Ctrl, Alt, Esc,
Tab and the arrows are on the third page. It also writes in programs for X11, on the locked screens and on the login screen.
Super+Ctrl+O or its button on the bar opens and closes it at any time.

It comes by itself only where a program says that somebody writes, as those of GTK, Qt and Plumora do. With an input method such
as Fcitx it does not, because only one of both can know it: open it with the button then.

## Alarms

```toml
[alarms]
all = ["07:30 mon tue wed thu fri = Work", "09:00 sat sun morning", "05:15 2027-01-03 beeps = Flight"]
later = 10
```

First comes the time, always with 24 hours. Behind it stand the days on which the alarm rings: `mon`, `tue`, `wed`, `thu`, `fri`,
`sat` and `sun`. Without any of them it rings once, on the date that stands there or, without one, as soon as the clock shows that
time. Then it is `off`, and so is one that you do not need for a while. The sound is `bells`, `morning`, `beeps` or `silent`. What
stands behind the `=` is its name.

An alarm rings for five minutes at the most, as loud as the computer is, and stays on the screen until you choose "Later" or
"Stop". It cannot wake up a computer that sleeps or is off. What you have missed then is said once, when you are back.

## Places

`network.places` has a table for each Wi-Fi network in which something is to be otherwise:

```toml
[network]
places = [
    { network = "Office", volume = 0, printer = "Big_Laser", open = "Work", quiet = true },
    { network = "Home", volume = 60, output = "alsa_output.pci-0000_00_1f.3.analog-stereo", quiet = false },
]
```

| Word | What it does |
| --- | --- |
| `network` | The name of the network |
| `volume` | How loud the sound is, in percent. `0` switches it off |
| `output` | What plays the sound, by its id. If it is not there, the sound stays where it is |
| `printer` | The usual printer, by its name for CUPS |
| `open` | The name of one of your [sets of programs](#all-of-them), whose programs open |
| `quiet` | Whether nothing pops up, as `notices.quiet` |

What is missing stays as it is. It happens once, when the computer comes into another network than before, and after the login
when the desktop is there. The same network once more, such as after a sleep, changes nothing, so that it does not undo what you
have chosen since. A notification says what has changed, and "Put it back" makes it as it was. Programs that have opened stay. On
the page "Network", the gear of a network that you know does all of that.

## Second calendar

With `time.second_calendar` the control panel has the day of another calendar below each day, and its whole name when you open
the day. A day that nobody has settled yet has none, because a wrong one would be worse.

- `"chinese"` knows the days from 2000 to 2050, as they are published. A month begins on the day of the new moon in Beijing.
- `"thai"` has the waxing and the waning moon, and the holy days in another color. It knows the days up to November 2028. The old
  rules for the years after that do not agree on which of them are a day longer, so they come with later versions.
- `"islamic"` is the Umm al-Qura calendar of Saudi Arabia, from 1420 to 1474 (1999 to 2052). Where somebody has to see the moon
  first, a month can begin a day later.

## Calendars on the internet

The accounts are on the page "Date and time", and with [`plumora calendar`](command.md#calendar). They are not in this file: which
ones there are stands in `~/.local/state/plumora/accounts`, and their passwords are in the keyring. Most servers want a password for
apps, which you make in your account there, and not the one with which you log in.

## Messages of programs

Each line of `notices.programs` is a program and what becomes of its messages. The program is the name of its `.desktop` file
without the end, or what it calls itself.

```toml
[notices]
programs = ["org.gnome.Geary = list", "org.gnome.clocks = always"]
```

| Word | What it does |
| --- | --- |
| `usual` | As for all others |
| `always` | They pop up also while you do not want to be disturbed |
| `list` | They are only kept, and never pop up |
| `never` | They are thrown away |

## What is kept elsewhere

The programs that open web pages, mail, pictures and so on are the same for all desktops. The page "Usual programs" writes them
into `~/.config/mimeapps.list`, and the terminal into `~/.config/xdg-terminals.list`. How loud it is, the networks and the power
plan are kept by the services of the computer.

The programs that start with the login are files in `~/.config/autostart`, as on other desktops. Those of the system are in
`/etc/xdg/autostart`. Turning one of them off puts a file of your own in front of it, and the system stays as it is.

## Phones and Thunderbolt

The page "Bluetooth" also shows the phones and computers that KDE Connect knows, with their battery, and lets a phone ring. It
needs KDE Connect on both. The page "Privacy and security" shows what hangs on Thunderbolt and USB4, by `bolt`, and which of it
may reach the computer. Both are kept by those programs and not in this file.

## Wi-Fi with a code

The page "Network" joins a network whose code is on a phone, a router or a card: "Scan a code" looks through the camera, and
"From a picture" reads one out of a file. It shows the name of the network and asks before it joins. This needs ZBar, and the page
says so where it is not there.

- The password goes from ZBar to the page and from there to NetworkManager. It stands in no list of processes, no file and no
  message, and ZBar does not tell it to other programs, which it would do otherwise.
- The camera goes off as soon as there is a code, after two minutes, and when the page is no longer seen.
- Networks with WEP and those of companies, which need an account, are not joined like that.

"Show a code" beside a network that you know does the opposite: a phone joins with it.

## What programs may do

The bar shows a sign as long as a program listens to a microphone or has a camera open, and says which one. The page "Privacy
and security" shows the same. It also lists what programs in a box, such as those of Flatpak, were allowed or refused: the
camera, the microphone, the place, pictures of the screen, notifications, and to go on without a window. Each answer can be
changed or forgotten, and then the program asks again. `xdg-permission-store` keeps the answers, and not this file. Programs of
Flatpak that go on without a window are listed where a portal knows them, and can be ended there.

Programs without a box do not ask, so nothing can be taken from them. A camera that reaches a program through PipeWire is shown
without the name of the program.

## Programs of others

With `look.programs`, programs that are not from Plumora look like the desktop as far as they can: light or dark, with its
accent, font, icons, pointer and the buttons of titles.

- Programs of GTK 3 and GTK 4 get themes of Plumora, one for each accent. For this the session writes into the settings of
  GNOME with `gsettings`, which comes with GTK. What you had there before is kept in `~/.local/state/plumora/before`, and
  comes back when you log out.
- Firefox, Chromium, programs of libadwaita and what runs in Flatpak ask the portal, `xdg-desktop-portal`. Plumora answers
  there without anything to set up. Programs of libadwaita have a shape of their own, and take only light or dark and the
  accent.
- Programs that want a picture of the screen or a color from it ask the portal, too. Plumora says which program it is, and gives
  nothing without your yes, each time. `xdg-desktop-portal` offers this only when `xdg-desktop-portal-gtk` is installed as well.
- Programs of Qt take their colors from GTK, if the part of Qt for that is installed (`qt6-gtk-platformtheme` or
  `qt6-gtk3`, on some systems in `qt6-qtbase-gui`). Whoever has set `QT_QPA_PLATFORMTHEME` or `QT_STYLE_OVERRIDE` keeps that.
  This counts from the next login on.

## Two graphics cards

On a computer with two of them the desktop uses the one with which the system has begun, which mostly saves energy. The menu of a
program, on the bar and in the start menu, opens it with the other one. Programs whose file says that they want the faster one
(`PrefersNonDefaultGPU`), such as many games, get it by themselves. Nothing of it is seen on a computer with only one.

## The look as a file

`plumora look save my.look` writes how the desktop looks into one file, also the wallpaper, and `plumora look open my.look`
makes a desktop look like that. The settings can do the same on the page "Personalize". Such a file changes only the look:
colors, wallpaper, icons, font, pointer, bars, and the gap, the corners and the shadows of windows. Everything else in it
does not count, so a file from somebody else can do no harm.

## To another computer

`plumora move save my.move` writes all that you have chosen into one file: the look with its wallpaper, the keys, the bars, the
sets of programs with their pictures, and every other setting. On the other computer `plumora move show my.move` shows what would
change, `plumora move open my.move` changes it, and `plumora move back` makes it as it was. The page "About" does the same.

- What belongs to the computer does not come along: its screens, its pens, how its mouse is turned, the tablet mode, whether it
  draws less, and its languages. A bar that was only on one screen is then on all.
- No password is in the file, nor an account, a network, something that you have copied, or a list of what you have used. Files
  and programs are not in it either, and neither are the lines that you have written yourself for the window manager.
- Keys that run a command stay away unless you want them, because a file from somebody else could do anything with them. They
  are shown first. Only open a file that you trust.

## Things on the desktop

Right-click the desktop and open **Things on the desktop** to put a card there, right where you have clicked, or to take it away:

| Card | What it shows |
| --- | --- |
| Calendar | The month with today in it, and the other months with the arrows |
| Next events | What is planned in your calendar |
| Music | What is playing, with its cover and its buttons |
| This computer | How busy the processor, the memory and the disk are |
| Note | What you write on it. There can be up to 20 |

Pull a card to another place with the mouse or a finger, and a note by its upper part. `Escape` lets it go back. The cards keep to
the lines of the icons, which make room for them, and no card comes over another one or over the clock. Each keeps its distance
to the nearer edge of the screen, so it stays there on another screen as well. Where there is no room at all, a card waits until
there is. They are only on the first screen. Right-click the desktop and choose **Undo** to take the last thing back.

`desktop.things` only says which cards there are. Their places are in `~/.local/state/plumora/desktop-things`, and the texts of
the notes in `~/.local/state/plumora/notes`, one file for each. A note that you remove keeps its text: it is still in the menu, and
comes back with it. Once a note is empty, its file goes. Nobody looks at the computer, the calendar or the music while there is
no card for it.

## Icons on the desktop

`desktop.icons` shows what is in the desktop folder, on the first screen. Which folder that is stands as `XDG_DESKTOP_DIR` in
`~/.config/user-dirs.dirs`, and it is `~/Desktop` without that. Hidden files are not shown, and nothing at all if the folder is
your home.

Pull an icon to another place with the mouse or a finger, into a folder on the desktop, or into the window of another program.
Files of other programs can be let go here as well: on the same disk they move, and from another one they are copied. Right-click, or rest a finger,
for a menu. These keys work after a click on the desktop:

| Keys | What they do |
| --- | --- |
| Arrows, `Home`, `End` | Go to another icon, with `Shift` to choose all on the way |
| A letter or more | Goes to the name that begins with it |
| `Enter` | Opens what is chosen, or the folder itself |
| `Delete` | Moves to the trash |
| `Ctrl`+`A` | Chooses all |
| `Ctrl`+`X`, `Ctrl`+`C`, `Ctrl`+`V` | Cuts, copies and pastes files, also from and into other programs |
| `Ctrl`+`Shift`+`N` | Makes a new folder |
| `Ctrl`+`Z`, `Ctrl`+`Shift`+`Z` | Takes the last thing back, and does it again |

**Shortcuts** open something that lies elsewhere. There are four ways to one:

- Right-click an empty place and choose **New shortcut**: to a program, a file or folder, or a web page.
- Right-click a program in the start menu and choose **Put on the desktop**. The same place takes it away again.
- Right-click something in the file manager and choose **Put on the desktop**.
- `plumora shortcut` in a terminal.

Right-click one and choose **Change the shortcut** for another name, another icon, or what it opens. Shortcuts to programs and
pages are `.desktop` files and those to files and folders are links, so other desktops know them too. Removing one never
touches what it leads to.

Nothing is ever put over another file, and nothing is deleted for good. Files go to the trash that all programs share, on the
same disk as the file. The places of the icons are no setting: they are in `~/.local/state/plumora/desktop-icons`.

## The shelf

The shelf is a small panel at the edge of the screen where files, pictures and texts wait for their new place. Pull something
to the middle of the edge that `shelf.edge` names, and the panel comes: let go over it. Later pull it out again into any
program, or onto the desktop, which gets a copy. `Super`+`Shift`+`S` and `plumora shelf` open and close it as well.

Files stay where they are, and the shelf only knows their places. Whoever takes them from there gets a copy, so nothing leaves
its folder because it was on the shelf. Texts and pictures out of a program are saved in `~/.local/state/plumora/shelf`, which
only you can read, until you take them off the shelf. There is room for 200 things.

A single text comes out as a text, so it can be let go in a field where one writes, or on the desktop, but not in a folder of
the file manager. Pulled together with something else, it comes out as a file.

Choose several with `Ctrl` or `Shift` and pull them together, or pull "Take all". These keys work while the shelf has the
keyboard, as after its own key or a click on it:

| Keys | What they do |
| --- | --- |
| Arrows, `Home`, `End` | Go to another thing, with `Shift` to choose all on the way |
| `Enter` | Opens what is chosen |
| `Delete` | Takes it off the shelf. The file itself stays |
| `Ctrl`+`A`, `Ctrl`+`C`, `Ctrl`+`V` | Chooses all, copies what is chosen, puts copied files there |
| `Escape` | Closes the shelf |

No program learns that something is pulled over another one. So a strip of one point that nobody sees lies at that edge, from a
fifth of its height to four fifths, and a click exactly on it reaches no window. Whoever needs that point chooses `"never"`.
The strip is not there over a window that fills the whole screen.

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
| `tray` | The icons of programs that go on without a window. What the middle button does there is up to each program |
| `status` | The network, the sound, whether the microphones are off, and the battery |
| `clock` | The time and the date |
| `desktop` | Puts all windows away, and brings them back |
| `line`, `space` | A line, or some room, between two others |

The usual bar is `start = ["start", "overview", "line", "programs"]` and `end = ["tray", "status", "clock"]`. A bar that names
any of the three groups has only what you name.

## Programs on the bar

`bar.programs` has the names of `.desktop` files without their end, such as `"org.gnome.Calculator"`. `files`, `browser`,
`terminal`, `editor` and `store` stand for the program that you have chosen for that, and need no change when you choose another.
You can also drag the buttons on the bar, or right-click them.

The wheel over the button of a program that plays makes this program louder or quieter.
