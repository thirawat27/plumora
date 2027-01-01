//! Takes the events of Wayland and passes them on to whom they concern.

use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::wl_callback::{self, WlCallback};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_keyboard::{self, KeyState, WlKeyboard};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_pointer::{self, ButtonState, WlPointer};
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_surface::{self, WlSurface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::{
    self, Capability, ExtBackgroundEffectManagerV1,
};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::alpha_modifier::v1::client::wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1;
use wayland_protocols::wp::alpha_modifier::v1::client::wp_alpha_modifier_v1::WpAlphaModifierV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::WpCursorShapeDeviceV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_v1::{self, WpFractionalScaleV1};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gesture_swipe_v1::{
    self, ZwpPointerGestureSwipeV1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gestures_v1::ZwpPointerGesturesV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_decoration_manager_v1::ZxdgDecorationManagerV1;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1;
use wayland_protocols::xdg::shell::client::xdg_popup::{self, XdgPopup};
use wayland_protocols::xdg::shell::client::xdg_positioner::XdgPositioner;
use wayland_protocols::xdg::shell::client::xdg_surface::{self, XdgSurface};
use wayland_protocols::xdg::shell::client::xdg_toplevel::{self, XdgToplevel};
use wayland_protocols::xdg::shell::client::xdg_wm_base::{self, XdgWmBase};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{self, ZwlrLayerSurfaceV1};

use crate::captures::Captures;
use crate::carrying::{CarryEvent, Carrying};
use crate::clipboard::Clipboard;
use crate::gestures::Swipe;
use crate::globals::Globals;
use crate::going::Going;
use crate::keyboard::{KeyAgain, KeyEvent, Keyboard};
use crate::layer::{LayerId, Layers};
use crate::method::{Method, Written};
use crate::own;
use crate::pointer::{Pointer, PointerEvent};
use crate::screens::{ScreenId, Screens};
use crate::spaces::Spaces;
use crate::times::Times;
use crate::touch::{Touch, TouchEvent};
use crate::windows::{MenuWanted, WindowId, Windows};
use crate::writer::Writer;

/// Of a program that wants to lock the screens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stand {
    #[default]
    Waits,
    /// Nobody sees anything else any more.
    Locked,
    /// Another program has locked them.
    Refused,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// One has come or gone.
    Screens,
    /// A layer has another size or scale, or its first one. It has to be drawn.
    Resized(LayerId),
    /// The picture that was drawn after [`ask_for_frame`](crate::Client::ask_for_frame) is seen, and it is time for the next one.
    Frame(LayerId),
    /// The window manager does not show it any more, such as when its screen has gone.
    Closed(LayerId),
    Pointer(LayerId, PointerEvent),
    Touch(LayerId, TouchEvent),
    Key(LayerId, KeyEvent),
    /// An input method has written something.
    Written(LayerId, Written),
    /// Whether somebody writes in any program now, after [`follow_writing`](crate::Client::follow_writing).
    Writes(bool),
    /// About files that somebody pulls away: see [`carry`](crate::Client::carry).
    Carried(LayerId, CarryEvent),
    /// Files of another program were let go over this layer: [`brought`](crate::Client::brought) has them.
    Brought(LayerId),
    /// The text that this layer has asked for is there: [`pasted`](crate::Client::pasted) has it.
    Pasted(LayerId),
    /// The same with files: [`pasted_files`](crate::Client::pasted_files) has them.
    PastedFiles(LayerId),
    /// Something about [`windows`](crate::Client::windows) is new.
    Windows,
    /// Somebody chooses a window while Alt is held, another one than before, or no longer:
    /// [`choosing`](crate::Client::choosing) has it.
    Choosing,
    /// Somebody wants the menu of a window.
    WindowMenu(MenuWanted),
    /// There is a new [`picture`](crate::Client::picture) of a window.
    Picture(WindowId),
    /// Something about [`spaces`](crate::Client::spaces) is new.
    Spaces,
    /// The answer to [`ask_for_times`](crate::Client::ask_for_times): [`times`](crate::Client::times) has it.
    Times,
    /// The window manager blurs again, or not any more, such as when that took too long.
    Blur,
    /// The screens are [locked](crate::Client::lock), and nobody sees anything else any more.
    Locked,
    /// They are not, because another program has locked them.
    Refused,
    /// Somebody wants the menu, mostly by the key with the logo. Only after
    /// [`follow_windows`](crate::Client::follow_windows), or while a layer has the keyboard.
    Menu,
    /// A key asks the desktop for something else, by the name that somebody has given it in the settings.
    Asked(String),
}

/// What the events of Wayland change. Each part belongs to the module that knows it, and hears of them from here.
#[derive(Debug)]
pub(crate) struct State {
    pub(crate) globals: Globals,
    pub(crate) screens: Screens,
    pub(crate) layers: Layers,
    pub(crate) going: Going,
    pub(crate) pointer: Pointer,
    pub(crate) swipe: Swipe,
    pub(crate) keyboard: Keyboard,
    pub(crate) touch: Touch,
    pub(crate) method: Method,
    pub(crate) writer: Writer,
    pub(crate) windows: Windows,
    pub(crate) times: Times,
    pub(crate) spaces: Spaces,
    pub(crate) captures: Captures,
    pub(crate) clipboard: Clipboard,
    pub(crate) carrying: Carrying,
    /// The number of the last click, touch or key.
    pub(crate) last: Option<u32>,
    pub(crate) can_blur: bool,
    pub(crate) lock: Stand,
    /// The last word that lets a window come to the front.
    pub(crate) pass: Option<String>,
    pub(crate) events: Vec<Event>,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, .. } if interface == WlOutput::interface().name => {
                state.screens.add(registry, name, state.globals.sizes.as_ref(), handle);
            }
            wl_registry::Event::GlobalRemove { name } if state.screens.remove(name) => {
                state.events.push(Event::Screens);
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ScreenId> for State {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        id: &ScreenId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            state.screens.set_name(*id, name);
            state.events.push(Event::Screens);
        }
    }
}

impl Dispatch<ZxdgOutputV1, ScreenId> for State {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        id: &ScreenId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_output_v1::Event::LogicalPosition { x, y } = event {
            state.screens.set_place(*id, (x, y));
        }
        if let zxdg_output_v1::Event::LogicalSize { width, height } = event
            && state.screens.set_size(*id, (width.max(0).unsigned_abs(), height.max(0).unsigned_abs()))
        {
            state.events.push(Event::Screens);
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, LayerId> for State {
    fn event(
        state: &mut Self,
        role: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                role.ack_configure(serial);
                if state.layers.set_size(*id, (width, height)) {
                    state.events.push(Event::Resized(*id));
                }
            }
            zwlr_layer_surface_v1::Event::Closed => state.events.push(Event::Closed(*id)),
            _ => {}
        }
    }
}

impl Dispatch<XdgSurface, LayerId> for State {
    fn event(
        state: &mut Self,
        surface: &XdgSurface,
        event: xdg_surface::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            // Also one that only moves counts with its next picture.
            state.events.push(Event::Resized(*id));
        }
    }
}

impl Dispatch<XdgPopup, LayerId> for State {
    fn event(
        state: &mut Self,
        _: &XdgPopup,
        event: xdg_popup::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_popup::Event::Configure { width, height, .. } => {
                state.layers.set_size(*id, (width.unsigned_abs(), height.unsigned_abs()));
            }
            xdg_popup::Event::PopupDone => state.events.push(Event::Closed(*id)),
            _ => {}
        }
    }
}

impl Dispatch<XdgToplevel, LayerId> for State {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, states } => {
                own::configured(&mut state.layers, *id, (width, height), &states);
            }
            xdg_toplevel::Event::Close => state.events.push(Event::Closed(*id)),
            _ => {}
        }
    }
}

impl Dispatch<XdgWmBase, ()> for State {
    fn event(
        _: &mut Self,
        shell: &XdgWmBase,
        event: xdg_wm_base::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<WpFractionalScaleV1, LayerId> for State {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let wp_fractional_scale_v1::Event::PreferredScale { scale } = event else { return };
        if state.layers.set_scale(*id, scale) {
            state.events.push(Event::Resized(*id));
        }
    }
}

impl Dispatch<WlCallback, KeyAgain> for State {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        which: &KeyAgain,
        connection: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if !matches!(event, wl_callback::Event::Done { .. }) {
            return;
        }
        match which {
            KeyAgain::First => {
                connection.display().sync(handle, KeyAgain::Second);
            }
            KeyAgain::Second => {
                if let Some((id, told)) = state.keyboard.again(std::time::Instant::now()) {
                    state.events.push(Event::Key(state.layers.keys_for(id), told));
                }
            }
        }
    }
}

impl Dispatch<WlCallback, LayerId> for State {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        _: wl_callback::Event,
        id: &LayerId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.events.push(Event::Frame(*id));
    }
}

impl Dispatch<WlSurface, ()> for State {
    // Its scale comes from `WpFractionalScaleV1`, and nobody asks on which screen it is.
    fn event(_: &mut Self, _: &WlSurface, _: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(has) } = event {
            state.pointer.follow(seat, has, state.globals.shapes.as_ref(), handle);
            state.swipe.follow(state.pointer.device(), state.globals.gestures.as_ref(), handle);
            state.keyboard.follow(seat, has, handle);
            state.touch.follow(seat, has, handle);
        }
    }
}

impl Dispatch<ZwpPointerGestureSwipeV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpPointerGestureSwipeV1,
        event: zwp_pointer_gesture_swipe_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some((id, told)) = state.pointer.layer().zip(state.swipe.told(event)) {
            state.events.push(Event::Pointer(id, told));
        }
    }
}

impl Dispatch<WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_pointer::Event::Button { serial, state: WEnum::Value(ButtonState::Pressed), .. } = event {
            state.last = Some(serial);
        }
        if let Some((id, told)) = state.pointer.told(event, |surface| state.layers.of(surface)) {
            state.events.push(Event::Pointer(id, told));
        }
    }
}

impl Dispatch<WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key { serial, state: WEnum::Value(KeyState::Pressed), .. } = event {
            state.last = Some(serial);
        }
        if let Some((id, told)) = state.keyboard.told(event, |surface| state.layers.of(surface)) {
            state.events.push(Event::Key(state.layers.keys_for(id), told));
        }
        if state.keyboard.was_tapped() {
            state.events.push(Event::Menu);
        }
    }
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags: WEnum::Value(able) } = event {
            let can_blur = able.contains(Capability::Blur);
            if std::mem::replace(&mut state.can_blur, can_blur) != can_blur {
                state.events.push(Event::Blur);
            }
        }
    }
}

delegate_noop!(State: WlCompositor);
delegate_noop!(State: WlRegion);
delegate_noop!(State: WpAlphaModifierV1);
delegate_noop!(State: WpAlphaModifierSurfaceV1);
delegate_noop!(State: ignore ZxdgOutputManagerV1);
delegate_noop!(State: XdgPositioner);
delegate_noop!(State: ZxdgDecorationManagerV1);
delegate_noop!(State: ignore ZxdgToplevelDecorationV1);
delegate_noop!(State: ZwlrLayerShellV1);
delegate_noop!(State: WpViewporter);
delegate_noop!(State: WpViewport);
delegate_noop!(State: WpFractionalScaleManagerV1);
delegate_noop!(State: WpCursorShapeManagerV1);
delegate_noop!(State: ZwpPointerGesturesV1);
delegate_noop!(State: WpCursorShapeDeviceV1);
delegate_noop!(State: ExtBackgroundEffectSurfaceV1);
delegate_noop!(State: ZwpKeyboardShortcutsInhibitManagerV1);
delegate_noop!(State: ignore ZwpKeyboardShortcutsInhibitorV1);
