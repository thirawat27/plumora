# The plan

Last updated: 2026-12-30.

- [What 0.1 has](#what-01-has)
- [Not tried yet](#not-tried-yet)
- [Still open in 0.1](#still-open-in-01)
- [Left out on purpose](#left-out-on-purpose)
- [What comes next](#what-comes-next)
- [Other distributions](#other-distributions)
- [Memory](#memory)
- [Programs of others](#programs-of-others)

## What 0.1 has

0.1 is the first version of Plumora with a repository and packages of its own. It brings what people know from Cinnamon and
missed here:

| Part | What came in 0.1 |
|---|---|
| Bar | Any edge, several bars, other ones on each screen, a size, three ways to hide, and parts that people arrange. Signs of programs in the background |
| Start menu | Favorites, folders and bookmarks, the last files, a menu for each program, and a line for commands |
| Desktop | Icons with all steps back, and things beside them: clocks, photos, notes, programs, the month, what plays, how busy the computer is |
| Messages | Drawn by the desktop, with buttons, answers, pictures, rules for each program, and times for "Do not disturb" |
| Calendar | Appointments from files, from the web and your own, with reminders |
| Lock screen | Our own, with a note for others, music, the number of messages, and a clock or pictures before it |
| Windows | Buttons and clicks of the title bar, the menu of a window, Alt+Tab in three forms, names for workspaces, corners of the screen, gestures |
| Look | Fonts for each use, icons, pointers and looks of others from a file, a wallpaper for each screen and for the evening, the speed of movements, a look as one file |
| Keys and programs | Every shortcut can be changed, programs that open at login, the usual programs, what happens when something is plugged in |
| Networks | Wi-Fi, hidden networks, cables, VPN, mobile data, a hotspot, and the login page of a hotel |
| Sound | Balance, connectors, up to 150 %, each program, the level of the microphone, own sounds |
| Power | Times for the cable and the battery, hibernation, staying awake, the batteries of all devices |
| Devices | Touchpad, pen, touchscreen, sensors, Thunderbolt, the queue of the printer, the second graphics card |
| Help | A screen reader, sticky and slow keys, clicks by resting, a pointer moved by the number pad, a flash for sounds, a magnifier of the whole screen |
| Extensions | Programs in a closed room that add to the bar, the panel, the search, the menu of files and the desktop. [How to write one](extensions.md) |
| Languages | 128, of which 114 were translated by a machine |

[The desktop](desktop.md) describes all of it, and [the changes](../CHANGELOG.md) list it one by one. [The
design](superpowers/specs/2026-12-27-plumora-next-design.md) of 0.1 has goals that can be measured. Those that are not
reached are below.

**The security updates of our labwc are a duty of this project.** It brings newer copies of wlroots, libdrm, wayland and
others in a folder of its own: `labwc/sources`. A new version of labwc or wlroots needs the patches to be adapted.

## Not tried yet

- **A real computer.** Everything was tried in virtual machines and in sessions without a screen. Nothing is known about
  graphics cards, about sleeping and waking up, or about lost pictures. Touchpads, pens, Bluetooth, Wi-Fi, Thunderbolt,
  sensors and batteries were imitated or not there.
- **People.** Nobody who depends on a screen reader has used Plumora, and no native speaker has read 114 of the languages.
- **Weeks of use.** The [memory beside KDE Plasma and GNOME](#memory) was measured in a virtual machine only, and not beside
  Cinnamon.
- 64-bit ARM beyond the installation, SELinux on Fedora, and what is built on these distributions, such as Linux Mint,
  Manjaro, CachyOS and Nobara.

## Still open in 0.1

- Dragging an icon with a finger to another program: labwc and wlroots start that only for a mouse.
- An input method, such as for Chinese, does not work in the field for the name of an icon.
- Windows that open again after the login come back empty. What was not saved is not kept.
- The bar and the panels are like frosted glass for the wallpaper, not for the windows behind them.
- Appointments on a calendar server are added and changed, but not deleted there, and those that repeat or have guests are only
  shown. There is no login to an account of Google.
- HDR, color profiles and the use from afar were only tried without a real screen.

## Left out on purpose

- **Signs of old programs for X11** on the bar (XEmbed). Wayland has no way for them, so a second program would have to run only
  for that. Programs that use the way of today, StatusNotifierItem, have theirs.
- **An effect for each movement of a window.** The movements of windows, which labwc draws, are on or off. The calm, usual and
  lively ones, and their speed, are those of the desktop itself. More would make our patches larger, and each new labwc harder
  to follow.
- **Applets, desklets and extensions of Cinnamon** do not run here. Those of Plumora are programs outside of the desktop. They
  cannot draw freely, and one that hangs or crashes does not take the desktop with it.
- **A store for extensions.** Nobody checks them and there are no signatures, so there is no list that looks as if somebody did.
- **An X11 session.** Plumora is for Wayland, and programs for X11 run through Xwayland.

## What comes next

1. **Three real computers**: one with Intel or AMD, one with NVIDIA, one laptop with a touchpad and a battery. What breaks there
   comes before everything else.
2. **Updates that come by themselves**: [the signed package sources](installing.md#updates) are built, and wait for the key of the
   owner.
3. **Native speakers** for the 114 languages, and people who use a screen reader every day.
4. **Measuring** on real computers: memory and lost pictures beside KDE Plasma, GNOME and Cinnamon.
5. **Tabs for windows**, and blur of what is behind a panel. Both would make our patches much larger, so each has to be worth
   that. labwc stays the compositor.
6. The old parts leave once ours were tried on real computers: `gtklock`, `mako` and, on Undora OS, `xfdesktop`. Until then
   `old-lock`, `old-messages` and `old-icons` in the settings bring them back.

Version 1.0 brings nothing new: it is the one in which every goal of the design is met on real computers.

## Other distributions

There is [a package for each of these](installing.md), built on the distribution itself and with labwc from the same
sources: Debian 13 and testing, Ubuntu 26.04 and 26.10, Arch, Fedora 44 and 45, openSUSE Tumbleweed and Leap 16.0 and 16.1. All but
Arch also have one for 64-bit ARM. Every change of the code is tried on each of them by
[GitHub](../.github/workflows/ci.yml):

- **Installed and removed** in a container of the distribution: every library is there, no file of another package changes,
  Thai, Arabic, Khmer and others have their letters, and nothing is left behind. `undora add` brings Wine and the ways to
  type Chinese, Japanese and Korean, and what the settings offer to install.
- **Used** in a virtual machine, but 64-bit ARM not at all and Debian 13 only in that of [Undora
  OS](https://github.com/thirawat27/undora-os): the login, every view, windows, a question, the lock screen with a wrong and
  the right password, another keyboard, Thai, the portal through which programs open files, and the labwc of the distribution
  where ours cannot start.

**What it costs.** Our labwc uses the libraries of the distribution. Ubuntu and Fedora keep them for the life of a version.
Arch, Tumbleweed and Debian testing change them at any time; the session then takes their own labwc until there is a new package.

**Others need more:** Ubuntu 24.04 and Debian 12 have libraries that are too old for our labwc or for the desktop, and Fedora
43 has no gtklock. AlmaLinux 10 and others like Red Hat miss a dozen programs that the session is made of. NixOS, Void, Gentoo
and Alpine wait for somebody who wants to look after them. Alpine has no glibc and no systemd, on which the session relies.

## Memory

Measured on 2026-12-30 in the same virtual machine without a graphics card (Arch, 3 GB, 1366 × 768), 45 seconds after the login
and with nothing open. Each number is the middle one of three starts.

| | The whole system | More than without a desktop | The programs of the person |
|---|---|---|---|
| Without a desktop | 355 MB | | 8 MB |
| **Plumora** as it draws there by itself | **528 MB** | 173 MB | 329 MB |
| **Plumora** with OpenGL, as the two others draw | **579 MB** | 224 MB | 384 MB |
| GNOME 51.2 | 620 MB | 265 MB | 365 MB |
| KDE Plasma 6.8.4 | 854 MB | 499 MB | 680 MB |

- GNOME needs less than Plumora with OpenGL for the programs of the person, and more for services of the system. GNOME had no
  picture as a wallpaper, and was started without its login screen.
- About 65 MB of Plumora there is the drawing in 3D that the processor does in place of a card. How much it is with a card is
  not known.
- 0.2.2 needed as much as the version after it.

## Programs of others

Plumora keeps using good programs of others, and replaces one only where that pays. This is the order in which it would:

| | Part | Today | Why our own |
|---|---|---|---|
| 1 | Password of the administrator | `mate-polkit` | The look and the words of the desktop where people must trust what they see |
| 2 | Pen for screenshots | `slurp`, `swappy` | Choose, draw and save in one step |
| 3 | Networks of a company or a school, sound in detail | `nm-connection-editor`, `pavucontrol` | What remains beside the pages of the settings |
| 4 | Task manager | `xfce4-taskmanager` | Grows out of the page "Resources" |
| 5 | File manager | `Thunar` of Xfce | The largest of them, and only when all others are done |

- **Done:** what was copied before, in 0.4.
- **One at a time**, each in a version of its own. The old part stays installed until the new one does everything that
  people use of it, and can be brought back with one setting.
- **The password of the administrator** comes only after a security review and tests that attack it, as
  [the lock screen](superpowers/specs/2026-12-28-lock-screen-design.md) had.
- **Memory** is measured before and after. A part that needs more than the one it replaces has to be worth it.
- **What stays with others:** labwc and wlroots with our patches, Firefox, the store, the installer Calamares, printing,
  scanning, KDE Connect, and the programs for text, pictures, music and PDF. Others maintain them well, the distribution brings
  their security updates, and none of them is what makes Plumora different.

What the icons on the desktop cost was measured on Undora OS without a graphics card on 2026-12-27: the desktop held 105 MB
with the first version of them and 76 MB without, and the whole system went from 555 to 516 MB, because `xfdesktop` does not
run any more. With 5000 files on the desktop it needs about 45 MB more. The parts that came after them are not in these numbers.
