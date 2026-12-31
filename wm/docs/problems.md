# Problems, and what to do

```sh
luminus check                                  # is something wrong with the settings?
luminus > ~/luminus.log 2>&1                   # start it with a log
```

Luminus writes everything that goes wrong to its log. Where that is after a login depends on your login screen, so start
Luminus from a console as above to be sure.

## My settings do not count

Ask `luminus check`. It reads the same file, and says which line is wrong. If it says "Everything is right":

- Does the line still begin with a `#`? Then it is a remark.
- Is the same setting there again further below? The last one counts.
- `start` only counts when Luminus begins, and `environment` for programs that start afterwards.

## A key does nothing

- It may start a program that is not installed. Super alone needs a launcher, and the keys for sound and light need
  other programs: see [the end of the list](keys.md#all-actions).
- Try the action by itself: `luminus do terminal`.
- A menu or a program that keeps the whole keyboard gets all keys first.
- Alt+Space asks for a menu that only a desktop shows.

## A window is gone

Hold Alt and press Tab: windows that were put away are there as well. If you have put it aside, Super+S calls it.
Perhaps it is on another workspace. This lists all of them:

```sh
luminus get windows
```

`luminus do use firefox` brings it back from wherever it is.

## It does not start

- `Cannot use the screens and keyboards of this computer`: start it from a console, not through SSH, and with `seatd` or
  `systemd-logind` running.
- `Cannot draw on this computer`: there is no 3D. Luminus then goes on with `luminus-plain` by itself, which has no blur
  and no shadows. You can also start `luminus-plain` yourself.

## Scripts say "There is no Luminus to ask here"

The program does not run in Luminus, or a desktop has started Luminus and keeps this to itself. From SSH, say where it
is:

```sh
export LUMINUS_SOCKET=$(ls "$XDG_RUNTIME_DIR"/luminus-*.sock | head -n 1)
luminus get windows
```

## The screen is stuck

Ctrl+Alt+F2 leads to another console, whatever Luminus does with its other keys. Log in there. `pkill luminus` ends it,
and with it all of its programs.

## The screen is black after it was locked

The program that locked it has probably crashed. Then everything stays locked, so that nobody gets in that way. Go to
another console with Ctrl+Alt+F2, log in there, and start such a program again in Luminus:

```sh
export LUMINUS_SOCKET=$(ls "$XDG_RUNTIME_DIR"/luminus-*.sock | head -n 1)
luminus do run swaylock
```

Then go back to the console of Luminus.

## What does not work yet

Luminus 1.0.0-alpha.0 does not speak these protocols, so no program can add them:

| What | Why |
|---|---|
| Screenshots and sharing the screen, also with the action `picture` | No program may see the screen yet |
| Input methods, such as for Chinese and Japanese, and keyboards on the screen | No `input-method` and no `virtual-keyboard` |
| Games that hold the pointer | No `pointer-constraints` and no `relative-pointer` |
| Night light, such as `gammastep` | No `wlr-gamma-control` |

## What nobody has tried yet

The tests use a screen, a mouse and fingers that exist only in the test. Not tried yet are real graphics cards, real
screens, touchpads and touchscreens, the settings for mice and touchpads, and the session at the login screen. Lock
screens and what happens when nobody is there were tried with programs of the tests, and not with `swaylock` and
`swayidle`. If you try one of them, tell how it went, also
when all is well.

## Tell of a problem

Say what you did, what happened, and what you expected. Add the part of the log from around that time, and what `luminus
check` says. The log can have the names of your screens and folders in it, so look at it first. A problem with security
[goes another way](../SECURITY.md).
