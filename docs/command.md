# The command `plumora`

For the terminal, for scripts and for keys. `plumora --help` lists what it can do.

## Settings

```sh
plumora setting                     # all of them, and what they can be
plumora setting look.dark           # only this one
plumora setting look.dark on        # changes it at once
plumora setting look.dark usual     # sets it back
plumora welcome                     # asks again what it asked at the first login
plumora look save my.look           # writes how the desktop looks into one file, with the wallpaper
plumora look open my.look           # makes the desktop look like that
plumora check                       # looks for mistakes in the file
```

`on`, `yes` and `true` are the same, and so are `off`, `no` and `false`. A list of names has commas between them:

```sh
plumora setting bar.programs files,firefox,terminal
```

So have the languages of the keyboard: `plumora setting keyboard.layouts us,th`.

Bars are written as in the file. The quotes keep the shell away from them:

```sh
plumora setting bar.all '[{ edge = "left", size = 72 }]'
```

[All settings](settings.md) are described on a page of their own.

`plumora settings` opens the window with the settings, and `plumora settings sound` opens it at a page. If it is open already,
it shows that page and comes to the front. The pages are `personalize`, `bar`, `windows`, `access`, `display`, `sound`,
`mouse`, `keyboard`, `shortcuts`, `network`, `bluetooth`, `printers`, `power`, `programs`, `startup`, `notices`, `people`,
`privacy`, `time`, `language`, `storage` and `about`.

## Programs

```sh
plumora program firefox     # starts it: the name of its .desktop file
plumora program browser     # the one that you have chosen for this
plumora startup             # the programs that start with the login
```

A key for a program, as the page "Shortcuts" makes it, uses the first one. `plumora startup run` starts the programs of the
login once more. The session does that by itself.

## Programs that belong together

```sh
plumora sets                                    # those that you have, with their programs
plumora sets keep Work firefox org.gnome.Geary  # makes one, or changes the one with this name
plumora sets open Work                          # opens all of its programs
plumora sets forget Work                        # forgets it. The programs stay
```

The overview (Super+Tab) makes one of the windows of a workspace, and opens it again. The search of the start menu finds it by
its name. Both leave out a program that has a window there already. `plumora --json sets` has an object in each line, with
`name` and `programs`.

## Notifications

```sh
plumora notice "Ready" "The film is cut"    # shows one, such as at the end of a long script
plumora notices                             # those that nobody has closed yet, the newest first
plumora notices clear                       # closes them all
plumora setting notices.quiet on            # nobody disturbs you
```

They are kept until you close them or log out, and never written to the disk. `plumora --json notices` has an object in each
line, with `program`, `name`, `title`, `text`, `time` in seconds since 1970, and `urgent`.

## What you have copied

```sh
plumora clips           # the last things that you have copied, each with a number
plumora clips 12        # takes that one again, to paste it
plumora clips clear     # forgets them all
plumora setting clipboard.most 0    # keeps nothing from now on
```

Texts and pictures are kept in the memory of the computer until you log out, and never written to the disk. The last one can
be pasted even after its program has ended. Of a password from a program that says that it is one, only that there was one is
kept. `plumora --json clips` has an object in each line, with `number`, `time`, and `text` and `letters`, `size` and `file`, or
`secret`.

## Pictures of the screen

```sh
plumora shot                      # choose a part, a window or a whole screen, and draw on it. As Print does
plumora shot screen               # the whole screen that is used
plumora shot window --copy        # the window that is used, only to paste it
plumora shot screen --save a.png  # only this file, which must not be there yet
plumora shot --after 5            # in 5 seconds, and 60 at most
plumora shot --pointer            # with the pointer in it
plumora color                     # copies the color of a point, such as #6A5ACD
```

`screen` and `window` ask for a yes, with the name of whoever wants the picture, because any program could run this command.
The keys need none.

It says the file that it made. In the picture, drag for a part and pull its edges, or move them by a pixel with the arrow
keys. The keys 1 to 8 are the tools, Ctrl+Z takes the last one back, Enter saves, Ctrl+C only copies, and Escape leaves. What
is hidden is made of large squares of the picture before it is saved. Nothing takes a picture while the screens are locked, and
a notice always says that there is one. Where the pictures go is in [the settings](settings.md).

## What runs

```sh
plumora tasks    # opens the task manager, as Ctrl+Shift+Esc does
plumora busy     # lists the programs that run, the busiest first
```

All processes of a program count together, and so do those of the desktop and those of the system. `plumora --json busy` has
an object in each line, with `name`, `id`, `processor` in percent of the whole computer, `memory`, `read` and `written` in
bytes, and `processes`.

## Old files

```sh
plumora setting clean.trash 30        # what is in the trash for more than 30 days is old
plumora setting clean.downloads 90    # and so are downloads that nobody has touched for 90 days
plumora setting clean.kept 60         # and what programs keep to be faster
plumora clean                         # shows what is old now, the largest first
plumora clean now                     # takes it away
```

Nothing is ever old until you choose it. Then it goes by itself, an hour after the login or after your choice at the
earliest. Downloads always go into the trash first, and stay there for as long as everything else. `plumora --json clean` has
an object in each line, with `kind`, `path` and `size` in bytes.

## Timers

```sh
plumora timer "10 min"         # tells you when the time is up, also while you do not want to be disturbed
plumora timer 1:30 Tea         # a minute and a half, and what it is for
plumora timers                 # those that run, each with a number and what is left
plumora timer stop 3           # ends this one before
plumora timers clear           # ends them all
```

In the start menu `timer 10 min` does the same, and `timer` alone shows those that run. They go on while the computer sleeps,
and end when you log out. `plumora --json timers` has an object in each line, with `number`, `name`, `end` in seconds since
1970, and `left`.

## Alarms

```sh
plumora alarm 7:30                        # rings once, the next time that it is half past seven
plumora alarm 7:30 mon tue wed Work       # on these days, and what it is for
plumora alarms                            # all of them, each with a number
plumora alarm later                       # the one that rings is silent for some minutes
plumora alarm stop                        # ends it
plumora alarm forget 2                    # takes this one out of the list
```

In the start menu `alarm 7:30`, `alarm 7:30 pm Tea` and `wake me at 6` make one that rings once. All of them stand on the page
"Date and time" of the settings, with their days and sounds. An alarm rings for five minutes, and its notification stays until
somebody stops it, also on the locked screen. It does not wake up a computer that sleeps or is off: then Plumora says once that
you have missed it. It is as loud as the computer is.

`plumora --json alarms` has an object in each line, with `number`, `time`, `days`, `date` for one that rings once, `sound`,
`name` and `on`.

## Calendar

```sh
plumora calendar                    # what is planned in the next days
plumora calendar open meeting.ics   # puts the events of this file into the calendar
```

The calendar of the control panel shows them, and there you can add, change and delete events. Each one is a file in
`~/.local/share/plumora/calendars`, in a folder for its calendar: iCalendar, as other programs read and write it. What Plumora
does not know in such a file stays as it is, and only you can open the folder. A server, such as CalDAV, is not asked. `plumora --json calendar` has an object in
each line, with `title`, `place`, `from`, `until`, `whole`, `repeats`, `reminder` in minutes, `calendar` and `file`.

## Leaving

```sh
plumora leave               # asks how: the panel behind the power button of the start menu
plumora leave off           # begins with it at once
plumora leave log-out       # also lock, restart, sleep and hibernate
plumora leave sleep --on-battery    # only if the battery is used, for when nobody is there
plumora leave sleep --plugged-in    # only if it is not
plumora lock                # locks the screens, and comes back when they are
```

Before you are logged out, and before the computer goes off or starts anew, all windows are asked to close. What stays open,
mostly because it asks whether to save something, is named, and nothing happens until you say so. A program that asks the
computer to wait, such as one that installs updates, is named with its reason.

Sleeping, starting anew and switching off are done by logind or elogind. Without them, and where the computer cannot do it, the
panel does not offer them. You can always log out.

### Locked screens

Nobody sees or uses your windows until your password is right, or whatever else PAM asks for, such as a finger. The screens lock
when you press Super+L, before the computer sleeps, when nobody has used it for a while, and when logind or elogind says so
(`loginctl lock-session`). They only open here: `loginctl unlock-session` does nothing. Should the program that asks for the
password break, the screens are black for a moment, and stay locked until it is back.

It asks PAM as `plumora-lock`, if there is such a file in `/etc/pam.d`, and else as `login` or the usual one of your
distribution. On a computer without PAM nothing is locked, because nobody could open it again, and the command says so.

### The desktop anew

`plumora restart` starts the desktop itself anew: the bar, the start menu, the background, the title bars and the service behind
them. The window manager goes on, so your programs, their windows and the workspaces stay as they are.

## The control panel and music

```sh
plumora panel     # opens the panel at the end of the bar, or closes it
plumora play      # goes on with the music or the film, or stops it for a while
plumora pause     # stops it for a while
plumora next      # what is played after it
plumora back      # what was played before it
```

Super+A does the first one, and the keys for music on the keyboard do the others, also while the screen is locked. They reach
the program that plays, or that played last. It has to speak MPRIS, as most players and browsers do.

## Staying awake

```sh
plumora awake        # the computer does not lock, darken or sleep by itself, or does it again
plumora awake on     # only does this one of both
plumora awake off
```

A cup on the bar shows that it is on, and the control panel has a button for it. The lid and the keys do what they always do.

## Microphones

```sh
plumora microphone        # turns all of them off, or on again
plumora microphone on     # only does this one of both
plumora microphone off
```

The key for the microphone on many laptops does the first one, behind the locked screens too. The page "Shortcuts" has it for
other keys as well, and "Hold it to talk": the microphones hear as long as you hold that key. While all of them are off the bar
has a sign for it.

## Reading aloud

```sh
plumora reader            # reads the screen aloud, or stops that
plumora reader on         # only does this one of both
plumora reader off
```

Super+Ctrl+Enter does the first one, behind the locked screens too. It needs Orca, see
[the settings](settings.md#reading-aloud).

## Fingers

```sh
plumora keyboard          # opens the keyboard on the screen, or closes it
plumora keyboard on       # only does this one of both
plumora keyboard off
plumora tablet on         # larger buttons, and a keyboard that comes by itself
plumora tablet off
plumora tablet auto       # so as long as there is no real keyboard
```

See [the settings](settings.md#fingers) for how the keyboard is used.

## For scripts

`--json` in front of a command shows the same for a program:

```sh
plumora --json setting look.dark    # true or false
plumora --json setting              # an object with all of them
```

`plumora events` runs until you stop it, and writes a line for each setting that changes:

```sh
plumora events | while read -r line; do echo "$line"; done
```

```json
{"event":"setting","name":"look.dark","value":true}
```

### Asking somebody

`plumora page` opens a window for a script. It says at its foot which program asks.

```sh
plumora page tell "The film is cut" "It is in your videos."
plumora page ask "Delete the old pictures?" "They are gone then." --yes Delete --no Keep && rm -r old
name=$(plumora page write "What is it called?" --start "Holiday")
key=$(plumora page secret "The key of the archive")
size=$(plumora page choose "How large?" small medium large)
ls *.mp4 | plumora page choose --many "Which films?"      # what it reads, line by line, if nothing is named
for n in $(seq 0 10 100); do echo "$n"; echo "Part $n"; sleep 1; done | plumora page wait "Cutting the film"
```

What was written or chosen comes out as it is, one line for each. It ends with 1 if somebody did not want to, and then nothing
comes out. `wait` closes by itself when its input ends; a line with a number is how far it is, and any other says what is done
now. A word that begins with `--` stands behind a `--`.

The command ends with 0 when all went well, with 1 when something failed, and with 2 when it was not asked properly.

## When something is slow

`plumora trace` looks for five seconds how long the desktop takes to draw, or for as many seconds as you say. Move something in
that time: a desktop that rests draws nothing.

```sh
plumora trace 10
```

It has a line for each part that was drawn: how many pictures there were, how many were late for a screen with 60 pictures in a
second, and how long the usual and the slowest one took. The last line says what the slowest one lost its time with:

- `waited`: the same program drew something else first.
- `laid`: deciding what is where.
- `drawn`: everything else, such as handing it to the graphics card.

`plumora --json trace` writes a line for each picture as it is drawn, with the times in microseconds. Its `seen` is how long it
then took until the window manager asked for the next picture. Nothing is measured while nobody asks.
