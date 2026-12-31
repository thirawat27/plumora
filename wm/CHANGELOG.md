# What has changed

```sh
grep -m 1 version: meson.build     # which one you have in this folder
```

The numbers follow [Semantic Versioning](https://semver.org).

## 1.0.0-alpha.0

Not released yet. This is the first one, for people who want to try it and tell how it went.

- A file of settings with one line for each thing. It counts when it is saved, and `luminus check` says what is wrong.
- Keys, rules for windows and scripts use the same names for what they do.
- `luminus do`, `luminus get` and `luminus watch` for scripts.
- Windows in halves and quarters, and four ways in which they arrange themselves.
- Buttons of a mouse, swipes, pinches, corners and the edges of a touchscreen do the same things as keys.
- Tabs of windows of any program, windows that are put aside, and windows of which only the title is seen.
- Lines for each screen, with its size, rate, scale and place.
- Workspaces for each screen, and a stage for a screen that others look at.
- Blur, shadows and round corners. `luminus-plain` for computers without 3D has the round corners only.
- Programs can lock the screens, hear when nobody is there, and switch the screens off.
- A magnifier, screens that only programs see, and actions that ask what a window is like: `if` and `each`.
- Plain titles, or those of another program, with the protocol `luminus-shell-v1`.
- Programs for X11, through Xwayland.

What it cannot do yet, and what nobody has tried, is in [Problems](docs/problems.md#what-does-not-work-yet).
