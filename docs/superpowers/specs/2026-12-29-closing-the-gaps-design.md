# What others have and Plumora lacks: design

Date: 2026-12-29. State: approved by the owner on 2026-12-29, with every way that is recommended below.

## Goal

Whoever comes from KDE Plasma 6.8 or GNOME 51 finds what they use every day. Each part is off at first or changes nothing for
those who do not want it, and can be taken back with one setting.

## Done without a choice

- **HDR.** labwc 0.20 has HDR10, but only when Vulkan draws. "HDR" under Display writes `<hdr>` for labwc, and `plumora-session`
  chooses Vulkan at the next login. If the session does not come up with it, the login after that turns HDR off again.
  *Not tried on a screen with HDR.*

## To choose

### 1. Using the computer from another one

| Way | What it means |
|---|---|
| **A. `wayvnc`, run by the desktop** (recommended) | It exists, works with labwc, and our container uses it. The settings turn it on, make its keys and show the address. Only encrypted, with a password of its own, never without one. The bar shows who is connected, and the lock screen stays locked |
| B. A portal `RemoteDesktop` of our own | What RustDesk and others ask for. The one for wlroots has been a draft since 2023. We would maintain it alone |

A first, B only if people ask for it. **It opens a port**, so it needs a security review before a release. Back: turn it off; the package
`wayvnc` is only suggested, never required.

### 2. Windows that come back to their place

| Way | What it means |
|---|---|
| **A. The desktop remembers them** (recommended) | Program, workspace, screen, place and size stand beside the names in `last-programs`. A small patch of labwc puts a new window of that program there. Works for every program, but two windows of one program can be swapped |
| B. The protocol `xdg-session-management` | Exact, but wlroots 0.20 does not have it, and only programs that know it gain anything |

An older `last-programs`, with names only, is read as before. An older Plumora leaves out what it does not know. Back: turn "The apps of the
last time" off.

### 3. Appointments that are written to the web

CalDAV, as Nextcloud and others have it. The password goes to the Secret Service, never into a file of ours. A change is only sent with
the mark (`ETag`) of what was read, so that nothing newer is overwritten; if that fails, the person chooses. Google needs a
registered program with OAuth, so it is not in the first step. **It changes data of people on a server**, so deleting comes a version
after adding and changing. Back: remove the account; the files of the person stay.

### 4. Color profiles

wlroots can already turn an ICC profile into what a screen needs (`wlr_color_transform_init_linear_to_icc`); labwc never calls it. A patch of about a
hundred lines and a file chooser under Display. Needs Vulkan, as HDR does, and the two exclude each other on one screen.

### 5. Package sources that bring updates by themselves

apt, pacman, dnf and zypper read signed folders that `release.yml` would put on GitHub Pages. **Only the owner can make the key** and keep it as a secret
of the repository. Whoever loses that key can sign anything for every computer with Plumora, so it needs a copy offline and a way to replace it.
Back: the old way with `install.sh` stays.

### 6. Real blur of the windows behind a panel

Neither labwc nor wlroots can do it. It means a renderer of our own beside theirs, for OpenGL, Vulkan and the processor, carried to every new version.
**Recommended: leave it out**, as the plan says so far.

## Languages

Debian 13 has 177 languages in `/usr/share/i18n/SUPPORTED`; Plumora spoke 62 of them at 0.2.2. The missing ones are translated by a machine and
marked as such. A language for which no trustworthy translation can be made gets none that is made up.

## Order

1, 2 and 5 first: they are what people miss most, and the patch for 2 is small. Then 4 and 3. Each in a version of its own.

## What no code can close

Real computers, native speakers, people who use a screen reader every day, and weeks of use.
