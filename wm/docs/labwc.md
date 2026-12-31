# Coming from labwc

```conf
# <keybind key="W-Return"><action name="Execute" command="foot"/></keybind>
key super+return = run foot

# <keybind key="W-a"><action name="ToggleMaximize"/></keybind>
key super+a = maximize

# <windowRule identifier="firefox"><action name="SendToDesktop" to="2" follow="no"/></windowRule>
window firefox = workspace 2
```

The names of labwc here come from its manual, read on 31 December 2026.

## Files

| labwc | Luminus |
|---|---|
| `~/.config/labwc/rc.xml` | `~/.config/luminus/luminus.conf` |
| `~/.config/labwc/autostart` | Lines such as `start = waybar` in the same file |
| `~/.config/labwc/environment` | Lines such as `environment NAME = value` in the same file |
| `~/.config/labwc/menu.xml` | Nothing yet |
| A theme and `themerc` | `title color`, `title buttons`, `line color`, `title height` and `corners` |
| `labwc --reconfigure` | Not needed: the file counts when you save it |
| `labwc --exit` | `luminus do end` |

## Keys

labwc writes `W-S-q`, and Luminus writes `super+shift+q`. `W` is `super`, `A` is `alt`, `C` is `ctrl` and `S` is
`shift`. Alt+Tab, Alt+F4, Alt+Space, Super+Enter, Super+D and Super with the arrows are there already. labwc fills the
screen with Super+A, and Luminus with Super+Up.

## Actions

| labwc | Luminus |
|---|---|
| `Execute` | `run` |
| `Close`, `Kill` | `close`, `kill` |
| `Exit`, `Reconfigure`, `None` | `end`, `reload`, `none` |
| `If`, `ForEach` | `if maximized then back else maximize`, `each program foot do hide` |
| `Focus`, `Unfocus` | `look pointer`, `look nowhere` |
| `Raise`, `Lower` | `raise`, `lower` |
| `Iconify` | `hide` |
| `ToggleMaximize`, `Maximize`, `UnMaximize` | `maximize`, `maximize on`, `maximize off` |
| The same with `direction` | `maximize across`, `maximize down` |
| `ToggleFullscreen`, `SetFullscreen`, `UnsetFullscreen` | `fullscreen`, `fullscreen on`, `fullscreen off` |
| `ToggleAlwaysOnTop`, `ToggleAlwaysOnBottom` | `on-top`, `on-bottom` |
| `ToggleOmnipresent` | `everywhere` |
| `ToggleDecorations`, `SetDecorations` | `title`, `title on`, `title off` |
| `Shade`, `Unshade` | `roll`, `unroll` |
| `ToggleShade` | `if rolled then unroll else roll` |
| `ToggleShowDesktop` | `show-desktop` |
| `NextWindow`, `PreviousWindow` | `windows next`, `windows previous` |
| The same with `workspace`, `output`, `identifier` | `windows all next`, `windows here next`, `windows same next` |
| `NextWindowImmediate`, `PreviousWindowImmediate` | `look next`, `look previous` |
| `Move`, `Resize` | `move`, `resize`, with the arrows |
| `MoveTo`, `ResizeTo` | `place 0 0`, `size 800x600` |
| `MoveRelative`, `ResizeRelative` | `go left 50`, `grow left 50`, `shrink left 50` |
| `MoveToEdge` | `go left`, and `go left far` past all windows |
| `GrowToEdge`, `ShrinkToEdge` | `grow left`, `shrink left` |
| `AutoPlace`, `MoveToCursor` | `place free`, `place pointer`, `place usual` |
| `FitToOutput` | `fit` |
| `SnapToEdge` | `fill left`, `fill up-right`. `snap left` is `SnapToEdge` with `combine` |
| `ToggleSnapToEdge` | `if filling left then back else fill left` |
| `UnSnap` | `back` |
| `GoToDesktop` | `workspace 2`, `workspace next`, `workspace next used`, `workspace last` |
| `SendToDesktop` | `workspace take 2`, and with `follow="no"` it is `workspace send 2` |
| `FocusOutput` | `screen go left`, `screen go HDMI-A-1` |
| `MoveToOutput` | `screen take left`, `screen take HDMI-A-1` |
| `VirtualOutputAdd`, `VirtualOutputRemove` | `screen add 1280x720`, `screen remove` |
| `ToggleKeybinds` | `all-keys` |
| `ToggleMagnify`, `ZoomIn`, `ZoomOut` | `zoom`, `zoom in`, `zoom out` |
| `HideCursor`, `WarpCursor` | `pointer hide`, `pointer window` or `pointer screen` |
| `ToggleScrollWheelEmulation`, and with `Enable` or `Disable` | `pointer scroll`, `pointer scroll on`, `pointer scroll off` |
| `ShowMenu` with the menu of the window | `menu`, when a desktop shows it |

These have no other name here:

| labwc | Why |
|---|---|
| `SnapToRegion`, `ToggleSnapToRegion` | There are no named regions. `size 30%x100%, place 0 0` puts a window anywhere |
| `ShowMenu` with another menu | Luminus writes no text, so it has no menus. Another program can show one, with `run` |
| `ToggleTearing` | Not there |
| `EnableTabletMouseEmulation`, and with `Disable` or `Toggle` | There are no settings for drawing tablets |
| `DebugToggleKeyStateIndicator` | Not there |

## Settings

| labwc | Luminus |
|---|---|
| `core/gap` | `gap` |
| `theme/cornerRadius` | `corners` |
| `theme/dropShadows` | `shadows` |
| `focus/followMouse` | `focus = pointer` |
| `focus/raiseOnFocus` and its delay | `focus raise`, in milliseconds |
| `keyboard/repeatRate`, `keyboard/repeatDelay` | `keyboard repeat`, `keyboard delay` |
| `keyboard/numlock` | `keyboard numbers` |
| `XKB_DEFAULT_LAYOUT` | `keyboard layout`. The variable works as well |
| `libinput/device`: `naturalScroll`, `leftHanded`, `tap`, `tapAndDrag` | `natural`, `left-handed`, `tap`, `drag` behind `touchpad` or `mouse` |
| `pointerSpeed` from -1.0 to 1.0 | `mouse speed` and `touchpad speed` from -100 to 100 |
| `accelProfile` with `flat` | `mouse even = yes`, `touchpad even = yes` |
| `scrollFactor` of 1.0 | `mouse scroll` and `touchpad scroll` of 100 |

For screens labwc needs a program such as `kanshi`. It works here as well, and so do lines such as `screen HDMI-A-1 =
scale 1.5` in the [settings](screens.md#size-scale-and-place).

## What you may miss

Luminus has no menu of the desktop, no text on titles, no themes, no named regions, no tearing, and no settings for
drawing tablets. It also has [no screenshots yet](problems.md#what-does-not-work-yet).
