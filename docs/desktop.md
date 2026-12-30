# The desktop

Last updated: 2026-12-30. What the desktop can do, what every page of the settings holds, and all keys.
The programs that belong to the system, such as backups and trying a program out, are in [The tools](https://github.com/thirawat27/undora-os/blob/main/docs/tools.md).

- [The parts of the desktop](#the-parts-of-the-desktop): [The bar](#the-bar), [The start menu](#the-start-menu), [The panel](#the-panel), [Messages](#messages), [Appointments](#appointments), [Networks](#networks)
- [On the desktop](#on-the-desktop): [Icons, the wallpaper and the clock](#icons-the-wallpaper-and-the-clock), [Things on the desktop](#things-on-the-desktop)
- [Windows and workspaces](#windows-and-workspaces)
- [Several screens](#several-screens)
- [The lock screen](#the-lock-screen)
- [Before the session ends](#before-the-session-ends)
- [Help](#help): [With a screen reader](#with-a-screen-reader), [Help with keys, pointer and sounds](#help-with-keys-pointer-and-sounds), [Without a keyboard](#without-a-keyboard)
- [Extensions](#extensions)
- [Phones and other devices](#phones-and-other-devices)
- [What is plugged in](#what-is-plugged-in)
- [Memory, processor and battery](#memory-processor-and-battery)
- [The settings, page by page](#the-settings-page-by-page)
- [All keys](#all-keys)
- [The programs that come with it](#the-programs-that-come-with-it)
- [Languages](#languages)
- [Questions from a script](#questions-from-a-script)

## The parts of the desktop

### The bar

**The bar** floats at the bottom at first, and moves to the edge when a window fills the screen.

- It holds the start menu, the overview, the programs that are kept there and the open ones with their names.
- Rest the pointer on a program to see its windows as they look now. Press the wheel on it for another window, and
  right-click it to keep it on the bar, open one more window or close it.
- Drag a program along the bar to another place, or move it with its menu or, after Super+B, with Ctrl+arrow keys. Those
  that are kept there stay in that order, the others until you log out. Escape, or letting go beside the bar, puts it back.
- On the right are the network (how strong it is, a cable, a VPN, or that there is no internet), the volume, the battery
  of a laptop and the time. The wheel changes the volume on the speaker, and the workspace on the rest of the bar.
- Beside them are the signs of programs that run in the background, such as a chat. A click opens the program, a
  right click its menu, and the wheel and its button do what the program has for them. When there are many, the others
  are behind the small arrow; one that calls for attention comes out. Super+Shift+B lists all of them for the keyboard.
  Old programs for X11 that only know the way before this one have no sign.
- A program that starts hops once on the bar and then breathes until its window comes. With calm movements it only
  breathes, and with lively ones it hops all the time.
- An orange sign appears while a program uses the microphone or the camera. The panel says which one.
- Right-click a free place of the bar and choose "Arrange the bar" to put it at another edge, also at the left or the
  right, to make it smaller or larger, and to move, add or remove its parts. "As on the first day" brings the usual one
  back, and so does `plumora usual`, together with the rest of the look.
- It can hide while it is not used, or only below a window. It comes back when the pointer touches its edge, and with the
  Super key.
- Every edge can have a bar of its own. In a script: `plumora setting more-bars "top size=44 parts=start//clock; left"`.
- A small bar above or below has one line. Without programs on it, it also says what the workspaces are, which window is
  in front, the next appointment of the day, the name of the network and how loud it is, as there is room.
- Each workspace is a small screen with its number, and with its name if you have given it one.

### The start menu

**The start menu** opens with the Super key. It has your favorites, all programs, the categories, your folders with the
bookmarks of the file manager, and the files that you used last. Drag a favorite to another place, or move it with
Ctrl+arrow keys. The arrow keys go everywhere, also to the left into the list of the parts.

Right-click a program, or press the menu key or Shift+F10, for what it can do itself and to start it on the other graphics
card (needs `switcheroo-control`), to keep it among the favorites, on the bar or on the desktop, to open it at login, and
to change its name, icon, command and category or hide it. That writes a file of your own into
`~/.local/share/applications`, and "Undo all changes" takes it back. "Remove this app" opens it in GNOME Software or
Discover. The size of the menu, its icons and what it shows are in Settings under Bar. Without "Remember recent files" in
the settings under Privacy the list of files is empty, and stays so.

Typing searches. The best comes first:

| Type | What you get |
|---|---|
| `fire` | Programs whose names match |
| `dark`, `wallpaper` | The page of the settings that has it |
| The title of a window, such as `inbox` | That open window |
| `record`, `night`, `restart` | An action. Those that end the session only open the row with the buttons for it |
| `report` | Files in your home folder, folders and bookmarks, by name; hidden ones are left out |
| `12*3`, `5 km in mi`, `2 ไร่` | The result. Enter copies it |
| `25m`, `1h 30m` | A timer, and "Focus", which also holds messages back |
| `htop -t` | That command. Ctrl+Enter runs it in a terminal |
| `gimp`, if it is not installed | On Undora OS, a way to try it before you install it |

**Alt+F2** runs a command. Tab completes programs and paths, the arrow keys bring back earlier commands, and Ctrl+Enter runs
it in a terminal. A folder, a file or an address opens. No shell reads the line, so that `|` and `$` mean nothing.

### The panel

**The panel** opens with Super+A or a click on the time. It has the network, Bluetooth, dark mode, night light,
the energy mode, volume and brightness, what a program plays, the calendar, the messages, the languages, the health of
the computer on Undora OS, and the way to screenshots, screen recording and copying text. What plays has its cover, a line to drag, shuffle and repeat, and a sign for each other player. The wheel moves the song by
five seconds. On a low screen a click on the title shows and hides this. A cover from the internet is not fetched.
While something prints, the panel also lists the jobs with what the printer needs, and a button that cancels each of them.

### Messages

**Messages** of programs come in a corner, with their pictures, all their buttons and a line for an answer. They stay
while the pointer is on them, and never take the keyboard by themselves. Super+N goes to them, and without one to the
list in the panel: there they stand together for each program until you remove them or log out, but never on the disk.
The number on the icon of a program says how many are new; programs can also show there how far something is.

### Appointments

**Appointments** are the points below the days of the calendar. A click on a day lists them and adds your own. They come from
files that end in `.ics` in `~/.local/share/calendars`, and from addresses that you add under "Appointments" in the settings.
A click on one that takes place once, and to which nobody else is invited, changes its title and its time.

**A calendar server**, such as Nextcloud, is set up on the same page with its address, your name there and a password; an app
password is better than the one of the account. Your appointments there can then be changed here too, and "New ones go to"
says where new ones are written. If somebody else has changed the same one in the meantime, you choose which stays. What could
not be sent stays in the form. Nothing is ever deleted on the server from here. The password is kept in your keyring, so this
needs one, such as `gnome-keyring` or KWallet. Accounts of Google need another login and do not work yet.

Only addresses with HTTPS are read, once an hour, but not while saving energy or on a metered network. A message reminds
you some minutes before, and of what takes a whole day in the morning.

### Networks

**Networks** open with a click on the network in the panel, and stand on the page Connections of the settings too. Choose
one, type its password and connect; saved ones come first. There are also hidden networks, cables, VPN, mobile data and
a hotspot. If a network wants a login on a web page, a button opens that page. Networks of a company or a school, and all
other details, are set up in `nm-connection-editor`. This needs NetworkManager.

### This computer from afar

**"Use this computer from another one"** is a page under "Connections". When it is on, another computer in the same network sees and uses this desktop with a
program for VNC that knows encryption with RSA-AES or TLS, such as TigerVNC. The page shows the address, the name and a password
that Plumora has made; "New password" makes another one, and the old one no longer works.

- It is off at first, and never on without encryption and a password.
- A sign on the bar shows that somebody is connected, and a click on it leads to the page. If Plumora can no longer see who is
  connected, it ends that.
- The lock screen stays locked for them too, until somebody types the password of the account.
- The first time, the other program asks whether the key or the certificate is the right one, because Plumora has made both itself.
  Say yes only in a network that you trust; after that it warns if another computer answers in the place of this one.
- Do not open the port 5900 to the internet. For use from outside, a VPN is the way.

This needs `wayvnc` and `openssl`.

## On the desktop

### Icons, the wallpaper and the clock

**The desktop itself** has icons, a large clock, and a wallpaper: the wings of a phoenix, light or dark, below a sky that
follows the time of day. The names of the icons are white with a dark shadow, for every wallpaper. The icons move with
the pointer, and the arrows, Enter, F2 and Delete work on the chosen ones. A frame around them, Ctrl or Shift chooses several,
Ctrl+C, Ctrl+X and Ctrl+V share them with the file manager, and Ctrl+Z takes back what was done last. Files can be dragged to
programs and from them; Ctrl copies, Shift moves, and Escape leaves everything as it was. The clock has letters and an edge that fit what
is behind them, dark on a bright picture and white on a dark one. It goes when a window covers it, and comes back when the
place is free.

### Things on the desktop

**Things on the desktop** are more clocks for other towns, a photo or a whole folder of them, notes, programs, the
month, what plays, and how busy the computer is. Add them on the page "Things on the desktop" of the settings. Drag them to
their place, and right-click them for their size, to lock them and to remove them. The icons make room for them. Notes
are plain text files in `~/.local/share/plumora/notes`.

## Windows and workspaces

**The overview** opens with Super+Tab. It shows every window as it looks now, the workspaces, the program closed last and
your nests, which are sets of programs that open together.

| What | How |
|---|---|
| Fill half of the screen, all of it, or put a window away | Super with the arrow keys, or drag it to an edge |
| Fill a quarter | Super+Left and then Super+Up, and so on for the other corners |
| Let the windows share the screen by themselves | Super+T changes between freely, in halves, a large one with the others beside it, all in a row, and one at a time |
| Move a window that is arranged | Super with the arrow keys, or drag it onto another one |
| Change how much space each one gets | Drag the edge of a window |
| Leave one window out of it | Super+F |
| Go to the window beside | Super+Alt with the arrow keys |
| Change the workspace | Super+1 to 9, Ctrl+Super+Left or Right, a swipe with three fingers, or drag a window to the side if the settings allow it. A swipe up opens the overview |
| Take the window to a workspace | Super+Shift+1 to 9 |
| Put a window aside and call it from any workspace | Super+Alt+S puts it there, Super+S shows and hides it |
| Bring back what was closed last | Super+Z |

The settings change the gap between windows, a frame in the accent color, how solid the windows without the focus are,
the number of workspaces and the movement.

**The menu of a window** opens with a right click on its title or with Alt+Space: always on top, on all workspaces, to
another workspace or screen, roll up, move, change the size, fill, put away and close. What is in effect has a mark.

**The title bar** can have more buttons, in any order and on both sides. A double click, a middle click, a right click and
the wheel on it do what you choose.

**A window that wants you** has an orange mark on the bar. In the settings you can keep programs from coming to the front by
themselves; while you type, a new window then waits behind yours with this mark.

**Workspaces** have names if you like. The overview names the one you are on, removes it, and adds another one. The windows
of a workspace that is removed come to the one before it.

**Corners and gestures:** each corner of the screen can open all windows, the start menu or a program, show the desktop or
lock, at once or after a moment. The corners rest while a program fills the screen. The same can be chosen for swipes with
three, four or five fingers on the touchpad, for pinching and for fingers that rest on it, and for a swipe from an edge of a
touchscreen. A swipe to the next workspace follows the fingers.

**Faster pictures in games:** when it is turned on, a game that fills the screen no longer waits for it. It reacts faster,
and the picture can tear.

**The apps of the last time:** when it is turned on, the programs that were open when you logged out open again at the next
login. Their windows come back to their place, size and workspace; two windows of one program can be swapped. What was not
saved is not kept.

The bar and the panels are like frosted glass, through which the wallpaper shines. That is computed once for each
wallpaper and not again for every picture, so it costs almost nothing. Windows behind a panel are therefore not seen
through it. There are no tabs that group windows.

## Several screens

**Every screen is a desktop of its own**, with its own workspaces, bar and overview. One mouse and one keyboard work on
all of them: what you press acts on the screen with the pointer, and the others stay as they are.

| What | Key |
|---|---|
| Go to the next screen, where the pointer returns to its last place | Super+\` |
| Send a window to the next screen | Super+O |
| Swap what two screens show | Super+Shift+O |
| Make the screen with the pointer a stage, or end that | Super+P |
| Hold the picture of the stage, or let it go on | Super+Shift+P |

- **A stage** is a screen that others look at, such as a projector. The bar, the icons and the clock leave it, and
  messages and menus open on your own screen. While its picture is held, you can prepare the next window without anyone
  seeing it. A sign on your own bar shows both, and a click on it ends them.
- **Unplug a screen** and its windows go to another one. Plug it in again and they return to their workspace.
- **The bars** are the same on every screen, only on the main one, or different on each: choose that under "Arrange the
  bar". A screen that comes back has its bars again, and one bar always stays.
- "Display" in the settings changes the resolution, the scale, the rotation and the order of the screens, turns one off,
  or shows the same on both. A new resolution goes back by itself after 15 seconds unless you keep it.
- **A screen with fine dots**, such as one with 4K on a laptop, gets larger texts by itself, from its size and its
  resolution. What you choose under "Scale" stays.
- **A color profile** (ICC) makes the colors of a screen right, if somebody has measured it. "Display" lists the profiles that are
  in `~/.local/share/icc`, `~/.local/share/color/icc`, `/usr/share/color/icc`, `/usr/local/share/color/icc` and
  `/var/lib/color/icc`. It needs a graphics card with Vulkan, and does not work together with HDR.
- For the same workspace on all screens, turn off "Each screen has its own workspaces".

## The lock screen

Super+L locks the screen, and so do the start menu, a pause that you choose under "Power", and sleep. It looks like the login of Undora OS:
the wallpaper, blurred, the clock, your picture, the field for the password, the layout of the keys, the battery, what
plays, and which programs have sent messages meanwhile. Their text stays hidden unless you allow it for a program under "Notifications". Volume,
brightness and the keys for music work; no other shortcut does. What would open a panel waits or is refused until the
screen is open again.

- **A note for others**, such as "Back at three", and what else is shown, are on the page "Lock screen" of the settings.
- **A clock or pictures of a folder** can come first when nobody uses the computer. For the first seconds, five unless you
  choose others, any key brings the desktop back; after that it asks for the password. `Super+L` asks at once.
- A finger or a card works where PAM is set up for it, and the password always works beside it.
- **A screen reader reads the lock, too**, if it was on before: every button, a wrong password and Caps Lock, but nothing of
  what you type. Its own shortcuts rest until the screen is open, and no program can press anything there through it.
- `plumora setting old-lock yes` brings back gtklock, the lock from before. It also comes by itself if ours cannot start.
  Any program of the same person can end gtklock, and then the screen is open. Ours stays locked when that happens.
- What it protects against, and how, is in [its design](superpowers/specs/2026-12-28-lock-screen-design.md).

## Before the session ends

**Before the session ends** there are ten seconds to think again; "Power" in the settings changes that, and 0 ends it at
once. Then the programs are asked to close. One that still has something to save, and one that must not be interrupted,
is named: stay, or end anyway. The same question offers to restart into the firmware or another system, and to let
somebody else log in beside you, where the computer can do that. Right-click the button to be asked without a countdown.

## Help

### With a screen reader

**Orca reads the desktop aloud**: the bar, the menus, the settings, questions and messages. Super+Alt+R starts
and ends it, and so does "Screen reader" under "Accessibility". When it is on, it starts with every
session. Plumora recommends the package `orca`; without it, the switch offers to install it.
The login of Undora OS is read too, with the same key; that of another distribution is its own, such as GDM or SDDM.

- **Everything is reached with the keyboard.** Super+B goes to the bar and back, Tab and the arrow keys go from part to
  part, Enter or Space presses, the menu key or Shift+F10 shows what a part offers, and Escape closes.
- **Only Orca hears what you type** into other programs, and only while the switch is on: no program that merely asks, none
  in a closed room, and nobody while the screen is locked.

### Help with keys, pointer and sounds

All of this is under "Accessibility" in the settings, off at first, and works in every program:

- **Sticky keys**: Shift, Ctrl, Alt and the Windows key count for the next key after one press, and stay after two. The
  third press, or two keys at once, lets them go. A sign at the top of the screen shows what is held. Shift five times
  asks whether to turn this on, and on the lock screen and at the login of Undora OS does so at once.
- **Slow keys and repeated presses**: a key counts only after a time, or not a second time too soon.
- **The number pad moves the pointer** while Num Lock is off. 5 clicks, + clicks twice, 0 holds and . lets go. / * and -
  choose the button.
- **A pointer that rests clicks**, with a ring that shows how long it takes. A small panel says whether the next one is a
  click, a double or right click, or a drag. Holding the left button can be a right click.
- **A flash instead of a sound**, of the title of the window or the whole screen, for the bell of a program and for
  notifications.
- **A magnifier** around the pointer or of the whole screen, which can go where you type if an input method such as
  fcitx tells where that is.
- **Ctrl alone** shows rings around the pointer.

### Without a keyboard

**The keyboard on the screen** has the letters of all layouts that you have chosen, and a key that changes between them.
Shift counts for one letter, and after a second tap until the third. The windows make room for it. It opens with
Ctrl+Super+O or under "Accessibility" in the settings, and on a computer with a touchscreen also from the bar. The
lock screen has it at the end of the field for the password. So has the login of Undora OS, with a button for more contrast.

## Extensions

**Extensions** add more to the bar, the panel, the search, the menu of files and the desktop. They are programs of
others that run in a closed room, with only what you allowed. The weather, breaks and the time elsewhere come with
Plumora and are off at first. [How to write one](extensions.md)

## Phones and other devices

- **Send to a phone:** right-click a file and scan the QR code. It needs no app ([how](https://github.com/thirawat27/undora-os/blob/main/docs/tools.md)).
- **Connect my devices** in the settings turns on KDE Connect: pair a phone with its app, send files both ways, see its
  messages and make it ring. Off at first, because it waits for connections from your network. Using the phone as a mouse
  is not expected to work here.
- **What needs a program of its own**, such as Bluetooth and printers, is offered to be installed when you open its row in the settings.
- **Printers and scanners** in the same network are found by themselves.
- **Two graphics cards:** right-click a program on the bar to start it with the fast one, or use `plumora fast <program>`.
- A page for a touchpad, a pen or Thunderbolt, and everything else about a device, is only there where the device is.

## What is plugged in

A message asks what to do with a new USB drive, card, disc, camera or phone, unless "Storage" says something else. Nothing
is opened while the screen is locked. The panel (Super+A) lists what is plugged in: a click opens it, and the button at its
end ejects it. Wait for "You can take it out now". If a program still uses it, the message names the program.

## Memory, processor and battery

- **Share resources by itself:** the program in front gets the processor first, and hidden ones step back and give memory
  back when it runs short. A low battery saves energy. It covers the programs started from the desktop.
- Half of the memory can hold compressed data, and if a program fills all of it, only that program is closed.
- The energy mode is saving, balanced or fast, where the computer has them.
- **Stay awake**, behind "Power" in the panel, keeps the screen on for 30 minutes, one or two hours, or until you turn it
  off; a cup on the bar says so. Below it are the programs that ask for the same, such as a film, each with a switch to
  refuse it. A program in a closed room can keep the screen on only for three hours after you have touched the computer.
- With the cable and with the battery the screen dims, goes dark and locks, and the computer sleeps, after times of their
  own. It always dims 15 seconds before: move the pointer to go on.
- At 10 % the battery warns, and at 3 % the computer sleeps, hibernates or shuts down, as you choose. You have
  30 seconds to plug it in before that. A UPS counts as a battery. Mouse, keyboard, headset and phone say when theirs is low.
- Hibernating is offered where the system can do it.
- "Resources" under "Storage" in the settings shows which programs hold the most memory.

## The settings, page by page

Super+I opens them, and the field at the top searches in all pages. Each page begins with what most people come for;
"More options" at its end shows the rest, and a search shows everything at once. Shortcuts are reached from
"Keyboard", phones from "Connections", resources from "Storage", things from "Desktop", and the lock screen from
"Privacy", so that the list at the side stays short. What works on the whole computer, such as AI programs, guests and the
firewall, is there [only on Undora OS](plumora.md#how-the-desktop-knows-that-the-system-is-there).

| Page | What it changes |
|---|---|
| Personalize | Light or dark, dark by itself in the evening, any accent color or the one that stands out in the wallpaper, the fonts of the interface, the titles, documents and code, how letters are smoothed, icons and looks for programs from others, how round the corners are, how solid the panels are and whether they look like frosted glass, the kind and the speed of movements, the look as a file, and the way back to the usual look |
| Desktop | The sky that follows the time of day, one of six other wallpapers, an own picture, one color or two that flow into each other; another picture on each screen, or one across all; how the picture fits, how dark it is, the next or any other one of its folder after some time, and one for the evening; the icons, their size, their order, their screen and which places they show, or those of Xfce instead; the clock and its outline |
| Things on the desktop | What stands on the desktop, its size, its screen and whether it is locked |
| Bar | A picture of the desktop with its bars as they are now. Their edge, their size and their parts, bars at other edges and on other screens, the apps at the start or in the middle, hidden while it is not used or below a window, how solid it is, and whether it shows the names of windows, seconds, the date and in which form, the battery in percent, and only the windows of this workspace. The signs of programs in the background, and which of them stand on the bar or behind the arrow. The size of the start menu, its icons and its parts |
| Multitasking | How windows arrange themselves, faster pictures in games, the gap, where a new window opens, a half at the edge of the screen, the keyboard that follows the pointer, shadows, windows without the focus, the frame, whether a program can come to the front by itself, and what Alt+Tab shows: pictures, icons or a list, of which workspaces and screens, and after what time |
| Title bars | The buttons, their order and side, what the clicks and the wheel do, the key for moving a window that is taken anywhere, and how wide the edge for changing its size is |
| Workspaces | How many and their names, whether the first one comes after the last, windows of this workspace only on the bar, dragging a window to the next one, and whether each screen has its own |
| Corners and gestures | What the corners of the screen, fingers on the touchpad and the edges of a touchscreen do |
| Notifications | "Do not disturb", also from one time to another, while others see the screen and while a program fills it; how long a message stays and in which corner; the numbers on the bar; and for each program that has sent something: whether it may, only in the list, its sound, its text on the lock screen, and whether it comes through "Do not disturb". The way back to `mako` |
| Accessibility | The screen reader, the size of text and pointer, a magnifier (Super+Plus and Super+Minus), a keyboard on the screen, more contrast, animations, and help with keys, pointer and sounds |
| Language | The desktop in 128 languages, and every other language of the computer, on Undora OS all of Debian, for the programs, the dates and the keyboard |
| Display | Resolution, scale, rotation, order, the same picture on both, brightness, night light with its warmth, by itself in the evening, a variable refresh rate, HDR on screens that can show it, a color profile, the screen of a touchscreen, turning with the computer, brightness that follows the light of the room |
| Volume | The volume, also up to 150 %, the balance, where sound plays and through which connector, a test of each speaker, the microphone and how loud it is now, how a device works, such as a headset with or without its microphone, volume and output of each program, and a sound for each event: the usual one, none, or a file |
| Mouse and touchpad | Any color and size for the pointer, or the shape of others, its speed and whether it goes faster when moved quickly, the speed of the wheel, the time of a double click, left hand, both buttons as the middle one, how far something is dragged before it moves, the direction of scrolling, scrolling with a held button |
| Touchpad | Off, also only while there is a mouse; speed, tapping and dragging, scrolling with two fingers or at the edge, how a click is counted, rest while typing |
| Pen and tablet | Which screen and which part of the tablet, left hand, how firm the tip is, both buttons, a pen that moves like a mouse, and a place to try it. How hard the pen is pressed is for the programs; the place to try does not show it |
| Keyboard | The layouts and the keys that change between them, what Caps Lock does, the number keys, and how fast a held key repeats |
| Shortcuts | Every key of the desktop, with a search: press another one, add a second one, take one away, or set them back. Your own open a program, run a command or show a page. A key that is taken says by what, and can be taken over |
| Connections | Network, Bluetooth, printers |
| Thunderbolt | The devices, and which of them may come in once or always |
| Phones and devices | Connect my devices |
| Power | The energy mode, the batteries, also of a mouse or a headset, the light of the keyboard, staying awake, when the screen dims, turns off, locks and sleeps with the cable and with the battery, what happens when that is almost empty, and what the lid and the power button do, and the time to think before the session ends |
| Apps | The programs for the web, mail, files, the terminal and sums. "Files open with" has those for texts, documents, pictures, music, films and code |
| Open at login | What starts by itself, also what other programs have put there: turn it off, let it wait some seconds, start it now, add a program or a command |
| Extensions | What each one shows, what it may do, its settings, and what it costs; install one from a file or a folder, and remove it |
| Storage | How full the disk is, the trash and whether it empties itself after 30 days, what is plugged in, and what happens when a USB drive, a memory card, a disc, a camera or a phone comes: ask, open the folder, start a program or nothing. The tools |
| Resources | Sharing by itself, memory, the largest programs |
| Date and time | Time from the network, time zone, the form of the date on the desktop and on the bar, 12-hour clock, seconds, the first day and the numbers of the weeks, and the way to count years where there are two |
| Appointments | Reminders, calendars from the web, a calendar server and where new ones go, the folder with calendars |
| Use this computer from another one | Whether that is allowed, and the address, the name and the password for it |
| Account | Your picture, also from the camera, and password, a start without a password, other people who use the computer, and the guest login |
| Privacy | The firewall, recent files, the clipboard history, what protects the computer |
| Lock screen | The clock, whether the wallpaper is blurred, a note for others, music, messages and buttons on it, and what comes before it when nobody is there |
| AI programs | Whether AI programs can control the computer, the connection to copy into them, how much they may do by themselves, the steps of a task, what was done last, and the button that stops it |
| Care and tools | The tools, updates and the health of the computer |
| About | The version, the hardware, which graphics card draws the desktop, the name of the computer, the author, and a report to copy for somebody who helps, without names, addresses and serial numbers |

`plumora theme <archive>` adds icons, pointers or looks for programs from a tar or zip file, for you alone, in
`~/.local/share`. `plumora look save <file>` keeps the look with its pictures in one file, and `plumora look take <file>`
takes it over on another computer; themes and fonts are only named in it. `plumora wallpaper <picture> <screen>` is for one
screen. A terminal that is already open keeps its font.

### The date as you like it

The desktop, the lock screen and the login of Undora OS write the date in full, such as "Saturday, 26 December 2026". A narrow screen gets the
short form on the bar. "Date and time" offers eight forms with today's date in each of them, and buttons for the weekday, the month, the
year, their order and what stands between them. A small picture of the desktop shows the result at once.

Another form can be written into `~/.config/plumora/style` as `date=` and `bar-form=`: `d` is a day, `M` a month and `y` a
year, more letters write more, and other words stand between apostrophes. `dddd d MMMM yyyy` is "Saturday 26 December 2026".

## All keys

Super is the key with the Windows logo on most keyboards.

| Key | What it does |
|---|---|
| Super | Start menu |
| Super+A | Panel |
| Super+N | Messages: those that have just come, or the list in the panel |
| Super+Tab | Overview |
| Alt+F2 | Run a command |
| Super+I | Settings |
| Super+E | Files |
| Ctrl+Alt+T, Super+Enter | Terminal |
| Super+L | Lock the screen |
| Super+D | Show the desktop |
| Super+B | To the bar and back |
| Super+Shift+B | Programs in the background |
| Super+V | What was copied, also pictures: type to search, Enter copies it again, and the star keeps it |
| Super+. | Emoji: the arrow keys and Enter type one into the window below |
| Ctrl+Super+O | Keyboard on the screen |
| Super+/ | All of these keys, on the screen |
| Super+Space | The next keyboard layout |
| Super+Backspace | Repair selected text that was typed in the wrong layout |
| Super+Shift+T | Copy text out of a part of the screen |
| Super+Shift+S | Picture of a part of the screen |
| Print | Picture of the whole screen |
| Super+Shift+D | Draw and write on a picture of a part of the screen |
| Super+Shift+C | Copy the color of a point |
| Super+Shift+R | Record a part of the screen; again to stop |
| Super+Z | Bring back the program closed last |
| Alt+Tab, Alt+F4, Alt+Space | Next window, close the window, its menu |
| Super+Left, Right | Left or right half; swaps arranged windows |
| Super+Up, Down | Fill the screen, put the window away; a quarter if the window has a half; swaps arranged windows |
| Super+T, Super+F | How windows are arranged, let one float |
| Super+Alt+arrow keys | Focus on the window beside |
| Super+S, Super+Alt+S | Show what was put aside, put a window aside |
| Super+1 to 9 | Workspace; with Shift the window goes along |
| Ctrl+Super+Left, Right | Workspace before or after |
| Super+\`, Super+O, Super+Shift+O | Next screen, send the window there, swap two screens |
| Super+P, Super+Shift+P | Stage, hold its picture |
| Super+Plus, Super+Minus | Magnifier |
| Super+Alt+R | Screen reader |
| Super+F1 to F6 | The programs that you chose under "Shortcuts" |
| Keys for sound and brightness | Change them, and show how far |
| Keys for the touchpad and for turning the screen | Turn them off and on, and show which |
| Keys for music | Pause and go on, the next one, the one before |

"Shortcuts" in the settings changes them. What you choose there is kept in `~/.config/plumora/shortcuts`, and the desktop
writes it into `~/.config/labwc/rc.xml`. If you would rather write that file yourself, delete its second line: from then on
the settings leave it alone, and an update does not touch it.
Ctrl+Alt+F1 to F12 belong to the computer itself and cannot be used. `plumora settings <page>` opens a page from a script.

## The programs that come with it

Files, archives, Firefox, a text editor, PDF, pictures, music and video, a calculator, a task manager and a terminal, and on
Undora OS also scanning, printing, Bluetooth and the store. All of them come from the distribution and can be removed or
replaced. The store and the package manager bring everything else. On Undora OS, Flathub, non-free programs and Windows
programs can be [turned on](https://github.com/thirawat27/undora-os/blob/main/docs/tools.md).

File Roller opens and makes packed files, such as `.zip` and `.7z`. A `.rar` can be opened but not made, and one with a
password needs `unrar`, which is not free software.

## Languages

Plumora speaks 128 languages. These 14 are its own: Arabic, Chinese, English, French, German, Indonesian, Italian, Japanese, Korean, Portuguese (Brazil), Russian, Spanish,
Thai and Vietnamese.

- **More languages** at the end of the list leads to every other language that is set up on the computer, with its country, which
  `locale -a` shows. The documents of the distribution tell how to add one. On Undora OS these are all of Debian, more than 300
  with their countries; it builds the language, installs the words of Firefox and a dictionary where Debian has them, and sets
  the usual keyboard.
- The desktop changes at once, and programs after the next login. Arabic, Hebrew, Kurdish (Sorani), Pashto, Persian, Sindhi, Urdu, Uyghur
  and Yiddish are mirrored, from right to left.
- Thai uses the Buddhist calendar with weeks that begin on Monday.
- Chinese, Japanese and Korean get their input method when you choose them.
- On Undora OS, text in pictures is read in these 14 languages.
- **114 more were translated**: Afrikaans, Albanian, Amharic, Aragonese, Armenian, Assamese, Asturian, Azerbaijani, Basque,
  Belarusian, Bengali, Bhojpuri, Bosnian, Breton, Bulgarian, Burmese, Cantonese, Catalan, Central Kurdish, Chinese of
  Taiwan, Classical Chinese, Crimean Tatar, Croatian, Czech, Danish, Dutch, Esperanto, Estonian, Faroese, Filipino, Finnish,
  Frisian, Friulian, Galician, Georgian, Greek, Gujarati, Haitian Creole, Hausa, Hebrew, Hindi, Hungarian, Icelandic, Igbo,
  Interlingua, Irish, Kannada, Kazakh, Khmer, Kinyarwanda, Konkani, Kurdish, Kyrgyz, Lao, Latvian, Lingala, Lithuanian, Low
  German, Lower Sorbian, Luxembourgish, Macedonian, Maithili, Malagasy, Malay, Malayalam, Maltese, Maori, Marathi,
  Mongolian, Nepali, Northern Sotho, Norwegian, Norwegian Nynorsk, Occitan, Odia, Oromo, Papiamento, Pashto, Persian,
  Polish, Punjabi, Romanian, Sanskrit, Sardinian, Scottish Gaelic, Serbian, Silesian, Sindhi, Sinhala, Slovak, Slovenian,
  Somali, Southern Sotho, Swahili, Swedish, Tajik, Tamil, Tatar, Telugu, Tigrinya, Tsonga, Tswana, Turkish, Turkmen,
  Ukrainian, Upper Sorbian, Urdu, Uyghur, Uzbek, Welsh, Xhosa, Yiddish, Yoruba and Zulu.
- In every other language of the list the programs, the dates and the keyboard are in that language, and Plumora itself is in English.
  Debian has 209 languages. We have left out those for which no reliable translation could be made.
- **These translations were made by a machine** and no native speaker has read them yet. The rarer a language is, the more
  mistakes there are. If a word is wrong or strange,
  please tell the project, or better it yourself as described below.
- In a terminal of Undora OS, `undora language` lists them, and `sudo undora language add he_IL.UTF-8` adds one.
- **Add a language to Plumora, or better a word:** the translations beyond the 14 are files in the form of gettext, which
  programs such as Poedit open. Copy [the empty file](../crates/undora-words/new-language.po) to
  `/usr/local/share/plumora/words/` under the code of the language, such as `is.po`, translate as much as you like, and log
  in again. Nothing has to be built, and a text without a translation stays English. The texts of the rest of Undora OS, such
  as those about backups, are in [a file of their own](https://github.com/thirawat27/undora-os/blob/main/crates/undora-system/new-language.po); add them at the end of yours.
  Send it to the project, and everybody gets it.
- In a terminal the commands speak English on a Thai Undora OS, because Thai does not fit its cells well.
  `touch ~/.config/undora-thai-terminal` changes that.

## Questions from a script

A script can ask in the look of the desktop. `plumora page` takes the window from its input, one part in each line
with tabs between the words, and prints what was answered. It prints nothing when the window was closed.

```sh
printf '%s\t%s\t%s\t%s\n' title 'Holiday pictures' folder-pictures '' \
    head '' 'Copy them now?' 'There are 214 on the camera.' \
    buttons Copy Later 1 | plumora page | grep -q '^button.yes$' && echo copying
```

| Line | What follows the word |
|---|---|
| `title` | The title, and a picture by the name it has in `assets/icons` |
| `head` | `good`, `care`, `bad` or nothing, a line in bold, and a text |
| `buttons` | The one that says yes, the one that closes, and `1` if Enter may say yes |
| `way` | What a click on a row does: `one` chooses it, `several` ticks it, `doors` answers at once. Without a word the rows only tell how things are |
| `row` | A word for the answer, a picture, a mark as above, a name, a text, a value, how full it is in percent, a heading for the rows that belong together, a button, a file to look into, and what it is now |
| `columns` | Three names. Then the rows that only tell how things are stand in a table: the name, what it is now, and the value it gets |
| `field` | Its name, what stands in it, `1` for a password, and the choices if there are some |
| `more` | One more button: the word for the answer, and what stands on it |
| `time` | The seconds after which it closes, and `1` while something is being done |

`\t`, `\n` and `\\` stand for a tab, a new line and a backslash. A password goes from the desktop to the script and is not
kept.

A script that writes into `~/.config/plumora` calls `plumora read-again` afterwards. Without it the next change in the
settings brings back what was there before.
