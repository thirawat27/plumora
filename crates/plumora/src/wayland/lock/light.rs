//! Whether the screens are dark, and the way to switch them on. The compositor lets only one program at a time do this
//! for a screen, and `plumora-idle` has to be able to switch them off. So it is asked for a moment only, when somebody comes.

use super::*;
use wayland_client::{Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols_wlr::output_power_management::v1::client::zwlr_output_power_v1::{
    self as output_power, ZwlrOutputPowerV1,
};

/// Whoever goes on typing has seen the screen.
const REST: Duration = Duration::from_secs(2);

/// Which screens are off, in the order in which they were asked for.
struct Dark(Vec<bool>);

impl Lock {
    /// Switches the screens on if somebody comes after a rest. Whether all of them were off.
    pub(super) fn light(&mut self, now: Instant) -> bool {
        let last = self.seen.replace(now);
        if last.is_some_and(|last| now.saturating_duration_since(last) < REST) {
            return false;
        }
        let Some(power) = &self.power else { return false };
        // The answer comes at once, from a compositor that has just sent a key.
        let mut queue = self.connection.new_event_queue();
        let handle = queue.handle();
        let mut dark = Dark(vec![false; self.screens.len()]);
        let ask = |(index, screen): (usize, &Screen)| power.get_output_power(&screen.output, &handle, index);
        let all: Vec<ZwlrOutputPowerV1> = self.screens.iter().enumerate().map(ask).collect();
        if let Err(error) = queue.roundtrip(&mut dark) {
            eprintln!("nobody says whether the screens are off: {error}");
        }
        for (one, is_off) in all.iter().zip(&dark.0) {
            if *is_off {
                one.set_mode(output_power::Mode::On);
            }
            one.destroy();
        }
        !dark.0.is_empty() && dark.0.iter().all(|is_off| *is_off)
    }
}

impl Dispatch<ZwlrOutputPowerV1, usize> for Dark {
    fn event(
        dark: &mut Self,
        _: &ZwlrOutputPowerV1,
        event: output_power::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let (output_power::Event::Mode { mode: WEnum::Value(mode) }, Some(is_off)) =
            (event, dark.0.get_mut(*index))
        {
            *is_off = mode == output_power::Mode::Off;
        }
    }
}

delegate_noop!(Lock: ignore ZwlrOutputPowerManagerV1);
