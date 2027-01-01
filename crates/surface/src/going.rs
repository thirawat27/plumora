//! Layers that are closed, and fade away. Nobody draws them any more: the window manager shows their last picture, less of
//! it each time.

use std::sync::Arc;
use std::time::{Duration, Instant};

use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::alpha_modifier::v1::client::wp_alpha_modifier_surface_v1::WpAlphaModifierSurfaceV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::KeyboardInteractivity;

use crate::globals::Globals;
use crate::target::{Objects, Role};

/// Shorter than it takes to come: who closes something wants to go on.
const GOES: Duration = Duration::from_millis(140);
const STEP: Duration = Duration::from_millis(12);

#[derive(Debug)]
struct Goes {
    /// Before the surface, which it belongs to.
    alpha: WpAlphaModifierSurfaceV1,
    objects: Arc<Objects>,
    since: Instant,
}

impl Drop for Goes {
    fn drop(&mut self) {
        self.alpha.destroy();
    }
}

#[derive(Debug, Default)]
pub(crate) struct Going {
    all: Vec<Goes>,
    next: Option<Instant>,
}

impl Going {
    /// From now on it takes no keys and no clicks. Without the protocol it is gone at once, as it is without a picture.
    pub(crate) fn add<S>(&mut self, objects: Arc<Objects>, globals: &Globals, handle: &QueueHandle<S>)
    where
        S: Dispatch<WlRegion, ()> + Dispatch<WpAlphaModifierSurfaceV1, ()> + 'static,
    {
        let (Role::Layer(layer), Some(alphas)) = (&objects.role, &globals.alphas) else { return };
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        let nowhere = globals.compositor.create_region(handle, ());
        objects.surface.set_input_region(Some(&nowhere));
        nowhere.destroy();
        let alpha = alphas.get_surface(&objects.surface, handle, ());
        objects.surface.commit();
        let now = Instant::now();
        self.all.push(Goes { alpha, objects, since: now });
        self.next = Some(now);
    }

    pub(crate) fn due(&self) -> Option<Instant> {
        self.next
    }

    pub(crate) fn go_on(&mut self, now: Instant) {
        if self.next.is_none_or(|next| next > now) {
            return;
        }
        self.all.retain(|goes| {
            let Some(left) = left(now.saturating_duration_since(goes.since)) else { return false };
            goes.alpha.set_multiplier(left);
            goes.objects.surface.commit();
            true
        });
        self.next = (!self.all.is_empty()).then(|| now + STEP);
    }

    /// Such as before a picture of the screen is taken, which is not to show them.
    pub(crate) fn end(&mut self) {
        *self = Self::default();
    }
}

/// How much of it is still seen, of all that the protocol can tell. Nothing at its end.
fn left(since: Duration) -> Option<u32> {
    let part = since.as_secs_f64() / GOES.as_secs_f64();
    (part < 1.0).then(|| ((1.0 - part).powi(2) * f64::from(u32::MAX)) as u32)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{GOES, left};

    #[test]
    fn what_goes_is_seen_less_and_less_until_it_is_gone() {
        assert_eq!(left(Duration::ZERO), Some(u32::MAX));
        let steps: Vec<_> = (0..10).map(|step| left(GOES * step / 10).unwrap_or_default()).collect();
        assert!(steps.windows(2).all(|two| two[0] > two[1]), "{steps:?}");
        assert_eq!(left(GOES), None);
    }
}
