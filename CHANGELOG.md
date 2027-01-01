# What has changed

## 1.0.0, not released yet

The first version. [The readme](README.md) says what is in it, and [the guide](docs/guide.md) how to install and remove it.

Some of what is new in it:

- Videos of the screen, of a part, a window or a whole screen. Draw on the screen meanwhile, or for a talk.
- Programs can show the screen to others and use the computer from far away through the portal, once you allow it. A sign on the
  bar ends it, and no private notification pops up until then.
- Shortcuts on the desktop for programs, files, folders and web pages, which you add, change and remove there.
- Things on the desktop: a month, your next events, music, how busy the computer is, and notes.
- Twelve more languages beside English, Thai and Arabic.
- A shelf for files, pictures and texts on their way.
- Files to a phone and from it with a code, and Wi-Fi with a code.
- One file that takes all settings to another computer.
- The login screen can be read aloud, and the archive for all distributions has it inside.

What is not there on purpose:

- Sessions for X11. Programs for X11 run inside of the Wayland session.
- Icons of programs by the old way for X11 alone (XEmbed).
- Plugins inside of the window manager, and a store for themes.

What is known:

- Nobody who grew up with them has read the twelve new languages yet. [Anybody can mend them](docs/guide.md#its-languages).
- Wi-Fi can only be chosen where NetworkManager runs.
- Remote control has been tried with clients of our own and the libei of the system, not yet with RustDesk itself.
- A window cannot be hidden from what others see yet.
- HDR and profiles of colors need a graphics card with Vulkan, and take away the shadows of windows.
