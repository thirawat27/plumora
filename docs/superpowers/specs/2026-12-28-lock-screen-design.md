# The lock screen: who attacks it, and how it holds

Plumora gets a lock screen of its own in place of gtklock. It looks like the login. This text says what it
protects against, what must never happen, and which part of the program meets each point, so that somebody
else can try to break it.

## Who attacks

**A. Somebody at the keyboard** while the person is away. They have every key, the pointer, a finger on the
screen, plugs for screens and keyboards, the lid, the power button and all the time they want. They want to see
what is on the desktop, type into a program, or get in.

**B. A program of the session**, for example one that a web page has started. It runs as the same person. It wants
to look like the lock to get the password, to read the password while it is typed, to show something above
the lock, or to open it.

**C. Accidents**: a crash, no memory, a driver that hangs, a screen that comes or goes, sleep in the wrong moment.

Not in reach: somebody with root, a changed boot, memory that is read with hardware, a camera above the
keyboard. A program of the same person can end every process of the session, also the compositor; then the
session is over, and nobody sees the desktop. It can also start its own copy of a screen that looks like the lock
before the real one comes. That is so on every desktop; the lock cannot prevent it.

One more thing is open by the design of the protocol: a program of the same person that ends the screen of the lock may ask for
a lock itself. It is then the client of the lock, and can open it. Only the compositor could refuse that, and it cannot
tell our screen from another program of the same person. Somebody at the keyboard has no program there to do it with.

And a program of the same person can start the real lock with its own library in it (`LD_PRELOAD`), or read the keys in the memory of the
compositor where the kernel allows it (`kernel.yama.ptrace_scope` is 0). Whoever has such a program loses the password in many other ways too.

## What must never happen

1. The desktop is seen while the screen is locked, not for one frame.
2. A key, a click or a touch reaches a program while the screen is locked.
3. The lock opens without a "yes" of PAM, except in the grace time that the person has set for the screensaver.
4. The session says "locked" (and the computer sleeps) while the desktop can still be seen.
5. The password is written, sent, shown or left anywhere.
6. The person cannot get in with the right password.

## Parts

```
plumora-lock ──starts──▶ guard ──starts──▶ screen ──starts for each try──▶ check
 waits for "locked"      keeps it alive     draws, hears keys               asks PAM
```

All of them are the program `plumora` under other names. Each one first makes itself unreadable for others
(`PR_SET_DUMPABLE 0`) and forbids a core dump (`RLIMIT_CORE 0`).

- **Front** (`plumora lock`, called by `plumora-lock`). Starts the guard in a session of its own, waits for
  its word and goes. It ends with 0 only if the screen is locked.
- **Guard** (`plumora-guard`). Small on purpose: no graphics, no Wayland, no settings. It starts the screen again as soon
  as that ends without having said "opened", and wakes one that was stopped. It has no way to open anything.
- **Screen** (`plumora-locked`). The only client of `ext-session-lock-v1`. It asks for the lock before it looks for
  a graphics card, a font or a setting.
- **Check** (`plumora-check`). Loads `libpam.so.0` when it runs and has one conversation with it, over a pair of sockets. PAM and its modules
  can hang, crash or wait for seconds; nothing of that reaches the picture. It runs as the person; `unix_chkpwd` reads the shadow file.
- **Voice** (`plumora-voice`). Only there while a screen reader is on. It alone speaks with the bus for screen readers, where
  every program can ask for anything. The screen writes to it the names of what can be seen, through a pipe that leads one
  way, and nothing about the password, not even whether there is one. Nothing comes back, and nobody waits for it.

### Who opens

`unlock_and_destroy` is called in exactly one place, after one of these:

- The check has written its "yes", which it does only after `pam_authenticate` gave success and `pam_acct_mgmt` did
  not say that the account has expired. An end of the check, a signal, a broken message, a time that ran out: all are "no".
- The screensaver is in front and its grace time is not over. The time is counted with a clock that goes on during sleep. The
  deadline is gone for ever once the password was asked for, once somebody asked for a real lock (`plumora-lock` without `--saver`), and in every screen that
  the guard has started again.

The guard is not told how the screen opened, and nobody can tell the screen to open: it listens to no
socket and no signal for that. SIGTERM ends it, and the guard brings it back.

## How each point is met

### 1. Nothing is seen

- The protocol hides all other surfaces. If the screen process dies, the compositor keeps the lock; the next one takes it
  over, which the protocol allows for a lock whose client is gone.
- Each output has a surface with an opaque picture in shared memory: the wallpaper, or one color until it is
  drawn. It has no alpha channel. What moves is drawn on a second surface above it, so a graphics driver that fails leaves the wallpaper and never a hole.
- A new output or a new size: the compositor shows black until we have answered with a picture of the right size.
- The compositor says "locked" before its next picture, so the desktop can still be there. Therefore the screen says "locked" only after the
  compositor has shown our picture on every output. After 0.4 s it asks which outputs are switched off: those count as covered. One that is on and
  shows nothing for 2 s after the answer counts too, because it belongs to a session that is not in front. Without an answer the
  compositor hangs, and nobody says "locked".
- Our patch `labwc-lock.patch` closes gaps of labwc: the black comes at once; the lock is put above everything again before
  each picture; a held stage screen goes on; the window switcher, open menus, a window that is moved, dragged icons and the name of the workspace end.

### 2. Nothing is typed into programs

- The compositor gives the keyboard only to the lock surfaces. With our patch it takes keys and pointer from every program in the moment of the lock, not only
  when the lock has its first picture: an open start menu had them until then, and a window in which a button was held. Only the keys for volume, brightness and media have
  `allowWhenLocked` in `rc.xml`. They start `plumora <word>`, which opens nothing.
- The compositor lets one program at a time switch a screen off or on, and `plumora-idle` needs that. The lock therefore asks only
  for a moment, when somebody comes after two seconds of rest.
- The key that wakes a dark screen or ends the screensaver is not typed into the field, and everything held at that time is
  ignored until it is let go.
- The same patch keeps the keys from input methods. In labwc a program that says it is an input method gets every key before the
  window, also while it is locked, so any program could read the password. It also ends what a program has grabbed, such as an open
  menu, and hot corners and swipes. On a labwc without our patch (`/usr/lib/plumora/other-labwc`) these gaps stay.
- The keyboard on the screen is drawn by the lock itself and types only into its field. It makes no virtual keyboard.

### 3. Only PAM opens

- See above. Accounts without a password have nothing to ask for: `plumora-lock` does not lock them, as before. An account counts as such only if `passwd --status` says `NP`.
- After a wrong password PAM waits (in the check). Meanwhile no second password is sent; the picture lives on.

### 4. "Locked" is true

- The front waits for the word of the screen, through the guard, at most 4 s. If there is none, it starts gtklock with
  `--daemonize`. If that fails too, it ends with an error and shows a message that stays: the screen is not locked.
- `swayidle -w` waits for `plumora-lock` before the computer sleeps. systemd gives it 5 s (`InhibitDelayMaxSec`); then the computer sleeps in any case.
- If a lock is there already, the compositor refuses the second one. The front then takes the time without a password from the first one, waits
  0.3 s, so that this one has its picture up, and tries once more: the first one may just have been opened. A second refusal is success.

### 5. The password

- It lies in one page of memory of its own: locked (`mlock`), left out of dumps (`MADV_DONTDUMP`) and of children (`MADV_WIPEONFORK`), wiped
  after use, after 30 s without a key or behind a module that hangs, and at the end. It never becomes a `String`. The field draws only dots, and there is no way to show it.
- It goes to the check through a socket without a name, and there into the memory that PAM wants (`malloc`, which PAM's
  modules wipe and free). It is in no command line, no environment, no log and no file.
- `PR_SET_DUMPABLE 0` keeps other programs of the person from attaching to the processes or reading `/proc/<pid>/mem`. It is lost at every `exec`, so it is the first
  thing that each part does, before it knows any secret.
- Left over, and not in our hands: key codes in the buffers of the compositor and of libwayland, copies in PAM modules,
  and the letters that xkbcommon writes (they are wiped with the stack buffer that they go into).
- No program learns how long the password is, except by looking at the screen. More than 512 bytes PAM does not take, so more is not kept.

### 6. The way in stays open

- PAM's own service file is chosen once per check: `/etc/pam.d/plumora-lock` if an administrator has made one, else
  `system-auth` (Arch, Fedora) or `common-auth` (Debian, Ubuntu, openSUSE), which hold what all programs share, else `login`. A file that the person may not read does not count, since PAM would take `other` in its place. The last one is
  last because it refuses everybody in the minutes before a planned end of the computer. Not `other`: that refuses always.
- `faillock` and the like are shown in their own words. A check that ends without a question is tried once more and then waits for the
  person, so that a module that refuses cannot start checks without an end.
- After the password, an account that has expired is refused with a sentence that says so. A password that must be renewed opens: the person is logged in already, and the next login asks for the new
  one. A plain "no" of the account step (a closed account, hours that are over) keeps out too. Only the answer of `login` does not
  count there, since it also says no when the computer is about to shut down. `common-auth` has no account step, so that of
  `common-account` is asked for separately.
- Modules that ask more than once, such as a one-time code, get their question shown in the field's place, with visible letters where PAM wants them.
- A module that waits for a finger or a card has its text shown. The password can still be typed: a second check takes it, and whichever says yes first counts. There are never more than two.
- A screen that draws nothing for 20 s because it hangs ends itself with an alarm, and the guard brings a new one. If that hangs too, such as with a
  graphics driver that does not answer, the next one is the plain one.
- If the screen fails three times within 20 s, the guard starts it plain: a field with dots on one color, drawn without fonts or a graphics driver, and so without words. If that fails five times too, the guard tries
  gtklock, which can take the lock over (it also opens when a program ends it with SIGTERM). After that it goes on trying every 5 s.
- If guard and screen are killed in the same moment, the session stays shut and black. Any later `plumora-lock`
  (`loginctl lock-session` from another console, or `plumora-idle` before sleep) takes the lock over. The console with a login always works.
- `old-lock` in the settings brings gtklock back for good. It is the weaker lock: any program of the person can open it with `pkill gtklock`.

## What others see on the lock

The wallpaper, the clock, the name and picture of the person, their note, the keyboard layout, the battery, what plays, and
how many messages came from which program. The text of a message comes only if the desktop says that this program may show it there; the lock asks and never
decides. Every part has a switch. Texts from other programs are cut to one line and lose control signs. Covers are read only from local
ordinary files of at most 16 MB and decoded in another process with a time limit. If one of these helpers hangs or lies, its part stays away; none of them is waited for by the thread that hears the keys.

## Screensaver

It is the lock itself, with a deadline: the session is locked from the first moment, so nothing can be seen or typed
below it. A key or the pointer ends it. Before the deadline the lock opens then, after it the password is asked for. Without a grace time
(the usual value is 5 s) every end asks. The computer that sleeps meanwhile finds the deadline over.
