<p align="center"><img src="assets/logo/plumora.svg" width="128" alt="The logo of Plumora"></p>
<h1 align="center">Plumora</h1>
<p align="center">A Linux desktop, arranged by you: a bar at any edge, a start menu that also finds files and does sums, windows that share the screen, and settings for the whole computer in one place.</p>
<p align="center"><b><a href="https://thirawat27.github.io/plumora/">Look at it on its page</a></b></p>
<p align="center">Made by <a href="https://github.com/thirawat27">Thirawat27</a></p>

> [!IMPORTANT]
> **Version 1.0.0 is still being written.** There is nothing to install yet, and it has only run in virtual machines, never on
> a real computer.

<table>
<tr>
<td width="50%"><img src="docs/screenshots/menu.webp" alt="The start menu above the bar"><br>The start menu</td>
<td width="50%"><img src="docs/screenshots/windows.webp" alt="All windows and workspaces at once, in Arabic"><br>The overview, here in Arabic</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/settings.webp" alt="The settings in Thai, in light mode"><br>The settings, here in Thai</td>
<td width="50%"><img src="docs/screenshots/settings-dark.webp" alt="The settings of windows in dark mode"><br>Dark mode</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/files.webp" alt="Pictures in the file manager, and icons on the desktop"><br>The files</td>
<td width="50%"><img src="docs/screenshots/panel.webp" alt="The control panel with notifications and the calendar"><br>The control panel</td>
</tr>
<tr>
<td width="50%"><img src="docs/screenshots/desktop.webp" alt="Cards on the wallpaper: a month, events, music, how busy the computer is, and a note"><br>Things on the desktop</td>
<td width="50%"><img src="docs/screenshots/tasks.webp" alt="The task manager with the programs that run"><br>The task manager</td>
</tr>
</table>

All pictures are of the running desktop.

## What there is already

Each part of the desktop is a program of its own, and one that crashes comes back while the others go on.

- **The window manager**, [Luminus](https://github.com/thirawat27/luminus): windows that arrange themselves, tabs, real blur
  behind the bar, and round corners. It is a project of its own.
- **The bar**, one or several at any edge, with your programs, small live pictures of the windows, the icons and numbers of
  programs, the network, the sound, the battery and the clock. It goes away while a window fills the screen.
- **The start menu**, with your favorites, all programs, your folders and the last files. Type to find a program, a window, a
  file or a setting, or to do a sum. `meeting tomorrow at 10` makes an event, `wake me at 7` an alarm, and `turn off wifi` does
  that, in English and Thai. All of it is understood on your computer.
- **The control panel** at the end of the bar, or with Super+A: the network, Bluetooth, do not disturb, dark mode, the sound,
  the brightness, the battery, the music that plays, a calendar, and the notifications that you have not closed yet.
- **A calendar with your events**, with reminders, as plain iCalendar files on your computer. Those of Nextcloud, iCloud, Fastmail and
  others with CalDAV can be there as well, and you can read and change them without the internet too.
- **Alarms** that repeat, ring again later, and can be stopped on the locked screen. And if you want it, the time that you
  have used the screen today, and a word when a break is due.
- **Notifications** in the corner you choose, with their buttons and an answer in place. Do not disturb, quiet hours and
  rules for each program keep them out of your way.
- **A way out** that loses no work: before you log out, restart or shut down, the windows that are still open are named. Sleep
  and hibernation are there where the computer can do them.
- **Your files on the wallpaper**: move them on a grid with the mouse or a finger, pull them into other programs, give them
  other names, and take back what you did. A large clock is there for whoever wants it.
- **The settings**, with one search for all pages: how the desktop looks, the bar, windows, what makes it easier to
  use, displays, sound, the mouse and the touchpad, the keyboard, shortcuts, the network, Bluetooth, printers, power, the
  usual programs, programs at the login, notifications, the people of the computer, their fingerprints and
  security keys, which programs use the camera and the microphone, privacy, the time, the language,
  storage, and about the computer. What you choose for the desktop is kept [in one file](docs/settings.md).
- **Locked screens** (Super+L): your password, or whatever else PAM asks for, opens them. They also lock before the computer
  sleeps and when nobody is there, and stay locked whatever breaks.
- **A login screen** for greetd, in a package of its own that [you switch on yourself](docs/greeter.md).
- **The overview** (Super+Tab): all windows and workspaces. Pull a window to another workspace, to another screen, or between
  two workspaces. Keep the programs of a workspace as a set and open them together again. Alt+Tab shows the windows as
  pictures, icons or names.
- **A window that asks for the password** when something needs more rights. It shows the command that asks.
- **The task manager** (Ctrl+Shift+Esc): what runs, how much each program needs now and has needed since the login, how
  long the programs of the login took, temperatures, fans and watts, on which processors a program may run, and a way to end
  one that hangs.
- **Pictures of the screen** (Print): choose a part, a window or a screen, draw on it, hide what is secret, and it is saved and
  ready to paste. `plumora color` copies the color of a point.
- **Videos of the screen** (Super+Alt+R), of a part, a window or a screen, with the sound of the computer, the microphone or
  both. Draw on the screen while it goes on (Super+Alt+D).
- **Others can see the screen** in a call, or help from far away, once you allow it. A sign on the bar says so for as long as it
  goes on, and ends it. Notifications stay quiet until then.
- **The shelf** (Super+Shift+S): files, pictures and texts wait at the edge of the screen for their new place.
- **Files to a phone and back** with a code for its camera, and a Wi-Fi network from a code.
- **Programs that break** do not vanish in silence: a short notice has a button that opens them again, and the details stay on
  your computer until you copy them.
- **Other programs** of GTK and Qt get the colors, the font and the icons of the desktop, and one file keeps your look.
- **A welcome** at the first login: language, keyboard, network and look, and all of it can be skipped.
- **Easier to use**: a screen reader, a magnifier, a large pointer, a keyboard on the screen, sticky and slow keys, and text
  read aloud that you have marked.
- **Words in the wrong layout** are mended with Super+Ctrl+Space, such as Thai that was typed with the English keys.
- **The command** [`plumora`](docs/command.md) for scripts and keys, with windows in which a script asks something.
- **Icons, cursors and wallpapers** of one kind, light and dark.
- **Shortcuts on the desktop** for programs, files, folders and web pages: put them there from the start menu, make your own,
  change their names and icons. Files can be pulled onto the desktop and into folders on it, and cut, copied and pasted there.
- **A file manager** with tabs, two sides, the trash, archives and a look at a file with Space or beside the others. What you do can be undone,
  a copy that was cut off goes on where it was, and no old file is replaced without a question.
- **Things on the desktop:** the month, your next events, what is playing, how busy the computer is, and notes.
- **15 languages:** English, Thai, Arabic, Chinese (simplified and traditional), French, German, Hindi, Indonesian, Japanese,
  Korean, Portuguese, Russian, Spanish and Vietnamese. [Better words are welcome](docs/guide.md#its-languages).

How to install, use and remove it is in [the guide](docs/guide.md).

More is still to come. What is done, what is next and why is in [the plan](docs/PLAN.md), in Thai.

## Build it

You need [Rust](https://rustup.rs) and Docker, on Linux or Windows. All that Plumora itself needs is in the containers.

```sh
cargo plumora check             # the rules that the code keeps to
cargo plumora test debian       # all tests, with the window manager
cargo plumora package debian    # a package, in target/plumora/debian
cargo plumora machine debian    # installs it in a virtual machine, uses it there and takes pictures
```

Instead of `debian` it can be `ubuntu`, `fedora`, `arch` or `opensuse`. `any` is an archive with an installer for every other
distribution with glibc 2.34 or newer, and `alpine` is for those with musl. Those two are tried in containers, the archive in
those of AlmaLinux, Debian 12, Leap, Void, Devuan, Linux Mint, Manjaro and CachyOS, and on ARM. The virtual machine needs
QEMU, on Windows that of WSL. The CI does the same for every change. [The plan](docs/PLAN.md) has the folders of the source, and which part may use which.

The web page is in `web`. `sh web/make.sh <folder>` puts it together with the pictures and icons.

## Take part

Tell what is wrong in [an issue](https://github.com/thirawat27/plumora/issues).

## License

[GPL-3.0-only](LICENSE). [Luminus](https://github.com/thirawat27/luminus), the window manager, is a project of its own with the
Apache License 2.0, and so is its protocol `protocol/luminus-shell.xml`.
