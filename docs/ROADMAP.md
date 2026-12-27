# The plan

Last updated: 2026-12-27.

## Now: 0.2

[The design of the next Plumora](superpowers/specs/2026-12-27-plumora-next-design.md) has goals that can be measured, and four
stages. labwc stays, and [a compositor of our own](../experiments/compositor/README.md) is tried beside it.

**The security updates of our labwc are a duty of this project.** It brings newer copies of wlroots, libdrm, wayland and others in a folder
of its own: `labwc/sources`. A new version of labwc or wlroots needs the patches to be adapted.

## On other distributions

Since 2026-12-27 there is [a package for each of these](installing.md), built on the distribution itself and with labwc from the same
sources: Debian 13, Ubuntu 26.04, Arch, Fedora 44 and openSUSE Tumbleweed. Every change of the code is tried on each of them by
[GitHub](../.github/workflows/ci.yml):

- **Installed and removed** in a container of the distribution: every library is there, no file of another package changes, every
  language has letters, and nothing is left behind. `undora add` brings Wine and the ways to type Chinese, Japanese and Korean.
- **Used** in a virtual machine: the login, every view, windows, a question, the lock screen with a wrong and the right password, another
  keyboard, Thai, the portal through which programs open files, and the labwc of the distribution where ours cannot start.

**Not tried yet:** a real computer, a graphics card, 64-bit ARM on any of them but Debian, what is built on them, such as Linux Mint,
Manjaro, CachyOS and Nobara, and SELinux on Fedora, which the virtual machine does not turn on.

**What it costs.** Our labwc uses the libraries of the distribution. Ubuntu and Fedora keep them for the life of a version. Arch and
Tumbleweed change them at any time; the session then takes their own labwc until there is a new package. A package repository
for each one, from which updates come by themselves, does not exist yet, except for Debian.

**Others need more:** Ubuntu 24.04 and Debian 12 have libraries that are too old for our labwc or for the desktop, and Fedora 43 has no
gtklock. NixOS, Void, Gentoo and Alpine wait for somebody who wants to look after them. Alpine has no glibc and no systemd, on
which the session relies.

## More parts of its own

Wished by the owner on 2026-12-27, and put off on the same day: **nothing is replaced for now**, and Plumora keeps using good
programs of others. The bar, the menu, the panel, the overview, the settings, the emoji, the keyboard on the screen, the
icons and the questions are our own already. If it comes to that, this is the order in which it pays:

| | Part | Today | Why our own |
|---|---|---|---|
| 1 | Icons on the desktop | **Our own** since 2026-12-27, see below. `xfdesktop` stays installed on Undora OS | Seen all day, and a plain Debian had none, because `xfdesktop` paints over our wallpaper there |
| 2 | Lock screen | **Our own** since 2026-12-28, see [its design](superpowers/specs/2026-12-28-lock-screen-design.md). `gtklock` stays as the way back | One screen with the login, which is our own already: all languages, the keyboard on the screen, music |
| 3 | Password of the administrator | `mate-polkit` | The look and the words of the desktop where people must trust what they see |
| 4 | Questions and progress | **Our own** since 2026-12-27, see `undora_shared::page`. `zenity` still chooses files and folders | The same look as the settings, and no program to start for each question |
| 5 | Messages | **Our own** since 2026-12-28. `mako` stays installed, for the setting `old-messages` and while the desktop does not run | Answers and several buttons in a message, and one list with the panel |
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

**The icons on the desktop** are drawn by `plumora` in a view of their own (`shell/desk.rs`, `wayland/icons.rs`), and
everything that touches a file is in `files.rs`. Several can be chosen, moved, opened, copied, thrown away and dragged to
other programs and back (`wayland/transfer.rs`); a name is written on the desktop itself; the last steps can be taken back.
Disks come from udisks2 or GIO, small pictures from tumbler or from us. They begin at the right in Arabic, Persian and Hebrew,
and what finds no room is behind the last one. Thunar does what needs a window: properties, another app.

On Undora OS without a graphics card the desktop held 105 MB with the first version of them and 76 MB without, and the whole
system went from 555 to 516 MB, because `xfdesktop` does not run any more (2026-12-27); what draws them goes back one second
after the last use. With 5000 files on the desktop it needs about 45 MB more. A computer with a graphics card has not been
measured yet.

`old-icons=yes` in the settings brings `xfdesktop` back on Undora OS. It can go once ours were tried on real computers.
Still missing:

- dragging with a finger to other programs: labwc and wlroots start that only for a mouse
- disks that ask for a password: they are opened in the file manager
- an input method, such as for Chinese, in the field for a name
