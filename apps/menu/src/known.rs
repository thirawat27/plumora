//! What the daemon tells that matters for what is found.

use plumora_look::link::{State, Timer, Ways};
use plumora_look::words::to_say;

use crate::gone::Gone;

/// Whether something is on, or why nobody can turn it on or off here.
pub type Stand = Result<bool, &'static str>;

const NO_NETWORK: &str =
    to_say("Networks cannot be chosen here, because NetworkManager does not run on this computer.");
const NO_WIFI: &str = to_say("This computer has no Wi-Fi.");
const NOT_ALLOWED: &str = to_say("A switch at the computer keeps it off");
const NO_BLUETOOTH: &str = to_say("This computer has no Bluetooth.");
const NO_RADIO: &str = to_say("This computer has no radio");

#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    /// How somebody can leave now.
    pub ways: Ways,
    /// Those that run.
    pub timers: Vec<Timer>,
    /// The windows that were closed, the last one first.
    pub closed: Vec<Gone>,
    pub wifi: Stand,
    pub bluetooth: Stand,
    pub airplane: Stand,
    /// On what the computer plays, and whether that is silent.
    pub output: Option<(String, bool)>,
    /// Nobody wants to be disturbed now, perhaps only because of the hour.
    pub is_quiet: bool,
}

impl Default for Known {
    fn default() -> Self {
        Self {
            ways: Ways::default(),
            timers: Vec::new(),
            closed: Vec::new(),
            wifi: Err(NO_NETWORK),
            bluetooth: Err(NO_BLUETOOTH),
            airplane: Err(NO_RADIO),
            output: None,
            is_quiet: false,
        }
    }
}

impl Known {
    pub fn hear(&mut self, state: &State) {
        match state {
            State::Ways(ways) => self.ways = ways.clone(),
            State::Timers(timers) => self.timers.clone_from(timers),
            State::Network(network) => {
                self.wifi = match network.radio {
                    _ if !network.is_there => Err(NO_NETWORK),
                    None => Err(NO_WIFI),
                    Some(radio) if !radio.is_allowed => Err(NOT_ALLOWED),
                    Some(radio) => Ok(radio.is_on),
                }
            }
            State::Bluetooth(bluetooth) => {
                self.bluetooth = bluetooth.is_on.filter(|_| bluetooth.is_there).ok_or(NO_BLUETOOTH);
            }
            State::Airplane(is) => self.airplane = is.ok_or(NO_RADIO),
            State::Sound(sound) => {
                let chosen = sound.outputs.iter().find(|output| output.is_chosen);
                self.output = chosen.map(|output| (output.id.clone(), output.level.is_silent));
            }
            State::NoticeStand(stand) => self.is_quiet = stand.is_quiet,
            _ => {}
        }
    }
}
