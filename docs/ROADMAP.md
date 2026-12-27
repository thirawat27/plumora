# The plan

Last updated: 2026-12-27.

## Now: 0.2

[The design of the next Plumora](superpowers/specs/2026-12-27-plumora-next-design.md) has goals that can be measured, and four
stages. labwc stays, and [a compositor of our own](../experiments/compositor/README.md) is tried beside it.

**The security updates of our labwc are a duty of this project.** It brings newer copies of wlroots, libdrm, wayland and others in a folder
of its own: `labwc/sources`. A new version of labwc or wlroots needs the two patches to be adapted.

## On other distributions

Wished by the owner on 2026-12-27: Plumora shall run on all distributions that many people use. Today there is a package for
Debian 13 only. Nothing below has been tried yet; it was measured and looked up on 2026-12-27.

**What is ready.** The desktop is one program that needs nothing but glibc 2.39, and the command `undora` needs nothing at all, so
both can run as they are on Ubuntu 24.04, Fedora 40, openSUSE Tumbleweed and Arch or newer. `package/collect` puts all files
together and knows nothing of a distribution.

**What is missing:**

| | Why |
|---|---|
| labwc for each distribution | Ours is built with the libraries of Debian 13 and needs about 30 of them, some under names that others do not have, such as `libxml2.so.2`. It has to be built on each one, from the same sources |
| A package in the form of each one | Other names for the programs that Plumora needs, and other ways to run something after the installation |
| Installing from the desktop | `undora add`, which gets Wine and the ways to type Chinese, Japanese and Korean, calls `apt` and `dpkg` |
| Where settings are | Debian keeps the keyboard in `/etc/default/keyboard`, others in `/etc/vconsole.conf` and `/etc/X11/xorg.conf.d`; the language is in `/etc/locale.conf` |
| Where programs are | The window for passwords, `polkit-mate-authentication-agent-1`, is in another folder on Arch, and Firefox is `firefox-esr` only on Debian |
| Checks | An installation in a container of each one, as `tools/check-desktop-package.sh` does for Debian, and a session in a virtual machine |

**Do they have what Plumora needs?** The versions in their own packages, from [Repology](https://repology.org/):

| | labwc | gtklock | wlopm | cliphist |
|---|---|---|---|---|
| Debian 13 (today) | 0.8.3 | 4.0.0 | 0.1.0 | 0.5.0 |
| Ubuntu 26.04 | 0.9.3 | 4.0.0 | 1.0.0 | 0.5.0 |
| Fedora 44 | 0.9.6 | 4.0.0 | 1.0.0 | 0.7.0 |
| Arch | 0.20.3 | 5.0.1 | 1.0.0 | 0.7.0 |
| openSUSE Tumbleweed | 0.20.3 | 5.0.1 | 1.0.0 | 0.7.0 |

Fedora 43 has no gtklock, so the lock screen would be missing there. Ubuntu 24.04 has all of them, but the oldest ones.

**The ways:**

| | Way | Good | Bad |
|---|---|---|---|
| **A** (proposed) | A package of its own for each family, with labwc built there | Fits each system, gets its updates, and leaves nothing behind | One more package to build and check for each family |
| B | One archive with all libraries for every system | One file | About 30 libraries whose security updates become our duty. Drivers of graphics cards do not fit into it |
| C | Only the source code, and others make the packages | Little work | Nobody has it until somebody does it |

**The order in way A.** Each family is a step of its own, and the next one begins when the one before has passed its checks:

1. **What is the same for all:** one place in the code that knows how a system installs programs and where it keeps the keyboard,
   the language and the programs. On Debian nothing changes.
2. **Ubuntu 26.04** and what is built on it: the same form of package, so the smallest step.
3. **Arch**, with Manjaro, EndeavourOS and CachyOS: the newest libraries, and `makepkg`.
4. **Fedora 44**, with Nobara: RPM, and SELinux, which has to let the lock screen work.
5. **openSUSE Tumbleweed:** RPM again, with other names.

Later, if somebody wants to look after them: NixOS, Void, Gentoo and Alpine. The last one has no glibc and no systemd, on which
the session relies.

## More parts of its own

Wished by the owner on 2026-12-27, and put off on the same day: **nothing is replaced for now**, and Plumora keeps using good
programs of others. The bar, the menu, the panel, the overview, the settings, the emoji, the keyboard on the screen and the
icons are our own already. If it comes to that, this is the order in which it pays:

| | Part | Today | Why our own |
|---|---|---|---|
| 1 | Icons on the desktop | **Our own** since 2026-12-27, see below. `xfdesktop` stays installed on Undora OS | Seen all day, and a plain Debian had none, because `xfdesktop` paints over our wallpaper there |
| 2 | Lock screen | `gtklock`, with our look | One screen with the login, which is our own already: all languages, the keyboard on the screen, music |
| 3 | Password of the administrator | `mate-polkit` | The look and the words of the desktop where people must trust what they see |
| 4 | Questions and progress | `zenity` | The same look as the settings, and no program to start for each question |
| 5 | Messages | `mako`, with our icons | Answers and several buttons in a message, and one list with the panel |
| 6 | Clipboard history and other lists | `fuzzel` | Pictures and pinned entries, in the look of the start menu |
| 7 | Networks and sound in detail | `nm-connection-editor`, `pavucontrol` | Pages of the settings instead of windows of their own |
| 8 | Pen for screenshots | `swappy`, `slurp` | Choose, draw and save in one step |
| 9 | Task manager | `xfce4-taskmanager` | Grows out of the page "Resources" |
| 10 | File manager | `Thunar` of Xfce | The largest of them, and only when all others are done. Restore points and backups could be part of it |

- **One at a time**, each in a version of its own. The old part stays installed until the new one does everything that
  people use of it, and can be brought back with one setting.
- **The lock screen and the password** protect the computer. They come only after a security review and tests with a
  program that crashes, a screen that is unplugged, and wrong passwords.
- **Memory** is measured before and after. A part that needs more than the one it replaces has to be worth it.
- **What stays with others:** labwc and wlroots with our patches, Firefox, the store, the installer Calamares, printing,
  scanning, KDE Connect, and the programs for text, pictures, music and PDF. Others maintain them well, Debian brings
  their security updates, and none of them is what makes Undora different.

**The icons on the desktop** are drawn by `undora-desktop` in a view of their own (`shell/desk.rs`, `wayland/icons.rs`).
They can be moved, opened, renamed and thrown away with the pointer and the keys, take the names and pictures of programs,
and ask before a program starts that nobody has allowed. Thunar does what needs a window: another name, properties, another
app. In a trial without a graphics card they need 13 MB, and `xfdesktop` 28 MB (PSS, 2026-12-27); what draws them goes back
one second after the last use. A computer with a graphics card has not been measured yet.

`old-icons=yes` in the settings brings `xfdesktop` back on Undora OS. It can go once ours also does what is missing:

- choose several icons at once, and copy and paste them with the keys
- take files from the file manager by dragging, and give them to it
- begin at the right in Arabic, Persian and Hebrew
- show what finds no room on a small screen
