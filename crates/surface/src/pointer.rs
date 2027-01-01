//! The mouse and the touchpad.

use wayland_client::protocol::wl_pointer::{self, Axis, ButtonState, WlPointer};
use wayland_client::protocol::wl_seat::{Capability, WlSeat};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{self, WpCursorShapeDeviceV1};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;

use crate::layer::LayerId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// Where fingers go over a touchpad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// What it does on a layer. Places are in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerEvent {
    /// Also when it comes.
    Moved(f32, f32),
    Left,
    Button {
        button: Button,
        down: bool,
    },
    /// To the right and down, in points.
    Scrolled(f32, f32),
    /// Fingers have gone over a touchpad.
    Swiped {
        fingers: u32,
        way: Way,
    },
}

/// What the pointer looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Arrow,
    /// Something can be clicked.
    Hand,
    Text,
    /// Something can be taken, or is held.
    Grab,
    Grabbing,
    /// An edge of a window can be pulled.
    Wider,
    Higher,
    /// The corner at the top left and that at the bottom right.
    Falling,
    Rising,
    /// A place can be chosen to the point.
    Cross,
}

#[derive(Debug, Default)]
pub(crate) struct Pointer {
    device: Option<WlPointer>,
    look: Option<WpCursorShapeDeviceV1>,
    /// The layer below it, and the number of the event with which it came there.
    on: Option<(LayerId, u32)>,
    shape: Option<Shape>,
    /// The number of the last click.
    pub(crate) click: Option<u32>,
    /// Since the last frame: a touchpad tells both directions after each other.
    scrolled: (f32, f32),
}

impl Pointer {
    pub(crate) fn set_shape(&mut self, shape: Shape) {
        let (Some((_, serial)), Some(look)) = (self.on, &self.look) else { return };
        // Every layer on which it comes begins anew.
        if self.shape.replace(shape) == Some(shape) {
            return;
        }
        look.set_shape(
            serial,
            match shape {
                Shape::Arrow => wp_cursor_shape_device_v1::Shape::Default,
                Shape::Hand => wp_cursor_shape_device_v1::Shape::Pointer,
                Shape::Text => wp_cursor_shape_device_v1::Shape::Text,
                Shape::Grab => wp_cursor_shape_device_v1::Shape::Grab,
                Shape::Grabbing => wp_cursor_shape_device_v1::Shape::Grabbing,
                Shape::Wider => wp_cursor_shape_device_v1::Shape::EwResize,
                Shape::Higher => wp_cursor_shape_device_v1::Shape::NsResize,
                Shape::Falling => wp_cursor_shape_device_v1::Shape::NwseResize,
                Shape::Rising => wp_cursor_shape_device_v1::Shape::NeswResize,
                Shape::Cross => wp_cursor_shape_device_v1::Shape::Crosshair,
            },
        );
    }

    pub(crate) fn device(&self) -> Option<&WlPointer> {
        self.device.as_ref()
    }

    /// The one below it.
    pub(crate) fn layer(&self) -> Option<LayerId> {
        self.on.map(|(id, _)| id)
    }

    /// The seat has a pointer, or has none any more.
    pub(crate) fn follow<S>(
        &mut self,
        seat: &WlSeat,
        has: Capability,
        shapes: Option<&WpCursorShapeManagerV1>,
        handle: &QueueHandle<S>,
    ) where
        S: Dispatch<WlPointer, ()> + Dispatch<WpCursorShapeDeviceV1, ()> + 'static,
    {
        if !has.contains(Capability::Pointer) {
            self.forget();
        } else if self.device.is_none() {
            let device = seat.get_pointer(handle, ());
            self.look = shapes.map(|shapes| shapes.get_pointer(&device, handle, ()));
            self.device = Some(device);
        }
    }

    /// What an event says, and for which layer. `layer_of` knows to which one a surface belongs.
    pub(crate) fn told(
        &mut self,
        event: wl_pointer::Event,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, PointerEvent)> {
        let told = match event {
            wl_pointer::Event::Enter { serial, surface, surface_x, surface_y } => {
                self.on = layer_of(&surface).map(|id| (id, serial));
                self.shape = None;
                PointerEvent::Moved(surface_x as f32, surface_y as f32)
            }
            wl_pointer::Event::Leave { .. } => return self.on.take().map(|(id, _)| (id, PointerEvent::Left)),
            wl_pointer::Event::Motion { surface_x, surface_y, .. } => {
                PointerEvent::Moved(surface_x as f32, surface_y as f32)
            }
            wl_pointer::Event::Button { serial, button, state: WEnum::Value(is), .. } => {
                self.click = (is == ButtonState::Pressed).then_some(serial).or(self.click);
                PointerEvent::Button { button: button_of(button)?, down: is == ButtonState::Pressed }
            }
            wl_pointer::Event::Axis { axis: WEnum::Value(axis), value, .. } => {
                match axis {
                    Axis::HorizontalScroll => self.scrolled.0 += value as f32,
                    _ => self.scrolled.1 += value as f32,
                }
                return None;
            }
            wl_pointer::Event::Frame if self.scrolled != (0.0, 0.0) => {
                let (right, down) = std::mem::take(&mut self.scrolled);
                PointerEvent::Scrolled(right, down)
            }
            _ => return None,
        };
        self.on.map(|(id, _)| (id, told))
    }

    fn forget(&mut self) {
        if let Some(look) = self.look.take() {
            look.destroy();
        }
        if let Some(device) = self.device.take() {
            device.release();
        }
        *self = Self::default();
    }
}

/// The buttons as the kernel numbers them, in linux/input-event-codes.h.
fn button_of(code: u32) -> Option<Button> {
    match code {
        0x110 => Some(Button::Left),
        0x111 => Some(Button::Right),
        0x112 => Some(Button::Middle),
        _ => None,
    }
}
