//! Changes what somebody wants to be otherwise in a Wi-Fi network that they know, such as the sound in the office. Each
//! time the computer comes into another network it does so once, and a notice says what, with a way back.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use std::{fs, thread};

use plumora_base::complain;
use plumora_link::{Act, Button, Network, Sound, SoundAct, Source, Stand, State, Way};
use plumora_notices::{Notices, Own};
use plumora_settings::{NETWORK_PLACES, NetworkPlace, PROGRAM_SETS, ProgramSet, QUIET, Settings};
use plumora_words::{Language, Words, to_say};

use crate::starter;

const TAG: &str = "place";
/// The button that puts it back.
const BACK: &str = "back";
/// A headset in the room, or the screen with its speakers, needs a moment until it is there as well.
const SETTLE: Duration = Duration::from_secs(4);

/// What can be done, and undone.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Does {
    Act(Act),
    Printer(String),
    Start(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    /// In English, with a place for the name.
    text: &'static str,
    name: String,
    does: Vec<Does>,
    /// Nothing for what stays.
    back: Vec<Does>,
}

enum Told {
    Look,
    Back,
    /// Somebody has seen it, and wants it so.
    Fine,
}

#[derive(Clone, Default)]
struct Known {
    sound: Sound,
    is_quiet: bool,
    places: Vec<NetworkPlace>,
    sets: Vec<ProgramSet>,
    /// The network in which the computer is, or was last.
    network: Option<String>,
    /// Before the desktop is there, nothing changes.
    is_ready: bool,
}

pub struct Places {
    notices: Arc<Notices>,
    words: Words,
    /// Keeps the login and the last network for a daemon that begins anew.
    file: PathBuf,
    login: String,
    known: Mutex<Known>,
    says: Mutex<Option<Sender<Told>>>,
}

impl Places {
    pub fn new(notices: Arc<Notices>, file: PathBuf) -> Arc<Self> {
        let login = std::env::var("XDG_SESSION_ID").unwrap_or_default();
        let is_ready = last(&file).is_some_and(|(known, _)| known == login);
        let known = Mutex::new(Known { is_ready, ..Known::default() });
        let words = Words::of(Language::of_session());
        Arc::new(Self { notices, words, file, login, known, says: Mutex::default() })
    }

    /// From now on `act` does what has to be done.
    pub fn begin(self: &Arc<Self>, act: impl Fn(Act) -> Result<(), String> + Send + 'static) {
        let (says, heard) = channel();
        *self.says.lock().unwrap_or_else(PoisonError::into_inner) = Some(says);
        let own = Arc::clone(self);
        thread::spawn(move || {
            let mut back = Vec::new();
            for told in heard {
                match told {
                    Told::Look => own.look(&act, &mut back),
                    Told::Back => std::mem::take(&mut back).iter().for_each(|does| run(does, &act)),
                    Told::Fine => back.clear(),
                }
            }
        });
        self.say(Told::Look);
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn say(&self, told: Told) {
        if let Some(says) = &*self.says.lock().unwrap_or_else(PoisonError::into_inner) {
            let _ = says.send(told);
        }
    }

    pub fn follow(&self, settings: &Settings) {
        let mut known = self.known();
        known.places = settings.get(&NETWORK_PLACES);
        known.sets = settings.get(&PROGRAM_SETS);
        known.is_quiet = settings.get(&QUIET);
    }

    /// The desktop is there.
    pub fn ready(&self) {
        self.known().is_ready = true;
        self.say(Told::Look);
    }

    pub fn hear(&self, state: &State) {
        match state {
            State::Sound(sound) => self.known().sound.clone_from(sound),
            State::Network(network) => {
                let Some(name) = name_of(network) else { return };
                let before = self.known().network.replace(name.clone());
                if before != Some(name) {
                    self.say(Told::Look);
                }
            }
            _ => {}
        }
    }

    /// Hears of every notice of the desktop.
    pub fn answer(&self, tag: &str, button: Option<&str>) {
        if tag == TAG {
            self.say(if button == Some(BACK) { Told::Back } else { Told::Fine });
        }
    }

    fn look(&self, act: &dyn Fn(Act) -> Result<(), String>, back: &mut Vec<Does>) {
        let known = self.known().clone();
        if !known.is_ready {
            return;
        }
        let before = last(&self.file).map(|(_, network)| network).unwrap_or_default();
        let network = known.network.unwrap_or_else(|| before.clone());
        if let Err(error) = fs::write(&self.file, format!("{}\n{network}", self.login)) {
            complain!("plumora-daemon: {}: {error}", self.file.display());
        }
        // The same one again is no other place, also after a sleep.
        if network == before || !known.places.iter().any(|place| place.network == network) {
            return;
        }
        thread::sleep(SETTLE);
        let known = self.known().clone();
        let Some(place) = known.places.iter().find(|place| place.network == network) else { return };
        if known.network.as_ref() != Some(&network) {
            return;
        }
        let printer = place.printer.as_ref().and_then(|_| usual_printer());
        let changes = changes(place, &known, printer.as_deref());
        if changes.is_empty() {
            return;
        }
        // Before the quiet begins, or nobody would see it.
        *back = changes.iter().rev().flat_map(|change| change.back.clone()).collect();
        self.ring(&network, &changes, !back.is_empty());
        changes.iter().flat_map(|change| &change.does).for_each(|does| run(does, act));
    }

    fn ring(&self, network: &str, changes: &[Change], can_go_back: bool) {
        let title = self.words.fill("You are in the network “{name}”", &[("name", network)]);
        let texts = changes.iter().map(|change| self.words.fill(change.text, &[("name", &change.name)]));
        let text = texts.collect::<Vec<_>>().join("\n");
        let button = || Button { name: BACK.into(), text: self.words.say("Put it back").into() };
        let buttons = can_go_back.then(button).into_iter().collect();
        let (tag, icon) = (TAG.into(), "network".into());
        self.notices.ring(Own { tag, title, text, icon, buttons, is_short: true, is_silent: true, ..Own::default() });
    }
}

fn run(does: &Does, act: &dyn Fn(Act) -> Result<(), String>) {
    let done = match does {
        Does::Act(one) => act(one.clone()),
        Does::Printer(id) => command("lpoptions", &["-d", id]).map(drop),
        Does::Start(program) => starter::start(program),
    };
    done.unwrap_or_else(|error| {
        complain!("plumora-daemon: not everything is as it should be in this network: {error}")
    });
}

/// The Wi-Fi network in which the computer is, also if a cable is in use.
fn name_of(network: &Network) -> Option<String> {
    let joined = network.nets.iter().find(|net| net.stand == Stand::On).map(|net| net.name.clone());
    joined.or_else(|| match &network.way {
        Some(Way::Radio { name, .. }) => Some(name.clone()),
        _ => None,
    })
}

/// What is not yet as somebody wants it there.
fn changes(place: &NetworkPlace, known: &Known, printer: Option<&str>) -> Vec<Change> {
    let mut all = Vec::new();
    let outputs = &known.sound.outputs;
    let now = outputs.iter().find(|output| output.is_chosen);
    let wanted = place.output.as_ref().and_then(|id| outputs.iter().find(|output| output.id == *id));
    let source = |id: &str| Source::Output(id.into());
    if let Some(wanted) = wanted.filter(|wanted| !wanted.is_chosen) {
        let choose = |id: &str| Does::Act(Act::Sound(SoundAct::Choose(source(id))));
        all.push(Change {
            text: to_say("The sound comes out of {name}"),
            name: wanted.name.clone(),
            does: vec![choose(&wanted.id)],
            back: now.map(|now| choose(&now.id)).into_iter().collect(),
        });
    }
    if let (Some(volume), Some(output)) = (place.volume, wanted.or(now)) {
        let silent = |is| Does::Act(Act::Sound(SoundAct::Silent(source(&output.id), is)));
        let loud = |loud| Does::Act(Act::Sound(SoundAct::Loud(source(&output.id), loud)));
        let level = output.level;
        if volume == 0 && !level.is_silent {
            let (text, name) = (to_say("The sound is off"), String::new());
            all.push(Change { text, name, does: vec![silent(true)], back: vec![silent(false)] });
        } else if volume > 0 && (level.is_silent || level.loud != volume) {
            let does = vec![loud(volume), silent(false)];
            let back = vec![loud(level.loud), silent(level.is_silent)];
            all.push(Change { text: to_say("The volume is {name}"), name: format!("{volume} %"), does, back });
        }
    }
    if let Some(wanted) = place.printer.as_ref().filter(|wanted| Some(wanted.as_str()) != printer) {
        all.push(Change {
            text: to_say("The usual printer is {name}"),
            name: wanted.replace('_', " "),
            does: vec![Does::Printer(wanted.clone())],
            back: printer.map(|before| Does::Printer(before.into())).into_iter().collect(),
        });
    }
    if let Some(set) = place.open.as_ref().and_then(|name| known.sets.iter().find(|set| set.name == *name)) {
        let does = set.programs.iter().cloned().map(Does::Start).collect();
        all.push(Change {
            text: to_say("The programs of “{name}” open"), name: set.name.clone(), does, back: vec![]
        });
    }
    // The last one, so that whatever else says something can still be seen.
    if let Some(is) = place.quiet.filter(|is| *is != known.is_quiet) {
        let set = |is: bool| vec![Does::Act(Act::Set { name: QUIET.name.into(), word: is.to_string() })];
        let text = if is { to_say("Nothing disturbs you") } else { to_say("Notifications pop up again") };
        all.push(Change { text, name: String::new(), does: set(is), back: set(!is) });
    }
    all
}

/// The login of which the file is, and the network that was the last one.
fn last(file: &Path) -> Option<(String, String)> {
    let text = fs::read_to_string(file).ok()?;
    let (login, network) = text.split_once('\n')?;
    Some((login.into(), network.into()))
}

fn usual_printer() -> Option<String> {
    let told = command("lpstat", &["-d"]).ok()?;
    Some(told.split_once(": ")?.1.trim().to_string()).filter(|id| !id.is_empty())
}

/// One of CUPS, which everybody may use. In English, as the answer is read here.
fn command(program: &str, words: &[&str]) -> Result<String, String> {
    let ran = Command::new(program).args(words).env("LC_ALL", "C").stdin(Stdio::null()).output();
    let ran = ran.map_err(|error| format!("{program}: {error}"))?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    Err(format!("{program}: {}", String::from_utf8_lossy(&ran.stderr).trim()))
}

#[cfg(test)]
mod tests {
    use plumora_link::{Act, Device, Level, Net, NetId, Network, Sound, SoundAct, Source, Stand, Way};
    use plumora_settings::{NetworkPlace, ProgramSet};

    use super::{Does, Known, changes, name_of};

    fn known() -> Known {
        let device = |id: &str, loud, is_chosen| Device {
            id: id.into(),
            name: id.to_uppercase(),
            level: Level { loud, is_silent: false },
            is_chosen,
        };
        let sound = Sound { outputs: vec![device("a", 60, true), device("b", 30, false)], ..Sound::default() };
        let sets = vec![ProgramSet::new("Work", ["mail", "editor"]).unwrap()];
        Known { sound, sets, ..Known::default() }
    }

    fn silent(id: &str, is: bool) -> Does {
        Does::Act(Act::Sound(SoundAct::Silent(Source::Output(id.into()), is)))
    }

    #[test]
    fn only_what_is_otherwise_changes_and_all_of_it_goes_back() {
        let office = NetworkPlace {
            volume: Some(0),
            printer: Some("Big_Laser".into()),
            open: Some("Work".into()),
            quiet: Some(true),
            ..NetworkPlace::of("Office")
        };
        let all = changes(&office, &known(), Some("Home"));
        assert_eq!(all.len(), 4);
        assert_eq!((&all[0].does, &all[0].back), (&vec![silent("a", true)], &vec![silent("a", false)]));
        assert_eq!((all[1].name.as_str(), &all[1].back), ("Big Laser", &vec![Does::Printer("Home".into())]));
        assert_eq!(all[2].does, [Does::Start("mail".into()), Does::Start("editor".into())]);
        assert!(all[2].back.is_empty());

        // It is so already, or is not there any more.
        let mut now = known();
        (now.is_quiet, now.sound.outputs[0].level.is_silent) = (true, true);
        now.sets.clear();
        assert!(changes(&office, &now, Some("Big_Laser")).is_empty());
        let gone = NetworkPlace { output: Some("c".into()), ..NetworkPlace::of("Office") };
        assert!(changes(&gone, &known(), None).is_empty());
    }

    #[test]
    fn the_volume_is_that_of_what_plays_from_now_on() {
        let home = NetworkPlace { volume: Some(80), output: Some("b".into()), ..NetworkPlace::of("Home") };
        let all = changes(&home, &known(), None);
        let loud = |loud| Does::Act(Act::Sound(SoundAct::Loud(Source::Output("b".into()), loud)));
        let choose = |id: &str| Does::Act(Act::Sound(SoundAct::Choose(Source::Output(id.into()))));
        assert_eq!((&all[0].does, &all[0].back), (&vec![choose("b")], &vec![choose("a")]));
        assert_eq!(
            (&all[1].does, &all[1].back),
            (&vec![loud(80), silent("b", false)], &vec![loud(30), silent("b", false)])
        );
    }

    #[test]
    fn a_cable_does_not_hide_the_network() {
        let id = NetId { name: b"Home".to_vec(), guard: plumora_link::Guard::Password };
        let net = Net { id, name: "Home".into(), step: 2, stand: Stand::Begins, is_known: true };
        let mut network = Network { way: Some(Way::Cable), nets: vec![net], ..Network::default() };
        assert_eq!(name_of(&network), None);
        network.nets[0].stand = Stand::On;
        assert_eq!(name_of(&network).as_deref(), Some("Home"));
    }
}
