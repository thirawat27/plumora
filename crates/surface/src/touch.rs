//! A finger on a touch screen. Only the first one counts, but on a keyboard the last.

use wayland_client::protocol::wl_seat::{Capability, WlSeat};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::wl_touch::{self, WlTouch};
use wayland_client::{Dispatch, QueueHandle};

use crate::layer::LayerId;

/// What it does on the layer on which it came down. Places are in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TouchEvent {
    Down(f32, f32),
    Moved(f32, f32),
    Up,
    /// The window manager needs it for something else, such as moving a window.
    Canceled,
}

#[derive(Debug, Default)]
pub(crate) struct Touch {
    device: Option<WlTouch>,
    /// With the number of the finger.
    on: Option<(i32, LayerId)>,
    /// The next finger may come down before this one is lifted.
    rolls: bool,
}

impl Touch {
    /// The seat has a touch screen, or has none any more.
    pub(crate) fn follow<S>(&mut self, seat: &WlSeat, has: Capability, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlTouch, ()> + 'static,
    {
        if !has.contains(Capability::Touch) {
            if let Some(device) = self.device.take() {
                device.release();
            }
            self.on = None;
        } else if self.device.is_none() {
            self.device = Some(seat.get_touch(handle, ()));
        }
    }

    pub(crate) fn roll(&mut self, is: bool) {
        self.rolls = is;
    }

    /// Whoever types fast has the next finger down before the last is up. The next one counts from then on, and this is
    /// the end of the last. The event itself has to be told after it.
    pub(crate) fn rolled(
        &mut self,
        event: &wl_touch::Event,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, TouchEvent)> {
        let wl_touch::Event::Down { surface, .. } = event else { return None };
        let on = self.on.take_if(|(_, on)| self.rolls && layer_of(surface) == Some(*on));
        on.map(|(_, layer)| (layer, TouchEvent::Up))
    }

    /// What an event says, and for which layer. `layer_of` knows to which one a surface belongs.
    pub(crate) fn told(
        &mut self,
        event: wl_touch::Event,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, TouchEvent)> {
        match event {
            wl_touch::Event::Down { surface, id, x, y, .. } if self.on.is_none() => {
                let layer = layer_of(&surface)?;
                self.on = Some((id, layer));
                Some((layer, TouchEvent::Down(x as f32, y as f32)))
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                let (_, layer) = self.on.filter(|(first, _)| *first == id)?;
                Some((layer, TouchEvent::Moved(x as f32, y as f32)))
            }
            wl_touch::Event::Up { id, .. } => {
                let (_, layer) = self.on.take_if(|(first, _)| *first == id)?;
                Some((layer, TouchEvent::Up))
            }
            wl_touch::Event::Cancel => Some((self.on.take()?.1, TouchEvent::Canceled)),
            _ => None,
        }
    }

    /// The window manager has it now, and says nothing about it any more.
    pub(crate) fn let_go(&mut self) {
        self.on = None;
    }
}

#[cfg(test)]
mod tests {
    use wayland_client::protocol::wl_touch::Event;

    use super::{Touch, TouchEvent};
    use crate::layer::LayerId;

    #[test]
    fn only_the_first_finger_counts() {
        let layer = LayerId::default();
        let mut touch = Touch { on: Some((3, layer)), ..Touch::default() };
        let mut told = |event| touch.told(event, |_| None);
        let moved = |id| Event::Motion { time: 0, id, x: 5.0, y: 6.0 };
        assert_eq!(told(moved(4)), None);
        assert_eq!(told(moved(3)), Some((layer, TouchEvent::Moved(5.0, 6.0))));
        assert_eq!(told(Event::Up { serial: 1, time: 0, id: 4 }), None);
        assert_eq!(told(Event::Up { serial: 1, time: 0, id: 3 }), Some((layer, TouchEvent::Up)));
        assert_eq!((told(moved(3)), told(Event::Cancel)), (None, None));
    }
}
