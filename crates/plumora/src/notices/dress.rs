//! Gives every message its picture and its program, and decides whether it pops up. All of this can take a
//! moment, so that it has a thread of its own. The same thread keeps the messages for the next start.

use super::picture::Small;
use super::rules::{self, Sender};
use super::store::{Limit, Message};
use super::{PAUSE, Shared, State, keep, server};
use crate::apps::{self, App};
use crate::notice;
use crate::shell::Now;
use crate::system::is_whole;
use crate::words::Language;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use undora_shared::events;

/// How our own tools call themselves. People know all of them as one.
const OURS: [&str; 10] = [
    "battery",
    "calendar",
    "network",
    "thunderbolt",
    "timer",
    "picture",
    "undora",
    "Undora OS",
    "Plumora",
    "AI",
];

/// So many senders are known without looking again.
const MOST_KNOWN: usize = 64;

/// How long the list of the programs counts when one is not in it.
const APPS_TIME: Duration = Duration::from_secs(60);

pub(super) fn run(shared: &Shared) {
    let mut wardrobe = Wardrobe::default();
    loop {
        let message = wait(shared);
        // A picture that breaks something is no reason to show nothing any more.
        let dressed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wardrobe.dress(shared, Message::clone(&message))
        }));
        let (dressed, sound) = dressed.unwrap_or_else(|_| (Some(Message::clone(&message)), None));
        let id = message.id;
        let is_shown = dressed.as_ref().is_some_and(|message| message.pops_up);
        shared.change(|store| {
            let Some(dressed) = dressed else { return store.refuse(id) };
            if store.dress(dressed) && !is_shown { store.rest(id) } else { Vec::new() }
        });
        if let Some(sound) = sound {
            wardrobe.play(&sound);
        }
    }
}

/// Waits for a message that needs something, and writes down meanwhile what is new.
fn wait(shared: &Shared) -> Arc<Message> {
    let mut state = shared.open();
    loop {
        if let Some(message) = state.store.undressed() {
            return message;
        }
        let rest = state.kept.map_or(Duration::ZERO, |kept| PAUSE.saturating_sub(kept.elapsed()));
        let is_new = state.is_changed || state.has_new_rules;
        if is_new && rest.is_zero() {
            state.kept = Some(Instant::now());
            let State { store, rules, .. } = &*state;
            let (list, last_id) = (store.all().to_vec(), store.last_id());
            let rules = state.has_new_rules.then(|| rules.clone());
            (state.is_changed, state.has_new_rules) = (false, false);
            drop(state);
            keep::save(&list, last_id, server::bus());
            if let Some(rules) = rules {
                rules.save();
            }
            state = shared.open();
        } else if is_new {
            let woken = shared.work.wait_timeout(state, rest);
            state = woken.unwrap_or_else(|error| error.into_inner()).0;
        } else {
            state = shared.work.wait(state).unwrap_or_else(|error| error.into_inner());
        }
    }
}

/// What is known about programs and their pictures.
#[derive(Default)]
struct Wardrobe {
    apps: Vec<App>,
    read: Option<Instant>,
    known: HashMap<(String, String), Sender>,
    played: Option<Instant>,
    newcomers: Limit,
}

impl Wardrobe {
    /// The message as it is shown, or nothing if the person does not want it. And its sound, if it has one.
    fn dress(&mut self, shared: &Shared, mut message: Message) -> (Option<Message>, Option<String>) {
        message.sender = self.who(&message.entry, &message.program);
        let is_ours = message.sender.key == OUR_KEY;
        let (rule, rest, is_quiet, is_full, is_shared) = {
            let mut state = shared.open();
            // Somebody who calls himself something else every time cannot push out all others.
            let is_known = state.rules.all().iter().any(|(sender, _)| *sender == message.sender);
            if !is_known && self.newcomers.may("", Instant::now()) && state.rules.learn(&message.sender) {
                state.has_new_rules = true;
            }
            (
                state.rules.of(&message.sender.key),
                state.rest,
                state.store.is_quiet,
                state.is_full,
                state.is_shared,
            )
        };
        if !rule.is_allowed {
            return (None, None);
        }
        find_pictures(&mut message);
        if is_ours && message.program == "battery" {
            // The bar shows it too, and the charger may be in long before anybody closes this.
            message.lasts = message.lasts.or(Some(Duration::from_secs(60)));
        }
        let is_quiet = is_quiet || rest.is_time(Now::read().minute()) || rest.when_full && is_full;
        let way = rules::Way::new(rule, message.urgency, is_quiet);
        let is_hidden = message.urgency < 2 && !rule.breaks_in && rest.when_shared && is_shared;
        let was_up = message.pops_up;
        let comes = way.pops_up && !message.was_shown && !is_hidden;
        message.pops_up =
            comes && (was_up || shared.open().store.may_pop_up(&message.sender.key, Instant::now()));
        let has_sound = way.sounds && message.pops_up && !was_up && !message.is_silent;
        let sound = has_sound.then(|| match message.program.as_str() {
            "battery" if is_ours => "battery-low".to_string(),
            _ => message.sound.clone(),
        });
        (Some(message), sound)
    }

    /// The program that has sent something.
    fn who(&mut self, entry: &str, program: &str) -> Sender {
        let names = (entry.to_string(), program.to_string());
        if let Some(sender) = self.known.get(&names) {
            return sender.clone();
        }
        let sender = if entry.is_empty() && OURS.contains(&program) {
            ours()
        } else {
            self.installed(entry, program).unwrap_or_else(|| {
                let logo = [entry, program].iter().find_map(|name| apps::logo(name));
                let logo =
                    logo.and_then(|file| apps::as_png(&file)).or_else(|| apps::as_png(&notice::usual()));
                let name =
                    |first: &str, other: &str| if first.is_empty() { other } else { first }.to_string();
                Sender { key: name(entry, program), name: name(program, entry), logo }
            })
        };
        if self.known.len() >= MOST_KNOWN {
            self.known.clear();
        }
        self.known.insert(names, sender.clone());
        sender
    }

    fn installed(&mut self, entry: &str, program: &str) -> Option<Sender> {
        let find = |apps: &[App]| {
            let is_named = |app: &&App| app.name.eq_ignore_ascii_case(program) || app.owns(program);
            let by_file = apps.iter().find(|app| !entry.is_empty() && app.owns(entry));
            let app = by_file.or_else(|| apps.iter().find(|app| !program.is_empty() && is_named(app)))?;
            Some(Sender { key: app.id.clone(), name: app.name.clone(), logo: app.icon.clone() })
        };
        let found = find(&self.apps);
        if found.is_some() || self.read.is_some_and(|read| read.elapsed() < APPS_TIME) {
            return found;
        }
        // It may be new.
        self.apps = apps::installed(&Language::of_session());
        self.read = Some(Instant::now());
        find(&self.apps)
    }

    /// Plays a sound of our theme. Many messages at once make one noise.
    fn play(&mut self, name: &str) {
        if self.played.is_some_and(|played| played.elapsed() < PAUSE) {
            return;
        }
        self.played = Some(Instant::now());
        // Whoever cannot hear it sees it.
        if crate::shell::access::flash() {
            return;
        }
        let is_ours = |name: &str| {
            let is_name = !name.is_empty() && name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-');
            let is_event = || events::EVENTS.iter().any(|(_, sound)| *sound == name);
            // Whoever has chosen a sound for messages hears no other one.
            let is_usual = || {
                let chosen = events::read(&crate::shell::kept(events::FILE).unwrap_or_default());
                chosen[0] == events::Sound::Usual
            };
            is_name
                && Path::new(&format!("/usr/share/sounds/plumora/stereo/{name}.wav")).exists()
                && (is_event() || is_usual())
        };
        crate::shell::run(&["undora", "sound", if is_ours(name) { name } else { "message-new-instant" }]);
    }
}

/// The key of what our own tools say.
pub(super) const OUR_KEY: &str = "undora";

fn ours() -> Sender {
    let (name, logo) = if is_whole() { ("Undora OS", "undora") } else { ("Plumora", "plumora") };
    let logo = PathBuf::from(format!("/usr/share/plumora/logo/{logo}-128.png"));
    Sender { key: OUR_KEY.to_string(), name: name.to_string(), logo: Some(logo) }
}

/// What the message shows: the picture that it brings, or a file, or the icon that it names. Without any of
/// them its program has a logo.
fn find_pictures(message: &mut Message) {
    message.icon = None;
    // What was there before the message was changed is not its own.
    let is_own = |name: &&String| !name.is_empty();
    for name in message.icons.iter().filter(is_own) {
        if let Some(file) = notice::file(name) {
            if message.picture.is_none() {
                message.picture = Small::from_file(&file).map(Arc::new);
            }
        } else if message.icon.is_none() {
            message.icon = notice::known(name).and_then(|file| apps::as_png(&file));
        }
    }
    if message.program == "picture" && message.sender.key == OUR_KEY {
        message.icon = apps::as_png(&notice::notice("camera"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_by_its_file_or_its_name() {
        let app = |id: &str, name: &str| App::unknown(id, name, None);
        let mut wardrobe = Wardrobe {
            apps: vec![app("org.a.Mail", "Post"), app("game", "Game")],
            read: Some(Instant::now()),
            ..Default::default()
        };
        let mut key = |entry: &str, program: &str| wardrobe.who(entry, program).key;
        assert_eq!(key("org.a.Mail", "whatever"), "org.a.Mail");
        assert_eq!([key("", "post"), key("", "GAME")], ["org.a.Mail", "game"]);
        assert_eq!([key("", "timer"), key("", "Undora OS")], [OUR_KEY; 2]);
        // Nobody else is taken for us.
        assert_eq!([key("unknown", "timer"), key("", "nobody"), key("", "")], ["unknown", "nobody", ""]);
    }
}
