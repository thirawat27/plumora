//! What is heard when something happens.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_link::{Battery, Flow, Notice, State, Weight};
use plumora_sound::{Chime, play_once};

/// Who pulls at how loud it is hears it when that is done.
const SETTLED: Duration = Duration::from_millis(200);

pub struct Chimes {
    ears: Mutex<Ears>,
    plays: Mutex<Sender<Chime>>,
    is_on: Arc<AtomicBool>,
}

impl Chimes {
    pub fn start() -> Self {
        let (plays, heard) = channel();
        let is_on = Arc::<AtomicBool>::default();
        let shared = Arc::clone(&is_on);
        thread::spawn(move || run(&heard, &shared));
        Self { ears: Mutex::default(), plays: Mutex::new(plays), is_on }
    }

    pub fn set(&self, is_on: bool) {
        self.is_on.store(is_on, Ordering::Relaxed);
    }

    pub fn hear(&self, state: &State) {
        let chime = self.ears.lock().unwrap_or_else(PoisonError::into_inner).hear(state);
        if let Some(chime) = chime {
            let _ = self.plays.lock().unwrap_or_else(PoisonError::into_inner).send(chime);
        }
    }
}

/// One after the other. What comes while one is heard is not heard later, when nobody knows any more what it was for.
fn run(heard: &Receiver<Chime>, is_on: &AtomicBool) {
    while let Ok(mut chime) = heard.recv() {
        while chime == Chime::Volume {
            match heard.recv_timeout(SETTLED) {
                Ok(next) => chime = next,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if is_on.load(Ordering::Relaxed)
            && let Err(error) = play_once(None, chime)
        {
            complain!("plumora-daemon: nobody hears the {chime:?}: {error}");
        }
        while heard.try_recv().is_ok() {}
    }
}

/// What was before, to hear only what is new.
#[derive(Default)]
struct Ears {
    popups: Vec<(u32, u32)>,
    flow: Option<Flow>,
    /// Of the device that plays, and how loud it is.
    loud: Option<(String, u16)>,
    /// Without a server for the sound there is nothing to hear, and no reason to say so each time.
    can_play: bool,
}

impl Ears {
    fn hear(&mut self, state: &State) -> Option<Chime> {
        let chime = match state {
            State::Popups(popups) => self.popups(popups),
            State::Power(power) => self.power(power.battery),
            State::Sound(sound) => {
                let output = sound.outputs.iter().find(|device| device.is_chosen);
                self.can_play = output.is_some();
                let loud = output.map(|device| (device.id.clone(), device.level.loud));
                let before = std::mem::replace(&mut self.loud, loud);
                let is_louder = matches!((&before, &self.loud), (Some(a), Some(b)) if a.0 == b.0 && a.1 != b.1);
                // Who hears music hears how loud it is.
                (is_louder && sound.players.is_empty()).then_some(Chime::Volume)
            }
            _ => None,
        };
        chime.filter(|_| self.can_play)
    }

    fn popups(&mut self, popups: &[Notice]) -> Option<Chime> {
        let now = popups.iter().map(|notice| (notice.number, notice.turn)).collect();
        let before = std::mem::replace(&mut self.popups, now);
        // One that only tells how far something is stays quiet after the first time.
        let is_new = |notice: &&Notice| match notice.done {
            Some(_) => before.iter().all(|(number, _)| *number != notice.number),
            None => !before.contains(&(notice.number, notice.turn)),
        };
        let news: Vec<_> = popups.iter().filter(is_new).filter(|notice| !notice.is_silent).collect();
        let is_urgent = news.iter().any(|notice| notice.weight == Weight::Urgent);
        (!news.is_empty()).then_some(if is_urgent { Chime::Urgent } else { Chime::Message })
    }

    fn power(&mut self, battery: Option<Battery>) -> Option<Chime> {
        let before = std::mem::replace(&mut self.flow, battery.map(|battery| battery.flow))?;
        match (before == Flow::Drains, self.flow? == Flow::Drains) {
            (true, false) => Some(Chime::Plugged),
            (false, true) => Some(Chime::Unplugged),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::{Battery, Device, Flow, Level, Notice, Power, Sound, State, Weight};
    use plumora_sound::Chime;

    use super::Ears;

    fn loud(id: &str, loud: u16) -> State {
        let level = Level { loud, is_silent: false };
        let device = Device { id: id.into(), name: id.into(), level, is_chosen: true };
        State::Sound(Sound { outputs: vec![device], ..Sound::default() })
    }

    fn popup(number: u32, turn: u32) -> Notice {
        Notice { number, turn, ..Notice::default() }
    }

    fn with_sound() -> Ears {
        let mut ears = Ears::default();
        assert_eq!(ears.hear(&loud("a", 50)), None);
        ears
    }

    #[test]
    fn a_message_is_heard_once() {
        assert_eq!(Ears::default().hear(&State::Popups(vec![popup(1, 1)])), None, "nothing plays it");
        let mut ears = with_sound();
        let mut hear = |popups| ears.hear(&State::Popups(popups));
        assert_eq!(hear(vec![popup(1, 1)]), Some(Chime::Message));
        assert_eq!(hear(vec![popup(1, 1)]), None);
        assert_eq!(hear(vec![popup(1, 2)]), Some(Chime::Message));
        assert_eq!(hear(vec![Notice { is_silent: true, ..popup(2, 1) }]), None);
        let urgent = Notice { weight: Weight::Urgent, ..popup(3, 1) };
        assert_eq!(hear(vec![popup(4, 1), urgent]), Some(Chime::Urgent));
        let done = |turn, done| vec![Notice { done: Some(done), ..popup(5, turn) }];
        assert_eq!([hear(done(1, 10)), hear(done(2, 20))], [Some(Chime::Message), None]);
    }

    #[test]
    fn the_charger_is_heard_but_not_the_first_look() {
        let mut ears = with_sound();
        let mut hear = |flow| {
            let battery = Some(Battery { level: 50, flow, minutes: None, is_ups: false });
            ears.hear(&State::Power(Power { battery, ..Power::default() }))
        };
        assert_eq!(hear(Flow::Drains), None);
        assert_eq!(hear(Flow::Fills), Some(Chime::Plugged));
        assert_eq!(hear(Flow::Fills), None);
        assert_eq!(hear(Flow::Drains), Some(Chime::Unplugged));
    }

    #[test]
    fn another_volume_is_heard_but_not_another_device() {
        let mut ears = with_sound();
        assert_eq!(ears.hear(&loud("a", 60)), Some(Chime::Volume));
        assert_eq!(ears.hear(&loud("a", 60)), None);
        assert_eq!(ears.hear(&loud("b", 20)), None);
    }
}
