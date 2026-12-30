# Changelog

The release on GitHub takes its text from the section with the same version. Before that Plumora was a part of
[Undora OS](https://github.com/thirawat27/undora-os), and its changes are described there.

## 0.4.0

- **What was copied** (Super+V) is a view of the desktop now: with pictures, a search, a star for what is to stay, and a button that
  takes one away. The desktop remembers the last 200 itself, in files that nobody else can read, so that `cliphist` and `fuzzel` are not
  needed any more. The list of before is not taken over; "Clear this list" removes its file too
- **Packages for more distributions:** Debian testing, Ubuntu 26.10, Fedora 45, openSUSE Leap 16.0 and 16.1. For 64-bit ARM there is one for
  each distribution but Arch, and not only for Debian
- A row of the settings whose program is not installed, such as those for Bluetooth and printers, offers to install it. Before, the
  settings closed and only a message came
- Emoji are shown in color also where the font DejaVu Sans is installed, which has gray ones
- The list of pages in the settings rolls to the page that is open. A page for a device that is not there, such as a touchpad, leads
  to the one above it
- `plumora help` and `plumora version`, and a command that does not exist says so
- The command of the installation tells on systems that come as a whole, such as Silverblue and Aeon, that they take no such package
- **Passwords:** an answer on the lock screen goes only to the question that is shown, and what was typed for a hidden question is not
  seen when an open one follows. No other program of the login can read what is typed there
- **Calendars:** one of a server that is too large is shown as far as there is room, and not as empty. Two changes at the same time no
  longer undo each other, and what could not be kept is told. A long answer of a server is read in a moment
- **Files:** an older version is called the same as the file of today only when all of it is. On a disk to which large and small letters
  are one, a file is safe while only these change in its name. A damaged note in the trash can no longer make the desktop delete all that
  is in it, and a picture or a theme from somebody else can neither lead out of its folder nor hold the desktop up
- **Messages** stay complete over a restart, wait while you focus, and a name with a sign such as `<` in it is shown as it is
- **Settings:** two switches one after the other are both turned, a change goes to the screen for which it was made, and an answer that
  comes late no longer moves what the hand is choosing. Only programs that can be kept are offered for a key or a gesture
- Files for other programs go into the folder that you have chosen with `XDG_CONFIG_HOME` or `XDG_DATA_HOME`, not always into `~/.config`
- Enter and the space bar press the button that has the keyboard, in the view of what was copied and in the field for commands too
- All that has a star is shown in the view of what was copied, however much it is, and copying works with a finger
- The desktop gives back the memory of pictures that nobody needs any more
- The search of the menu shows what is there now, also when a window has only got another title or one file has taken the place of another
- The question before you log out becomes smaller with every window in it that closes
- The players are heard again after the bus of the session has failed
- An extension begins again after its update, and a wish for one that has just come is not lost
- Two tunnels (VPN) can be connected at once, and a file goes to no more phones at the same time than is meant
- With workspaces for each screen, a swipe changes the screen on which it began. A projector whose picture stands still goes on when it
  is the only screen that is left. Windows that are closed while the screens are dark need no more memory
- Alovira 0.12, zbus 6.11, nexaccess-unix 0.3.13 and libxkbcommon 1.13.3

## 0.3.0

- **128 languages** instead of 62. The 66 new ones were translated by a machine, like the 48 before them. Every language that is set up
  on the computer can be chosen now, on every distribution and not only on Undora OS
- **HDR** for screens that can show it, under "Display"
- **A color profile** (ICC) for each screen, under "Display"
- **Use from another computer**, under "Connections": encrypted, with a password of its own, off at first, and with a sign on the bar
  while somebody is connected. It needs `wayvnc`
- **A calendar server**, such as Nextcloud: its appointments are read, and new ones and changes are written there. Nothing is deleted on
  it. If somebody else has changed the same one, you choose which stays. The password is kept in the keyring
- A click on an appointment changes it
- **Windows come back to their place**, size and workspace when the apps of the last time open again
- **Package sources** for apt, dnf, zypper and pacman with signed lists, so that new versions come with all other updates. They begin
  with the first release for which the owner has set the key
- The packages of Fedora and openSUSE bring the letters of Ethiopia and Odisha
- labwc 0.20.4 and wlroots 0.20.3. Programs on a workspace that no screen shows can rest, and labwc no longer ends when a screen is
  turned off in the wrong moment
- All libraries are the newest ones

## 0.2.2

- Lock screen: an accent was typed twice into the password when Shift came after it. A password that nobody finished is forgotten
  in the simple look too, and a screensaver that waits for its next picture lets the processor rest
- Two choices right after each other were sometimes only one: at the start, for sounds, extensions and programs, what was still
  waiting gave way to what came later. Now every change is made
- The password of the hotspot stayed in the memory after its panel was closed
- After charging asleep the computer stayed in the mode that saves energy
- An extension that was removed could come back into the list, and one that was removed and installed again at once could lose its
  files
- A look that was taken from a file was only used in parts until the next login
- The terminal showed errors about its colors on Arch and openSUSE, whose foot no longer knows their old name
- Recording the screen failed on Fedora and openSUSE, whose ffmpeg has no x264
- Very deep folders can be removed, and names with quotes can be completed in the field for commands
- The last repeat of an appointment was missing if its end was given in Greenwich time
- The desktop went away when the compositor was too busy to take everything at once
- Whoever has the folder for settings in another place (`XDG_CONFIG_HOME`) sees changes of the desktop folder at once

## 0.2.1

- The start menu and every other panel moved inside of themselves for a moment while they opened: the frame stood still and what is
  in it was laid out anew with every picture. Now a panel comes and goes as one piece
- Panels, messages and things on the desktop fade as they come and go. They stayed solid until their last picture
- The settings, the question before logging out or shutting down, the menus of the right mouse button and the field for the name of
  an icon went empty as soon as they closed, and only then faded away. Now they fade with everything that they show
- `plumora extension on` and `plumora extension remove` right after the files of an extension had come did nothing and said nothing.
  Now they wait until the desktop knows the extension
- The computer could go to sleep although a film played or a file was copied, if that had begun just before while the desktop was busy.
  After the film it then stayed awake. The desktop looks now who needs the computer at the moment when it would sleep
- All libraries are the newest ones. `zbus`, the one for D-Bus, went from version 5 to 6, which has no known fault (RUSTSEC-2026-0724
  was in the one before)
- `nexaccess` speaks to screen readers instead of `accesskit_unix`, which still needs the older `zbus` and three libraries that nobody
  maintains any more. So there is only one `zbus` in the desktop

## 0.2.0

- What opens at the bar, messages, the names of signs and the small pictures of windows no longer jump or flicker when they
  change their size or their place: both come together with the new picture
- The bar no longer goes away for a moment when it moves to another edge
- A program that starts hops once on the bar and then breathes until its window comes. With calm movements it only
  breathes, and with lively ones it hops all the time as before
- On Undora OS the desktop starts in English instead of Thai if no language was chosen. A language chosen by the installer
  or in the settings stays. The Thai keyboard comes with the Thai language, or is chosen under Keyboard

## 0.1.1

- In VMware without 3D the desktop did not start at all, and the screen stayed black. With 3D, programs such as the app store and the
  installer of Undora OS ended as soon as they opened: labwc could not take what they had drawn with that card. The processor draws
  there now, as in other virtual machines without 3D

## 0.1.0

The first release of Plumora with a repository and packages of its own, for Debian 13, Ubuntu 26.04, Arch, Fedora 44 and
openSUSE Tumbleweed. It was tried in virtual machines only, never on a real computer.
One command installs it: `curl -fsSL https://thirawat27.github.io/plumora/install.sh | sh`.
[More about that](https://github.com/thirawat27/plumora/blob/main/docs/installing.md)

**The desktop**
- The bar stands at any edge of the screen, in the size that you like, with the parts that you choose, and hides always or
  only below windows. There can be several, also other ones on each screen. Programs on it are dragged into the order that you want
- A small bar without programs, such as one above, says more in one line: the window in front, the next appointment, the
  network, the sound and the battery. The workspaces are small screens with their numbers and names
- The start menu has favorites that you sort, your folders and bookmarks, the last files, and a menu for every program.
  Alt+F2 runs a command
- Icons on the desktop: choose several, drag them to programs and back, rename them in place. Ctrl+Z takes back what was done last
- Things on the desktop: clocks of other towns, photos, notes, programs, the month, what plays and how busy the computer is
- Programs that run in the background have a sign on the bar with their menu. Super+Shift+B lists them
- Appointments in the calendar, from files, from the web and your own, with a reminder

**Messages**
- All their buttons, pictures, progress and a line for an answer. The panel keeps them together for each program
- Rules for each program, numbers on the bar, and times for "Do not disturb". Super+N goes to them, and `old-messages` in the
  settings brings mako back

**Windows and keys**
- The title bar, the menu of a window, Alt+Tab, the names of the workspaces, the corners of the screen and the gestures do what you choose
- A window that wants you has a mark on the bar
- Every key of the desktop can be changed, and your own start a program, a command or a page

**The lock screen and the end of a session**
- One of its own, in the look of the login: a note for others, music, the number of messages, the keyboard on the screen, and a clock or
  pictures before it. The screen stays shut when the lock crashes, and the lock starts again by itself
- Some seconds to think before the session ends, with the names of the programs that hold it up, and the ways into the
  firmware, into another system and to another person
- `old-lock` in the settings brings gtklock back

**For everybody**
- Orca reads all of the desktop, and starts with Super+Alt+R. Super+B goes to the bar, and every part is reached with the keyboard
- Sticky, slow and repeated keys, a pointer that the number pad moves, clicks by resting or holding, a flash in place of sounds, and a
  magnifier for the whole screen
- 62 languages. 48 of them were translated by a machine and wait for native speakers

**Extensions**
- Programs in a closed room that add to the bar, the panel, the search, the menu of files and the desktop. The weather, breaks and
  the time elsewhere come with it. [How to write one](https://github.com/thirawat27/plumora/blob/main/docs/extensions.md)
- `undora contain` keeps programs away from X11 programs, from the keys in the kernel, and from open files that its words do not name

**Devices**
- Networks in the panel: Wi-Fi, hidden networks, cables, VPN, mobile data, a hotspot and the login page of a hotel
- What plays has a cover, a position, shuffle, repeat and a choice of players
- Sound: up to 150 %, balance, connectors, each program, the level of the microphone, and own sounds for events
- The bar shows when a program uses the microphone or the camera
- Touchpads, pens, touchscreens, Thunderbolt, sensors for turning and light, and the queue of the printer
- Times for the cable and the battery, hibernation, staying awake, and the batteries of mouse, headset, phone and UPS
- What happens when a USB drive, a card, a disc, a camera or a phone is plugged in

**The look**
- A wallpaper of its own, the wings of a phoenix, in a light and a dark look. Its sky goes with the hour
- The names of the icons on the desktop are white with a dark shadow, so that they can be read on every wallpaper
- The wallpaper is soft behind the login and the lock, and the clock there has an edge
- Fonts for each use, icons, pointers and looks from others out of a file, a wallpaper for each screen and for the evening, the speed of
  the movements. A look is one file for another computer
- Questions, passwords, progress and lists are windows of the desktop itself, in all its languages. Zenity shows only what
  chooses a file or a folder
- An error says what can be done about it, and what was typed into a form stays when something in it was wrong
- A report about the computer to copy, how strong a new password is, and a picture of you from the camera

**Packed files**
- File Roller opens and makes them, such as .zip and .7z. A .rar can be opened but not made, and one with a password needs
  `unrar`, which is not free software

**For scripts**
- `plumora page` shows a question, a list or a table in the look of the desktop, and `plumora read-again` takes over settings that
  another program has written

**Try it**
- How windows arrange themselves, on [a web page](https://thirawat27.github.io/plumora/)
- In a browser: `docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora`
