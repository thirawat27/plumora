//! All radios off at once, as in an airplane, and afterwards as they were before. What was on is kept in a file, so that
//! a restart in between changes nothing.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use plumora_base::{complain, write_whole};
use plumora_link::{Act, BluetoothAct, NetworkAct, State};

/// The radios: whether each of them is on. Nothing for one that the computer does not have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Radios {
    wifi: Option<bool>,
    mobile: Option<bool>,
    bluetooth: Option<bool>,
}

impl Radios {
    const NAMES: [&'static str; 3] = ["wifi", "mobile", "bluetooth"];

    fn all(self) -> [Option<bool>; 3] {
        [self.wifi, self.mobile, self.bluetooth]
    }

    fn are_there(self) -> bool {
        self.all().iter().any(Option::is_some)
    }

    fn are_off(self) -> bool {
        !self.all().contains(&Some(true))
    }

    /// The names of those that are on.
    fn write(self) -> String {
        let on = Self::NAMES.iter().zip(self.all()).filter(|(_, is)| *is == Some(true));
        on.map(|(name, _)| format!("{name}\n")).collect()
    }

    fn read(text: &str) -> Self {
        let is = |name| Some(text.lines().any(|line| line == name));
        Self { wifi: is("wifi"), mobile: is("mobile"), bluetooth: is("bluetooth") }
    }
}

#[derive(Default)]
struct Known {
    now: Radios,
    /// How they were when somebody has turned all of them off.
    before: Option<Radios>,
    /// All of them have been off since then. One that is on after that ends it.
    were_off: bool,
    told: Option<Option<bool>>,
}

pub struct Airplane {
    place: PathBuf,
    known: Mutex<Known>,
    tell: Box<dyn Fn(State) + Send + Sync>,
}

impl Airplane {
    /// `tell` hears whether all radios are off, and nothing where there is none, whenever that changes.
    pub fn new(place: PathBuf, tell: impl Fn(State) + Send + Sync + 'static) -> Self {
        let before = match fs::read_to_string(&place) {
            Ok(text) => Some(Radios::read(&text)),
            Err(error) => {
                if error.kind() != ErrorKind::NotFound {
                    complain!("plumora-daemon: {} cannot be read: {error}", place.display());
                }
                None
            }
        };
        Self { place, known: Mutex::new(Known { before, ..Known::default() }), tell: Box::new(tell) }
    }

    pub fn hear(&self, state: &State) {
        self.change(|known| match state {
            State::Network(network) => {
                known.now.wifi = network.radio.map(|radio| radio.is_on);
                known.now.mobile = network.mobile;
            }
            State::Bluetooth(bluetooth) => known.now.bluetooth = bluetooth.is_on,
            _ => {}
        });
    }

    /// What has to be done for it. Without a word it becomes what it is not now.
    pub fn turn(&self, is_on: Option<bool>) -> Result<Vec<Act>, String> {
        let mut acts = Err("there is no radio in this computer".to_string());
        self.change(|known| {
            if !known.now.are_there() {
                return;
            }
            let is = known.before.is_some() && known.now.are_off();
            let turns = is_on.unwrap_or(!is);
            let on = match (turns, known.before) {
                (true, _) if is => Radios::default(),
                (true, _) => {
                    known.were_off = known.now.are_off();
                    known.before = Some(known.now);
                    Radios { wifi: Some(false), mobile: Some(false), bluetooth: Some(false) }
                }
                // When nothing was on before, somebody who wants to go online still means something by it.
                (false, before) if known.now.are_off() => {
                    known.before = None;
                    let all = Radios { wifi: Some(true), mobile: Some(true), bluetooth: Some(true) };
                    before.filter(|before| !before.are_off()).unwrap_or(all)
                }
                (false, _) => {
                    known.before = None;
                    Radios::default()
                }
            };
            self.keep(known.before);
            acts = Ok(acts_for(known.now, on));
        });
        acts
    }

    fn change(&self, change: impl FnOnce(&mut Known)) {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut known);
        if known.before.is_some() && known.now.are_there() {
            if known.now.are_off() {
                known.were_off = true;
            } else if known.were_off {
                known.before = None;
                self.keep(None);
            }
        }
        let is = known.now.are_there().then(|| known.before.is_some() && known.now.are_off());
        if known.told != Some(is) {
            known.told = Some(is);
            (self.tell)(State::Airplane(is));
        }
    }

    fn keep(&self, before: Option<Radios>) {
        let kept = match before {
            Some(before) => write_whole(&self.place, before.write().as_bytes()),
            None => match fs::remove_file(&self.place) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            },
        };
        if let Err(error) = kept {
            complain!("plumora-daemon: {} cannot be written: {error}", self.place.display());
        }
    }
}

/// Only for those that the computer has and that are not so already.
fn acts_for(now: Radios, wanted: Radios) -> Vec<Act> {
    let new = |now: Option<bool>, wanted: Option<bool>| wanted.filter(|wanted| now == Some(!wanted));
    let wifi = new(now.wifi, wanted.wifi).map(|is| Act::Network(NetworkAct::Radio(is)));
    let mobile = new(now.mobile, wanted.mobile).map(|is| Act::Network(NetworkAct::Mobile(is)));
    let bluetooth = new(now.bluetooth, wanted.bluetooth).map(|is| Act::Bluetooth(BluetoothAct::Radio(is)));
    [wifi, mobile, bluetooth].into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, channel};

    use plumora_link::{Act, Bluetooth, BluetoothAct, Network, NetworkAct, Radio, State};

    use super::Airplane;

    struct Trial {
        place: PathBuf,
        all: Airplane,
        told: Receiver<State>,
    }

    impl Trial {
        fn new(name: &str) -> Self {
            let place = std::env::temp_dir().join(format!("plumora-airplane-{name}-{}", std::process::id()));
            Self::at(place)
        }

        fn at(place: PathBuf) -> Self {
            let (says, told) = channel();
            let says = std::sync::Mutex::new(says);
            let all = Airplane::new(place.clone(), move |state| says.lock().unwrap().send(state).unwrap());
            Self { place, all, told }
        }

        fn are(&self, wifi: bool, bluetooth: bool) {
            let radio = Some(Radio { is_on: wifi, is_allowed: true });
            self.all.hear(&State::Network(Network { radio, ..Network::default() }));
            self.all.hear(&State::Bluetooth(Bluetooth { is_on: Some(bluetooth), ..Bluetooth::default() }));
        }

        fn last(&self) -> Option<State> {
            self.told.try_iter().last()
        }
    }

    const fn wifi(is: bool) -> Act {
        Act::Network(NetworkAct::Radio(is))
    }

    const fn bluetooth(is: bool) -> Act {
        Act::Bluetooth(BluetoothAct::Radio(is))
    }

    fn is(is: bool) -> Option<State> {
        Some(State::Airplane(Some(is)))
    }

    #[test]
    fn afterwards_all_is_as_before() {
        let trial = Trial::new("before");
        trial.are(true, false);
        assert_eq!(trial.last(), is(false));
        assert_eq!(trial.all.turn(Some(true)), Ok(vec![wifi(false)]));
        assert_eq!(trial.last(), None, "the radio is still on");
        trial.are(false, false);
        assert_eq!(trial.last(), is(true));
        // The daemon starts again in between.
        let trial = Trial::at(trial.place);
        trial.are(false, false);
        assert_eq!(trial.last(), is(true));
        assert_eq!(trial.all.turn(None), Ok(vec![wifi(true)]), "Bluetooth was off before, too");
        assert_eq!(trial.last(), is(false));
        assert!(!trial.place.exists());
    }

    #[test]
    fn one_that_is_turned_on_ends_it() {
        let trial = Trial::new("one");
        trial.are(true, true);
        assert_eq!(trial.all.turn(None), Ok(vec![wifi(false), bluetooth(false)]));
        trial.are(false, false);
        assert_eq!(trial.last(), is(true));
        trial.are(true, false);
        assert_eq!(trial.last(), is(false));
        trial.are(false, false);
        assert_eq!(trial.last(), None, "somebody has only turned off that one");
    }

    #[test]
    fn without_a_radio_there_is_nothing_to_turn() {
        let trial = Trial::new("none");
        assert!(trial.all.turn(None).is_err());
        trial.all.hear(&State::Network(Network::default()));
        assert_eq!(trial.last(), Some(State::Airplane(None)));
    }

    #[test]
    fn whoever_had_all_of_them_off_gets_all_of_them() {
        let trial = Trial::new("all");
        trial.are(false, false);
        assert_eq!(trial.all.turn(Some(true)), Ok(vec![]));
        assert_eq!(trial.last(), is(true));
        assert_eq!(trial.all.turn(Some(false)), Ok(vec![wifi(true), bluetooth(true)]));
    }
}
