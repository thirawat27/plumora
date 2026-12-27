# Changelog

The release on GitHub takes its text from the section with the same version. Until 0.1 Plumora was a part of
[Undora OS](https://github.com/thirawat27/undora-os), and its changes are described there.

## 0.2.0

- Plumora has a repository and versions of its own
- Icons on the desktop, also without the rest of Undora OS: open, move, rename and throw away with the pointer and the keys
- A logo of its own, a feather
- Questions, passwords, progress and lists are windows of the desktop itself, in the look of the settings and in all its
  languages. Zenity shows only what chooses a file or a folder, and helps where the desktop does not run
- `undora-desktop page` shows such a window for a script or another program, also with a table of what is now and what will be
- `undora-desktop read-again` takes over what another program has written into the settings of the desktop
- Packages for Ubuntu 26.04, Arch, Fedora 44 and openSUSE Tumbleweed, beside Debian 13
- A web page where you can try how windows arrange themselves: https://thirawat27.github.io/plumora/
- A container to try the desktop in a browser: `docker run --rm -p 127.0.0.1:6080:6080 ghcr.io/thirawat27/plumora:main`
- The driver through which the desktop draws, Vulkan, is installed always. Without it the bar and the menus were missing
- The desktop no longer ends when it draws the icons before the size of the screen is known
- Services that belong to a session, such as the portal through which programs open files, begin and end with it
- The start menu and the bar no longer show programs that are not installed
- Programs also start where systemd does not run, such as in a container
- `undora` lists only the commands that the computer has
- Messages start once at the login. Before, their service failed in the background
