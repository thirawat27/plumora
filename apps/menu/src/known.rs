//! What the daemon tells that matters for what is found.

use plumora_look::link::{State, Timer, Ways};

/// How somebody can leave now, and the timers that run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    pub ways: Ways,
    pub timers: Vec<Timer>,
}

impl Known {
    pub fn hear(&mut self, state: &State) {
        match state {
            State::Ways(ways) => self.ways = ways.clone(),
            State::Timers(timers) => self.timers.clone_from(timers),
            _ => {}
        }
    }
}
