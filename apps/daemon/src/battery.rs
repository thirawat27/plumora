//! Says in time that the battery is nearly empty.

use std::sync::{Arc, Mutex, PoisonError};

use plumora_link::{Battery, Flow, State};
use plumora_notices::{Notices, Own};
use plumora_words::{Language, Words};

const TAG: &str = "battery";
/// In percent. From the second one on somebody hears it also when nobody wants to be disturbed.
const STEPS: [u8; 3] = [20, 10, 5];

pub struct Warner {
    notices: Arc<Notices>,
    words: Words,
    watch: Mutex<Watch>,
}

impl Warner {
    pub fn new(notices: Arc<Notices>) -> Self {
        Self { notices, words: Words::of(Language::of_session()), watch: Mutex::default() }
    }

    pub fn hear(&self, state: &State) {
        let State::Power(power) = state else { return };
        let news = self.watch.lock().unwrap_or_else(PoisonError::into_inner).look(power.battery);
        match news {
            News::None => {}
            News::Over => self.notices.take_back(TAG),
            News::Low { level, is_urgent } => {
                let level = level.to_string();
                let title = self.words.fill("The battery is at {level} %", &[("level", &level)]);
                let text = self.words.say("Plug the computer in, or save what is open.").to_string();
                let (tag, icon) = (TAG.to_string(), "battery-low".into());
                self.notices.ring(Own { tag, title, text, icon, is_urgent, ..Own::default() });
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum News {
    None,
    Low { level: u8, is_urgent: bool },
    Over,
}

/// How many of the steps somebody has heard of.
#[derive(Default)]
struct Watch(usize);

impl Watch {
    fn look(&mut self, battery: Option<Battery>) -> News {
        let Some(battery) = battery.filter(|battery| battery.flow == Flow::Drains) else {
            return if std::mem::take(&mut self.0) > 0 { News::Over } else { News::None };
        };
        let step = STEPS.iter().filter(|step| battery.level <= **step).count();
        if step <= self.0 {
            return News::None;
        }
        self.0 = step;
        News::Low { level: battery.level, is_urgent: step > 1 }
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::{Battery, Flow};

    use super::{News, Watch};

    #[test]
    fn each_step_is_said_once_until_somebody_plugs_it_in() {
        let mut watch = Watch::default();
        let mut at = |level, flow| watch.look(Some(Battery { level, flow, minutes: None, is_ups: false }));
        assert_eq!(at(21, Flow::Drains), News::None);
        assert_eq!(at(20, Flow::Drains), News::Low { level: 20, is_urgent: false });
        // It goes up and down a little.
        assert!([21, 20, 19].map(|level| at(level, Flow::Drains)) == [News::None, News::None, News::None]);
        assert_eq!(at(4, Flow::Drains), News::Low { level: 4, is_urgent: true });
        assert_eq!(at(3, Flow::Drains), News::None);
        assert_eq!(at(3, Flow::Fills), News::Over);
        assert_eq!(at(4, Flow::Fills), News::None);
        assert_eq!(at(4, Flow::Drains), News::Low { level: 4, is_urgent: true });
        assert_eq!(watch.look(None), News::Over);
        assert_eq!(watch.look(None), News::None);
    }
}
