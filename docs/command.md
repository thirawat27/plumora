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
plumora move save my.move           # writes all that you have chosen into one file, for another computer
plumora move show my.move           # shows what it would change here
plumora move open my.move           # changes it. With --commands also the keys that run a command
plumora move back                   # makes it as it was before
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
`privacy`, `time`, `language`, `storage`,
`problems` and `about`.

## Programs

```sh
plumora program firefox     # starts it: the name of its .desktop file
plumora program browser     # the one that you have chosen for this
plumora startup             # the programs that start with the login
```

The desktop starts it, as the start menu would, so that what you have set in a terminal does not count for it. A key for a
program, as the page "Shortcuts" makes it, uses the first one. `plumora startup run` starts the programs of the
login once more. The session does that by itself.

## Programs that belong together

```sh
plumora sets                                    # those that you have, with their programs
plumora sets keep Work firefox org.gnome.Geary  # makes one, or changes the one with this name
plumora sets open Work                          # opens all of its programs
plumora sets forget Work                        # forgets it. The programs stay
plumora sets save Work                          # keeps how everything is now, as a set of work
plumora sets switch Work                        # brings all of that back
plumora sets choose                             # shows them on the screen, to switch to one
```

The overview (Super+Tab) makes one of the windows of a workspace, and opens it again. The search of the start menu finds it by
its name. Both leave out a program that has a window there already. `plumora --json sets` has an object in each line, with
`name` and `programs`.

A set of work also has the workspace of each program, the wallpaper, and whether nothing pops up. Switching to it asks all windows
to close that do not belong to it. If some stay, mostly because something is not saved, the screen names them as at leaving, and
nothing else happens until you go there, stay, or leave them open. None is ever closed against its question. Then the wallpaper and
do not disturb change, the programs without a window start, and each one comes to its workspace, as long as its window is there
within half a minute. A program counts once, with the workspace on the screen where it is, and what it has open in it is its own
matter. Saving takes the place of a set with the same name. The start menu and the overview show these sets as well, a key gets
one with `ask sets Work`, and `ask sets` shows all. In JSON such a set has `work` with `spaces`, `wallpaper` and `quiet`.

## All windows at once

```sh
plumora overview        # shows all windows and workspaces at once, and once more goes back
```

It is what Super+Tab and the second button of the bar do.

## A window that was closed by mistake

```sh
plumora reopen          # opens the window again that was closed last. Once more, and the one before it comes
```

So does Super+Shift+T, a button at the bottom of the overview, and the search of the start menu, which finds the last ten with
the word `closed`. The program starts again and its window goes to the same screen and workspace, and is as large as the screen, in
front of all others or on all workspaces if it was. What was open in it is the matter of the program. Where exactly it stood and
how large it was, the window manager knows alone: it brings that back if `windows.remember` is on, and the program has no other
window. Only the names of the programs are kept, in the memory of the computer, until you log out.

## The shelf

```sh
plumora shelf           # opens the shelf for files, pictures and texts on their way, or closes it
```

So does Super+Shift+S. What it is for stands in [the settings](settings.md#the-shelf).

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

The button "Record" makes a video instead. Once a part is chosen it is "Record this part", and the window that asks about
videos is left out of it: the video begins with that part at once.

## Drawing on the screen

```sh
plumora draw      # draws on the screen that is used. The same again ends it, as Super+Alt+D does
```

Everything below the marks goes on and can be seen, so this is for videos and for showing something to others. No picture
comes of it, but one can be taken meanwhile, with the marks on it.

| Keys | What they do |
| --- | --- |
| 1 to 7 | Pen, marker, line, arrow, box, circle, and a light that leaves only a round part around the pointer bright |
| Shift | Makes a circle round, a box a square, and a line level, upright or between the two |
| Ctrl+Z, Ctrl+Y | Take the last step back, and do it again |
| Delete | Takes all marks away. Ctrl+Z brings them back |
| Ctrl with the arrow keys | Moves the tools. They can also be dragged by their dots |
| Escape | Leaves the mark that is begun, or ends it all |

The hourglass lets each mark go away by itself after five seconds. The arrow of the pointer gives the mouse and the keyboard
back to the programs while the marks stay, and the button that is there then draws again. The tools can also become a small
round button, which is out of the way in a video. When the screens are locked, the marks are gone.

## Videos of the screen

```sh
plumora record                      # choose a screen or a window. The same again ends it, as Super+Alt+R does
plumora record screen               # the whole screen that is used, at once
plumora record window --microphone  # the window that is used, with the microphone in it
plumora record screen --silent      # without any sound
plumora record --save film.mp4      # only this file, which must not be there yet
plumora record --fps 60 --quality 90 --size 50 --kind webm --after 3  # other settings for this one
plumora record stop                 # ends it
```

It says the file when the video has ended. A red sign on the bar shows how long it goes on already, and ends it. The program can
end before that: the video goes on. `screen` and `window` ask for a yes, as with pictures. A right click on the red sign has
"Draw on the screen", so that the marks are in the video.

In the window that asks, "Adjust it yourself" has three styles: "Balanced" is the usual one, with 60 pictures in a second, the
quality 60 and the whole size. "Very sharp" and "Small files" are the others, and the sliders make one of your own. What you
choose stays for the next time, unless you switch that off. Nothing adjusts itself to the computer: on a slow one, choose fewer
pictures in a second.

GStreamer makes the file, as MP4 or WebM, with what it has on this computer: it needs `gst-launch-1.0`, the plugins "base" and
"good" for WebM, and for MP4 also "bad" and one of `x264enc` and `openh264enc`. [The guide](guide.md#what-the-computer-needs)
has the names of the packages. Where the videos go and what is in them is in [the settings](settings.md).

## When others see the screen

A program that wants to show your screen, such as for a call, asks the portal of the desktop, and a window asks you: choose
screens or windows, or say no. A program that wants to use the computer from far away, such as for help, asks in the same way.
It can only see whole screens, and it moves the pointer and writes as somebody who sits here would. It may come with the calls
of the portal or with libei. Both are only open to a program that you have allowed, and only until it is over. If a program can
remember it, "Allow it the next time without asking" leaves the question out from then on.

As long as that goes on, a sign is on the bar, with the name of the program when the pointer rests on it. Its menu has "Show
something else", which changes the picture without beginning anew, and "End it", which ends it at once. Nothing private pops up
meanwhile: [`notices.quiet_shown`](settings.md#all-of-them) says so, and it is the same for a video.

## Screens

```sh
plumora screens                              # what each screen shows now
plumora screens DP-1                         # this one, with all sizes that it has
plumora screens DP-1 size 1920x1080@60       # without the rate the fastest one. `best` is what it was made for
plumora screens DP-1 scale 1.5               # how large everything is, from 1 to 4
plumora screens DP-1 turn left               # left, right, upside-down or usual
plumora screens HDMI-A-1 place right-of DP-1 # or left-of, above or below. The others make room
plumora screens HDMI-A-1 off                 # the last screen that is on stays so
```

It is the same as on the page "Display" of the settings, and is kept in `screens.all`. In a terminal you have 15 seconds to press
Enter, or it goes back: so nobody is left with a screen that shows nothing. In a script it counts at once.

`plumora --json screens` has an object in each line, with `name`, `about`, `on`, `size`, `rate`, `scale`, `turn`, `place` in
points and `sizes`, which are all that it has.

## Files and folders

```sh
plumora files                       # opens your home folder
plumora files ~/Documents /tmp      # opens these, each in a tab
plumora files --select ~/a.txt      # shows a file in its folder
plumora files --properties ~/a.txt  # and what it is
```

Folders open in this program unless you choose another one, on the page "Usual programs" of the settings. What is copied,
moved or put into the trash can be undone with Ctrl+Z. A copy that was cut off, by a crash or an empty battery, can go on
where it was: the next window asks. Old files are never replaced without a question.

| Keys | What they do |
| --- | --- |
| Ctrl+T, Ctrl+W, Ctrl+Tab | A new tab, close it, the next one |
| F3 | Two folders beside each other |
| F2 | Another name; for several files all at once |
| Ctrl+L, Ctrl+F | Type a path, or look for a file in this folder |
| Space | A look at the file without opening it |
| F7 | Shows what is in the chosen file beside the files, as long as the window is wide enough and has one side |
| Ctrl+H | Hidden files |
| Alt+Left, Alt+Right, Alt+Up | Back, on, and to the folder around this one |
| Delete, Shift+Delete | Into the trash, or away for good after a question |

Commands of your own stand in the menu of files. They are kept in `~/.config/plumora/file-commands`, one in each line, such
as `Make smaller = mogrify -resize 50% %F`. `%F` are all chosen files, `%f` is the first one.

### Shortcuts on the desktop

```sh
plumora shortcut                            # a window that puts a program, a file or a web page onto the desktop
plumora shortcut ~/Desktop/Work.desktop     # changes the name, the icon or the goal of this one
```

The menus of the desktop, the start menu and the file manager do the same.

### To and from a phone

```sh
plumora send ~/Pictures/a.jpg       # a window with a code for the camera of the phone
plumora receive                     # the phone chooses files, and they come into your folder for downloads
```

The same stands in the menu of a file as "Send to a phone", and in the menu of the window as "Get files from a phone". The
phone needs no program of its own, only its browser and the same network. The address has a long word that nobody can guess,
and leads to nothing but the files that you chose. It ends when you close the window, soon after the last file, or after ten
minutes.

What is sent is **not encrypted**. Somebody else in the same network could read along, so only use it in your own, not in that
of a café. A firewall on the computer can keep the phone out: the window says which port it would have to let in. That port is
another one each time. Plumora changes nothing about the firewall for it. Folders have to be packed into one file first. A
file of the phone never replaces one that is there, and is only seen once it is whole.

## What runs

```sh
plumora tasks           # opens the task manager, as Ctrl+Shift+Esc does
plumora busy            # lists the programs that run, the busiest first
plumora busy all        # what the programs have needed since the login, added up
plumora busy login      # how long the programs of the login took
plumora busy sensors    # temperatures, fans and watts
```

All processes of a program count together, and so do those of the desktop and those of the system. `plumora --json busy` has
an object in each line, with `name`, `id`, `processor` in percent of the whole computer, `memory`, `read` and `written` in
bytes, and `processes`.

The task manager is simple until somebody asks for more:

- **Computer** has a card for the processor with all its cores, for the memory, and for each disk, network and graphics card.
  What the computer does not tell is not there.
- **Processes** can stand as a tree, each below the one that has started it. A wide window has more columns, and a click with
  the other button on their names chooses them.
- A click with the other button on a program or process opens its menu: everything that is known of it, its priority, its
  processors, a copy of its command line, and to let it pause, go on or end. A double click opens the details.
- The button beside the title says how often the numbers change, from twice a second to every five seconds, or not at all.

The window remembers the tree, the columns and how often it looks in `~/.local/state/plumora/tasks`. Only administrators can
give something a higher priority, unless the system allows it, and often not even the normal one again after a lower one.

| Keys in the task manager | What they do |
| --- | --- |
| Arrows, Page Up, Page Down, Home, End | Through the list |
| Enter | Details |
| `/`, Ctrl+F, F3 | Find something |
| F5 | As a tree, or as a list |
| Left and right, `-` and `+` | Fold and unfold in the tree |
| F9 | Pause or end what is chosen |
| F10 | Its whole menu |
| Delete | End it |
| Ctrl+C | Copy its command line |
| Space | The numbers rest, or change again |

"Processors…" in the task manager says on which processors the chosen program may run, for instance to keep some of them free.
That holds for all of its processes and for those that it starts later, until the program ends, and no file keeps it. Nobody can
choose that for the processes of somebody else.

`busy all` shows how long each program has worked, the most memory that it had at once, and how much it has read from the
disks and written to them. Programs that have ended count as well. The daemon looks once a minute, so that the last minute of a
program that has ended can be missing. It keeps this only in the memory of the computer, and begins anew with each login.

`busy login` shows when the first window of a program was there, and how long the program has worked in the first 30 seconds.
It knows that 30 seconds after the login. A program without a window in the first minute has "no window". The page "Programs at
the login" of the settings shows the same, beside the switch that leaves a program out.

`busy sensors` shows nothing where the computer tells nothing, as a virtual machine. How much the processor needs is told only
to administrators on most systems. With a battery in use, the line "out of the battery" is what the whole computer needs.

## What is wrong

```sh
plumora why             # a slow computer, no internet, no sound, or a battery that empties fast
plumora why network     # only this one: slow, network, sound or battery
```

Each thing that is wrong has a line, and below it what helps. Of the network only the first thing is told that is broken, in
this order: the cable or Wi-Fi, the address, the router, and the server for names. Only if the network says that it has no
internet, this server is asked whether it answers, with a question that names nothing of yours. `plumora --json why` has an
object in each line, with `about`, `name`, `text`, `help`, and the `program` or the `page` of the settings that it is about.
Nothing is changed by it: the page "Problems" in the settings shows the same, with a button that mends it.

## Programs that end by themselves

```sh
plumora crashes             # those that have done so, the newest first, each with a number
plumora crashes 3           # all that is known of this one, to copy it into a report
plumora crashes forget 3    # takes this one out of the list
plumora crashes clear       # forgets them all
plumora setting crashes.tell off    # tells nothing and keeps nothing from now on
```

When a program breaks, a short notice says so, with a button that opens it again. One that does it again and again is told
twice and no more. Nothing is said of a program that somebody has ended, and nothing while you log out.

What is kept is its name, the file that ran, the signal or the number with which it ended, when that was, for how long it ran
and how often it has happened. What the program was given, such as the names of files, and its surroundings are never kept,
because both can be private. If systemd-coredump has kept its memory, the place of that is named. The last 50 are in
`~/.local/state/plumora/crashes`, which only you can read, and none of it is ever sent anywhere.

Plumora sees the end of what it has started itself: from the bar, the start menu, the desktop, a key, a notice, at the login
or with `plumora program`. It does not see that of a program that you start in a terminal, and that of one which was already
open when the part that had started it began anew, as after `plumora restart`. A program that hands itself on to a process
in the background, or that lives on in another that was open before, is not seen either.

`plumora --json crashes` has an object in each line, with `number`, `name`, `id`, `file`, `signal` or `code`, `time` in seconds
since 1970, `times`, `ran` in seconds, `desktop` for a part of the desktop itself, and `record`.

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

## Switches in the start menu

What can be on or off can be said in the start menu, in English or Thai: `dark mode on`, `turn off wifi`, `do not disturb`,
`mute`, `เปิดโหมดมืด` or `ปิดบลูทูธ`. This works for dark mode, do not disturb, Wi-Fi, Bluetooth, airplane mode, night light, stay
awake and the sound. Night light is then on at any hour. If something is not there, the line says why and leads to the settings.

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

In the start menu `alarm 7:30`, `alarm 7:30 pm Tea`, `wake me tomorrow at 6` and `ปลุก 7 โมงครึ่ง` make one that rings once. All
of them stand on the page "Date and time" of the settings, with their days and sounds. An alarm rings for five minutes, and its
notification stays until somebody stops it, also on the locked screen. It does not wake up a computer that sleeps or is off: then
Plumora says once that you have missed it. It is as loud as the computer is.

`plumora --json alarms` has an object in each line, with `number`, `time`, `days`, `date` for one that rings once, `sound`,
`name` and `on`.

## Calendar

```sh
plumora calendar                    # what is planned in the next days
plumora calendar open meeting.ics   # puts the events of this file into the calendar

plumora calendar accounts           # the calendars on servers, and how it goes with them
plumora calendar add emma@icloud.com          # adds those of this account. A window asks for the password
plumora calendar add cloud.example.org emma   # the same, if the server is not found by an email address
plumora calendar remove 1           # takes the calendars of the first account away from here
plumora calendar sync               # looks at once whether a server has something new
```

The calendar of the control panel shows them, and there you can add, change and delete events. Each one is a file in
`~/.local/share/plumora/calendars`, in a folder for its calendar: iCalendar, as other programs read and write it. What Plumora
does not know in such a file stays as it is, and only you can open the folder. `plumora --json calendar` has an object in
each line, with `title`, `place`, `from`, `until`, `whole`, `repeats`, `reminder` in minutes, `calendar` and `file`.

In the start menu a sentence with a time makes an event of an hour, with a reminder ten minutes before it: `meeting tomorrow at
10`, `lunch friday 12:30`, or `ประชุมกับทีมวันศุกร์บ่าย 2`. Above everything else stands what it will be, with its day and time, and
Enter makes it. Without a day it is today, or tomorrow if that time has passed. All of it is understood on this computer.

Calendars on a server with CalDAV, such as Nextcloud, iCloud and Fastmail, have a folder each in the same place, so you can read
and change them without the internet. Every 15 minutes, after each change and when the network is back, Plumora makes both sides
the same. If an event was changed on both, both stay, and nothing is lost. If a calendar
with more than ten events is suddenly empty on one side, they are not deleted on the other one. The connection is always encrypted.

An email address is enough for iCloud, Fastmail, mailbox.org, Posteo, GMX, WEB.DE, Yahoo, AOL and Mail.ru. For any other domain
Plumora asks there, and at names such as `cloud.` and `caldav.` in front of it, whether there is a calendar. The password goes
only to one that says so. Google and Microsoft let nobody in with a password. The password goes into the keyring of the desktop. Where there
is none, it is kept until you leave, and then asked for again. In a script, `plumora calendar add` reads it from the input.
`plumora --json calendar accounts` has an object in each line, with `number` and `account`.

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

A security key (FIDO2 or U2F) opens them, too, once you have added it in the settings on the page with the people: plug it in
and touch it. It needs `pam_u2f` and `pamu2fcfg`. Such a key stands for the password, so do not leave it in the computer. Keys
that are only in `~/.config/Yubico` do not count here, because they may be meant as a second step after the password. For the
login itself, set up `pam_u2f` in PAM as your distribution says it.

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

## Airplane mode

```sh
plumora airplane          # turns Wi-Fi, mobile networks and Bluetooth off, or on again
plumora airplane on       # only does this one of both
plumora airplane off
```

Afterwards only those are on that were on before, also when the computer was off in between. Turning one of them on by hand
ends it. The control panel and the page "Network" have a switch for it.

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

Below it is a line for each screen, as the window manager measures it: how long it takes to put all windows together, how much
time there is for that, and how many of its last 120 pictures were late. While a window fills the screen, such as a game, another line says whether its
pictures go there directly, which is the fastest way, and what is in the way if they do not.

`plumora --json trace` writes a line for each picture as it is drawn, with the times in microseconds. Its `seen` is how long it
then took until the window manager asked for the next picture. Once in a second comes a line for each screen, which has its name as
`screen`. Nothing is measured while nobody asks.
