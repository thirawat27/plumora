//! Fingers that go over a touchpad while a layer has the keyboard. The window manager leaves them to it then.

use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gesture_swipe_v1::{
    self, ZwpPointerGestureSwipeV1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gestures_v1::ZwpPointerGesturesV1;

use crate::pointer::{PointerEvent, Way};

/// So many points are a swipe, as for the window manager.
const FAR: f64 = 120.0;

/// How many fingers go over the touchpad now, and how far they have gone.
#[derive(Debug, Default)]
pub(crate) struct Swipe {
    device: Option<ZwpPointerGestureSwipeV1>,
    fingers: u32,
    gone: (f64, f64),
}

impl Swipe {
    /// The seat has another pointer, or none.
    pub(crate) fn follow<S>(
        &mut self,
        pointer: Option<&WlPointer>,
        all: Option<&ZwpPointerGesturesV1>,
        handle: &QueueHandle<S>,
    ) where
        S: Dispatch<ZwpPointerGestureSwipeV1, ()> + 'static,
    {
        if pointer.is_some() == self.device.is_some() {
            return;
        }
        if let Some(device) = self.device.take() {
            device.destroy();
        }
        self.device = pointer.zip(all).map(|(pointer, all)| all.get_swipe_gesture(pointer, handle, ()));
    }

    /// Says so once the fingers have left the touchpad.
    pub(crate) fn told(&mut self, event: zwp_pointer_gesture_swipe_v1::Event) -> Option<PointerEvent> {
        match event {
            zwp_pointer_gesture_swipe_v1::Event::Begin { fingers, .. } => {
                (self.fingers, self.gone) = (fingers, (0.0, 0.0));
            }
            zwp_pointer_gesture_swipe_v1::Event::Update { dx, dy, .. } => {
                self.gone = (self.gone.0 + dx, self.gone.1 + dy);
            }
            zwp_pointer_gesture_swipe_v1::Event::End { cancelled: 0, .. } => {
                return way(self.gone).map(|way| PointerEvent::Swiped { fingers: self.fingers, way });
            }
            _ => {}
        }
        None
    }
}

fn way((x, y): (f64, f64)) -> Option<Way> {
    let is_far = x.abs().max(y.abs()) >= FAR;
    is_far.then_some(match x.abs() > y.abs() {
        true if x < 0.0 => Way::Left,
        true => Way::Right,
        false if y < 0.0 => Way::Up,
        false => Way::Down,
    })
}

#[cfg(test)]
mod tests {
    use super::way;
    use crate::pointer::Way;

    #[test]
    fn a_swipe_goes_where_most_of_it_went() {
        assert_eq!(way((-130.0, 40.0)), Some(Way::Left));
        assert_eq!(way((130.0, -40.0)), Some(Way::Right));
        assert_eq!(way((90.0, -150.0)), Some(Way::Up));
        assert_eq!(way((0.0, 120.0)), Some(Way::Down));
        assert_eq!(way((100.0, 100.0)), None, "it was only a little");
    }
}
