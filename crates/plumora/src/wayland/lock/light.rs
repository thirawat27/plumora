//! Whether the screens are dark, and the way to switch them on. The compositor lets only one program at a time do this
//! for a screen, and `plumora-idle` has to be able to switch them off. So it is asked for a moment only, when somebody comes.

use super::*;
use wayland_client::protocol::wl_callback;
use wayland_client::{Dispatch, QueueHandle, WEnum, delegate_noop};
use wayland_protocols_wlr::output_power_management::v1::client::zwlr_output_power_v1::{
    self as output_power, ZwlrOutputPowerV1,
};

/// Whoever goes on typing has seen the screen.
const REST: Duration = Duration::from_secs(2);

/// Which screens are off, in the order in which they were asked for.
struct Dark(Vec<bool>);

/// The question which screens are off, while nobody knows yet whether the desktop can be seen.
#[derive(Default)]
pub(super) struct Question {
    pub asked: Option<Vec<ZwlrOutputPowerV1>>,
    pub answered: Option<Instant>,
}

/// Comes after the answers about the screens.
struct Answered;

impl Lock {
    /// Asks which screens are off, once and only if one has not shown our picture in time.
    pub(super) fn ask_dark(&mut self, handle: &QueueHandle<Self>, now: Instant) {
        let is_late = self.locked.is_some_and(|since| since + MOMENT <= now);
        if self.is_told || self.dark.asked.is_some() || !is_late {
            return;
        }
        let ask = |power: &ZwlrOutputPowerManagerV1| {
            let late = self.screens.iter().filter(|screen| !screen.is_shown);
            late.map(|screen| power.get_output_power(&screen.output, handle, screen.number)).collect()
        };
        self.dark.asked = Some(self.power.as_ref().map(ask).unwrap_or_default());
        self.connection.display().sync(handle, Answered);
    }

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

impl Dispatch<ZwlrOutputPowerV1, u32> for Lock {
    fn event(
        lock: &mut Self,
        _: &ZwlrOutputPowerV1,
        event: output_power::Event,
        number: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let (output_power::Event::Mode { mode: WEnum::Value(mode) }, Some(screen)) =
            (event, lock.screen(*number))
        {
            screen.is_dark = mode == output_power::Mode::Off;
        }
    }
}

impl Dispatch<wl_callback::WlCallback, Answered> for Lock {
    fn event(
        lock: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &Answered,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Others want to switch the screens too.
        lock.dark.asked.iter_mut().flat_map(std::mem::take).for_each(|one| one.destroy());
        lock.dark.answered = Some(Instant::now());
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
