# Changelog

The release on GitHub takes its text from the section with the same version. Until 0.1 Plumora was a part of
[Undora OS](https://github.com/thirawat27/undora-os), and its changes are described there.

## 0.2.0

- Plumora has a repository and versions of its own. The package, the program, the session and the folders with the
  settings are called `plumora`
- The start menu has favorites that you sort, your folders and bookmarks, the last files, and for every program a menu with
  its properties. Alt+F2 runs a command
- Networks are chosen in the panel and in the settings: Wi-Fi with its password, hidden networks, cables, VPN, mobile
  data, a hotspot and the login page of a hotel. The bar shows when there is no internet
- Icons on the desktop, also without the rest of Undora OS: open, move, rename and throw away with the pointer and the keys
- Several icons at once, copy and paste, and dragging between the desktop, the file manager and other programs. Ctrl+Z takes
  back what was done last, and names are written on the desktop itself. Disks, small pictures and an order of the icons are there too
- A logo of its own, a feather
- Every key of the desktop can be changed in the settings, own ones start a program, a command or a page. What starts at the
  login, the usual programs, and what happens when a USB drive, a card, a disc, a camera or a phone is plugged in have
  their places there too, and the panel lists what is plugged in and ejects it
- Questions, passwords, progress and lists are windows of the desktop itself, in the look of the settings and in all its
  languages. Zenity shows only what chooses a file or a folder, and helps where the desktop does not run
- A lock screen of its own, one with the login: a note for others, music, the number of messages, the keyboard on the screen,
  and a clock or pictures before it. It starts again by itself if it crashes, and the screen stays shut meanwhile
- `plumora page` shows such a window for a script or another program, also with a table of what is now and what will be
- `plumora read-again` takes over what another program has written into the settings of the desktop
- 36 more languages, from Azerbaijani to Uzbek: 62 in all. 48 of them were translated by a machine and wait for native
  speakers
- An error says what can be done about it, such as when there is no internet or the disk is full. What was typed into a
  form stays when something in it was wrong
- The arrow keys go from tool to tool in a window with several of them. A long word on a button is there to its end
- Tools in several groups stand in columns, so that all of them are seen at once. What does not fit dissolves at its edge,
  with a bar beside it, and the keyboard rolls it to its end
- A question that is open when the desktop starts again comes back. Before, the program behind it could wait for ever
- A full disk no longer empties the settings, and files of your own that are not in UTF-8 are left alone
- Things for the desktop: clocks of other towns, photos, notes, programs, the month, what plays and how busy the computer is
- Extensions: programs in a closed room that add to the bar, the panel, the search, the menu of files and the desktop.
  The weather, breaks and the time elsewhere come with it. `docs/extensions.md` says how to write one
- Two pictures of the screen in one second are two files
- The title bar, the menu of a window, Alt+Tab, the workspaces, every corner of the screen, and gestures on the touchpad
  and the touchscreen do what you choose. A window that wants you has a mark on the bar
- What is open fits on the screen again when the screen gets another size
- When the last screen that is on is unplugged, one that was turned off in the settings goes on again
- A change in the settings is kept, also when another page is opened right after it
- `undora contain --net` keeps a program away from the X11 programs too, and does not start it beside them where the
  kernel is older than Linux 6.12
- `undora contain` keeps programs away from the keys that you have in the kernel, and from open files that its words do
  not name
- The question of an AI goes away when somebody has answered it elsewhere
- Every message has an icon, also in the list of those that went by: the one that its program chose, else the logo of the
  program
- Messages of programs are drawn by the desktop itself: with all their buttons, pictures, progress and a line for an answer,
  together for each program in the panel, with a number on the bar, and with rules for each program. "Do not disturb"
  begins and ends by itself if you like. Super+N goes to them, and `old-messages` in the settings brings `mako` back
- Packages for Ubuntu 26.04, Arch, Fedora 44 and openSUSE Tumbleweed, beside Debian 13
- A web page where you can try how windows arrange themselves: https://thirawat27.github.io/plumora/
- A container to try the desktop in a browser: `docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora:main`
- Sound: up to 150 %, balance, connectors, profiles, a test of the speakers, the level of the microphone, volume and output
  of each program, and an own sound for each event. The bar shows when a program uses the microphone or the camera
- What plays has a cover, a position, shuffle, repeat and a choice of players
- Some seconds to think before the session ends, with the names of the programs that hold it up, and the ways into the
  firmware, into another system and to another person
- A report about the computer to copy, how strong a new password is, and a picture of you from the camera
- The driver through which the desktop draws, Vulkan, is installed always. Without it the bar and the menus were missing
- The desktop no longer ends when it draws the icons before the size of the screen is known
- Services that belong to a session, such as the portal through which programs open files, begin and end with it
- Help for those who cannot use a keyboard or a mouse as usual, under "Accessibility": sticky, slow and repeated keys, a
  pointer that the number pad moves, clicks by resting or holding, a flash in place of sounds, signs for Caps Lock and Num
  Lock, and a magnifier for the whole screen. The login has the keyboard on the screen and more contrast
- The start menu and the bar no longer show programs that are not installed
- Programs also start where systemd does not run, such as in a container
- `undora` lists only the commands that the computer has
- Choose the fonts of titles, documents and code beside that of the interface, each shown in your own script, and how letters
  are smoothed. Icons, pointers and looks for programs from others can be added from a file and put back. Another wallpaper on
  each screen, one across all, two colours that flow into each other, and one for the evening. Movements are calm, usual or
  lively, and as fast as you like. A look is one file for another computer
- Appointments in the calendar of the panel, from files, from addresses on the web and your own, with a reminder before
  them. Everything about touchpads, pens and touchscreens can be set. The screen turns with the computer and can follow the
  light of the room. The bar shows what is printed, and Thunderbolt devices ask before they come in
- Messages start once at the login. Before, their service failed in the background
- The computer stays awake when you or a program want that. Times of their own for the cable and the battery, dimming
  before the screen goes dark, hibernation, the light of the keyboard, and the batteries of mouse, headset, phone and UPS
- Programs that run in the background, such as a chat, have a sign on the bar with their menu. The settings say which
  stand on the bar and which behind an arrow, and Super+B lists them all
- The bar stands at any edge of the screen, in the size that you like, with the parts that you choose, and hides always or
  only below windows. There can be several, also other ones on each screen
  stand on the bar and which behind an arrow, and Super+Shift+B lists them all
- Blind people can use the desktop: Orca reads all of it, the login too, and starts with Super+Alt+R. Every part is reached
  with the keyboard, the bar with Super+B
