//! The extensions of this session: which of them run, what they show, and what they are told. How they are
//! drawn is in `extras/show.rs`.

mod pages;
mod show;

use super::*;
use crate::extensions::install::{Clash, Outcome};
use crate::extensions::manifest::{Action, Manifest, Right};
use crate::extensions::run::{self, DISK, End, Heard, Order, Running};
pub(super) use crate::extensions::talk::Found;
use crate::extensions::talk::{Board as Rows, Row as Line, Said, Sign};
use crate::extensions::{self, Choice, Installed, VERSION};
use serde_json::{Value, json};
pub use show::{Popup, forget_images};
pub(super) use show::{image_of, tidy_images};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// The file with what the person has chosen.
const KEPT: &str = "extensions";
/// Whoever fails so often within this time stays off.
const FAILURES: usize = 3;
const WITHIN: Duration = Duration::from_secs(600);
/// How long after a click an extension may start something or copy a text.
const AFTER_CLICK: Duration = Duration::from_secs(10);
/// And how often it may do that for one click.
const DEEDS: usize = 5;
/// So many messages may come in a minute.
const MESSAGES: usize = 3;
/// How often it is looked at what they cost, and more often while the person sees that.
const LOOK: Duration = Duration::from_secs(60);
const LOOK_NOW: Duration = Duration::from_secs(3);
/// More than this is too much: bytes of memory, and a part of one processor.
const MEMORY: u64 = 400 << 20;
const PROCESSOR: f32 = 0.6;
/// How long the hand may rest before the search asks the extensions.
const PAUSE: Duration = Duration::from_millis(150);
/// Pictures of one extension that are kept ready, in bytes.
const PICTURES: usize = 48 << 20;
/// The picture of an extension itself: 512 × 512 points.
const FACE: usize = 512 * 512 * 4;

/// 8 bit RGBA.
type Picture = (u32, u32, Vec<u8>);
/// One that cannot be shown is empty.
type Pixels = Option<Rc<Picture>>;

#[derive(Default)]
pub struct Extras {
    pub(super) all: Vec<Installed>,
    pub(super) choices: BTreeMap<String, Choice>,
    /// Their own pictures, where that is a file: read together with the name, and never again while they run.
    faces: BTreeMap<String, Rc<Picture>>,
    /// Those that have shown something, whether their program runs or not.
    pub(super) shown: BTreeMap<String, Shown>,
    running: BTreeMap<String, Running>,
    /// Programs that do something with files, once, and the extensions that they belong to.
    helpers: BTreeMap<u64, (String, Running)>,
    /// Why one has ended, and when it has failed.
    pub(super) ends: BTreeMap<String, End>,
    failures: BTreeMap<String, Vec<Instant>>,
    /// When one that has failed begins again.
    again: BTreeMap<String, Instant>,
    counter: u64,
    /// Whether they were read already.
    is_there: bool,
    /// A word for one that is not known yet: whether it goes on, or away. It can have come a moment ago.
    wished: Option<(String, Option<bool>)>,
    pub(super) popup: Option<Popup>,
    /// Where it was opened, and whether the last look has seen it.
    pub(super) at: Vec2,
    pub(super) was_open: Option<Popup>,
    /// How high it is, once that is known.
    pub(super) height: f32,
    pub resized: bool,
    /// What was typed last, the number of that question, and when it is asked.
    wanted: (String, u64, Option<Instant>),
    found: BTreeMap<String, Vec<Found>>,
    /// Another number whenever that changes.
    pub(super) finds: usize,
    /// Where they stand on the bar of each screen.
    pub(super) places: HashMap<(u32, Edge), Vec<(Rect, String)>>,
    /// Memory in bytes and the part of a processor, and what the processor had done before.
    pub(super) costs: BTreeMap<String, (u64, f32)>,
    spent: BTreeMap<String, (Duration, Instant)>,
    look: Option<Instant>,
    /// Whether the page of the settings shows what they cost.
    pub(super) is_seen: bool,
    /// The one whose page is open, and one that asks for its rights.
    pub(super) page: Option<String>,
    /// What is typed into one of the settings of one: both names, the text, and when it is told.
    pub(super) typed: Option<(String, String, String, Option<Instant>)>,
    asked_for_rooms: bool,
    /// Whether this computer can make closed rooms, once that is known.
    pub(super) has_rooms: Option<bool>,
    /// The paths of the folders that extensions ask for.
    folders: RefCell<HashMap<String, String>>,
    /// One that waits for a yes, as it would take the place of one of somebody else.
    pub(super) clash: Option<(PathBuf, Clash)>,
    /// What went wrong with the last thing that the person wanted.
    pub(super) trouble: Option<String>,
    /// How the names of the network were asked for when each one started.
    names: BTreeMap<String, Option<SystemTime>>,
    /// Another number whenever something on the desktop changes.
    pub turn: u32,
}

/// What one extension shows.
#[derive(Default)]
pub(super) struct Shown {
    pub bar: Option<Sign>,
    pub tile: Option<Sign>,
    pub view: Option<Rows>,
    pub desktop: Option<Rows>,
    /// What the person types into its fields: what it has said, and what stands there now.
    pub fields: BTreeMap<String, (String, String)>,
    pub pictures: BTreeMap<String, Pixels>,
    /// Whether some of them are read now.
    is_loading: bool,
    clicked: Option<Instant>,
    /// What it has done since then.
    deeds: usize,
    messages: Vec<Instant>,
    /// When it hears next that its time has gone by.
    update: Option<Instant>,
    /// A slider that is still in the hand, and when its value is told.
    waiting: Option<(Instant, Value)>,
}

impl Shell {
    pub(super) fn extra(&self, id: &str) -> Option<&Manifest> {
        self.extras.all.iter().find(|one| one.id == id)?.manifest.as_ref().ok()
    }

    pub(super) fn is_extra_on(&self, id: &str) -> bool {
        self.extras.choices.get(id).is_some_and(|choice| choice.on)
    }

    /// Whether its program may run: it is on, and asks for nothing that the person has not allowed. A newer one
    /// that wants more hears nothing until then.
    fn may_run(&self, id: &str) -> bool {
        let one = self.extras.all.iter().find(|one| one.id == id);
        let choice = self.extras.choices.get(id).filter(|choice| choice.on);
        one.zip(choice).is_some_and(|(one, choice)| one.asks_for(choice).is_empty())
    }

    /// Reads which there are, and starts those that are on. Also after one has come or gone.
    pub fn read_extras(&mut self) {
        let language = self.language.clone();
        let read = move || {
            let choices = kept(KEPT).map(|text| extensions::read_choices(&text)).unwrap_or_default();
            let all = extensions::installed(&language);
            let faces: Vec<_> = all.iter().filter_map(face_of).collect();
            (all, faces, choices)
        };
        self.worker.ask("extensions", read, |shell, (all, faces, choices)| {
            shell.extras.faces = faces.into_iter().map(|(id, picture)| (id, Rc::new(picture))).collect();
            let is_first = !std::mem::replace(&mut shell.extras.is_there, true);
            // Later on, what is known here is newer than the file.
            if is_first {
                shell.extras.choices = choices;
            }
            shell.take_installed(all);
        });
    }

    fn take_installed(&mut self, all: Vec<Installed>) {
        let before = std::mem::replace(&mut self.extras.all, all);
        self.follow_installed(&before);
        let Some((id, wish)) = self.extras.wished.take() else { return };
        match wish {
            Some(on) if self.extra(&id).is_some() => self.wish_extra(&id, on),
            None if self.has_extra(&id) => self.remove_extra(&id),
            _ => {}
        }
    }

    fn follow_installed(&mut self, before: &[Installed]) {
        let own = &mut self.extras;
        let there: BTreeSet<String> = own.all.iter().map(|one| one.id.clone()).collect();
        // One that has failed only waits, and one that has done its work only shows something.
        let known = own.running.keys().chain(own.again.keys()).chain(own.shown.keys());
        let gone: BTreeSet<String> = known.filter(|id| !there.contains(*id)).cloned().collect();
        for id in gone {
            self.stop_extra(&id);
        }
        let on: Vec<Installed> =
            self.extras.all.iter().filter(|one| self.is_extra_on(&one.id)).cloned().collect();
        for one in on {
            let choice = self.extras.choices.get(&one.id).cloned().unwrap_or_default();
            // An update that wants more waits until the person has said yes.
            if one.manifest.is_err() || !one.asks_for(&choice).is_empty() {
                self.stop_extra(&one.id);
                continue;
            }
            let old = before.iter().find(|old| old.id == one.id);
            let is_same = old.is_some_and(|old| match (&old.manifest, &one.manifest) {
                (Ok(old), Ok(new)) => old == new,
                _ => false,
            });
            if !is_same
                || !self.extras.running.contains_key(&one.id) && !self.extras.shown.contains_key(&one.id)
            {
                self.stop_extra(&one.id);
                self.start_extra(&one.id);
            }
        }
        self.offer_file_actions();
        self.extras.turn += 1;
    }

    fn keep_extras(&self) {
        // The worker does not need what is on the screen.
        let text = extensions::write_choices(&self.extras.choices);
        self.worker.tell("keep extensions", move || keep(KEPT, &text));
    }

    /// Turns one on, with all that it asks for: whoever calls this has shown that to the person.
    pub(super) fn turn_extra_on(&mut self, id: &str) {
        let Some(manifest) = self.extra(id) else { return };
        let rights = manifest.rights();
        let choice = self.extras.choices.entry(id.to_string()).or_default();
        (choice.on, choice.allowed) = (true, rights);
        self.extras.failures.remove(id);
        self.extras.ends.remove(id);
        self.keep_extras();
        self.stop_extra(id);
        self.start_extra(id);
        self.offer_file_actions();
    }

    pub(super) fn turn_extra_off(&mut self, id: &str) {
        if let Some(choice) = self.extras.choices.get_mut(id) {
            choice.on = false;
        }
        self.keep_extras();
        self.stop_extra(id);
        self.end_helpers(id);
        self.offer_file_actions();
    }

    /// Whatever it still does with files ends at once.
    fn end_helpers(&mut self, id: &str) {
        self.extras.helpers.retain(|_, (own, helper)| {
            let stays = own != id;
            if !stays {
                helper.end();
            }
            stays
        });
    }

    /// What a command wants. One that asks for something shows its page: only there the person can say yes.
    pub fn wish_extra(&mut self, id: &str, on: bool) {
        if self.extra(id).is_none() {
            // Whoever sends this has looked at the files, which are there before they are known here.
            self.extras.wished = Some((id.to_string(), Some(on)));
            return self.read_extras();
        }
        if self.is_extra_on(id) != on {
            self.switch_extra(id, on);
        }
        if on && !self.is_extra_on(id) {
            self.show_settings(Page::Extensions);
            self.extras.page = Some(id.to_string());
        }
    }

    /// Whether there is one of this name, even if its files are damaged.
    fn has_extra(&self, id: &str) -> bool {
        self.extras.all.iter().any(|one| one.id == id)
    }

    pub fn remove_extra(&mut self, id: &str) {
        if !self.has_extra(id) {
            self.extras.wished = Some((id.to_string(), None));
            return self.read_extras();
        }
        if self.extras.all.iter().all(|one| one.id != id || one.is_ours) {
            return;
        }
        self.stop_extra(id);
        self.end_helpers(id);
        self.extras.choices.remove(id);
        self.extras.ends.remove(id);
        self.keep_extras();
        self.forget_things_of(id);
        self.extras.all.retain(|one| one.id != id);
        self.offer_file_actions();
        let (id, lane) = (id.to_string(), format!("remove extension {id}"));
        let remove = move || {
            // Its room may still have the folder for a moment.
            std::thread::sleep(Duration::from_millis(1800));
            extensions::install::remove(&id)
        };
        // Each in a lane of its own: what waits in a lane gives way to what comes later.
        self.worker.ask(&lane, remove, |shell, result| {
            shell.extras.trouble = result.err();
            shell.read_extras();
        });
    }

    /// Installs one, and shows its page: there the person sees what it wants before it is turned on.
    pub fn install_extra(&mut self, source: PathBuf) {
        self.install_after(source, None);
    }

    /// The person has seen that somebody else has made the new one. The old one ends before anything changes.
    pub(super) fn replace_extra(&mut self) {
        let Some((source, clash)) = self.extras.clash.take() else { return };
        self.distrust(&clash.new.id);
        self.install_after(source, Some(clash));
    }

    fn install_after(&mut self, source: PathBuf, agreed: Option<Clash>) {
        self.extras.clash = None;
        let language = self.language.clone();
        let install = move || {
            let result = extensions::install::install(&source, &language.keys(), agreed.as_ref());
            (source, result)
        };
        self.worker.change("install extension", install, |shell, (source, result)| match result {
            Ok(Outcome::IsAnother(clash)) => {
                shell.extras.trouble = None;
                shell.show_extensions();
                shell.extras.clash = Some((source, *clash));
            }
            Ok(Outcome::Installed(manifest, is_new)) => {
                if is_new {
                    shell.distrust(&manifest.id);
                }
                shell.extras.trouble = None;
                shell.show_extensions();
                shell.extras.page = Some(manifest.id);
                shell.read_extras();
            }
            Err(error) => {
                shell.show_extensions();
                shell.extras.trouble = Some(format!("{}: {error}", shell.say(Word::WasNotInstalled)));
            }
        });
    }

    /// One of another maker takes this name, but gets nothing that the person has allowed or told the one before.
    fn distrust(&mut self, id: &str) {
        if let Some(choice) = self.extras.choices.get_mut(id) {
            *choice = Choice::default();
            self.keep_extras();
            self.stop_extra(id);
            self.end_helpers(id);
        }
    }

    /// Changes one of its settings, and tells it.
    pub(super) fn set_extra(&mut self, id: &str, name: &str, value: &Value) {
        let Some(setting) = self.extra(id).and_then(|one| one.settings.iter().find(|one| one.name == name))
        else {
            return;
        };
        let Some(value) = setting.fitting(value) else { return };
        self.extras.choices.entry(id.to_string()).or_default().settings.insert(name.to_string(), value);
        self.keep_extras();
        if self.is_extra_on(id) {
            let values = self.values_of(id);
            self.tell_extra(id, &json!({ "type": "settings", "settings": values }));
        }
    }

    pub(super) fn values_of(&self, id: &str) -> serde_json::Map<String, Value> {
        let choice = self.extras.choices.get(id).cloned().unwrap_or_default();
        self.extra(id).map(|manifest| extensions::values(manifest, &choice)).unwrap_or_default()
    }

    // ---- Starting and ending

    fn hello(&self, id: &str) -> Value {
        let allowed = self.extras.choices.get(id).map(|choice| &choice.allowed[..]).unwrap_or_default();
        let read = allowed.iter().filter_map(|right| match right {
            Right::Read(name) => {
                Some((name.clone(), Value::from(format!("/read/{}", name.trim_start_matches("~/")))))
            }
            _ => None,
        });
        json!({
            "plumora": VERSION,
            "type": "hello",
            "language": self.language.code(),
            "locale": self.language.keys()[0],
            "direction": if self.language.starts_right() { "rtl" } else { "ltr" },
            "dark": self.dark,
            "half_days": self.style.half_days,
            "settings": self.values_of(id),
            "data": "/data",
            "read": read.collect::<serde_json::Map<_, _>>(),
        })
    }

    fn order_for(&self, id: &str, files: Vec<PathBuf>) -> Option<Order> {
        let one = self.extras.all.iter().find(|one| one.id == id)?;
        let manifest = one.manifest.as_ref().ok()?;
        let choice = self.extras.choices.get(id).filter(|_| self.may_run(id))?;
        Some(Order {
            id: id.to_string(),
            folder: one.folder.clone(),
            data: extensions::data_folder(id)?,
            run: manifest.run.clone(),
            // Only what its file still asks for.
            rights: choice.allowed.iter().filter(|right| manifest.needs(right)).cloned().collect(),
            files,
            hello: self.hello(id),
        })
    }

    fn start_extra(&mut self, id: &str) {
        let Some(order) = self.order_for(id, Vec::new()) else { return };
        let update = self.extra(id).map_or(0, |manifest| manifest.update);
        self.extras.counter += 1;
        let number = self.extras.counter;
        let running = run::start(order, number, self.worker.teller(), Self::hear_extra);
        self.extras.running.insert(id.to_string(), running);
        self.extras.names.insert(id.to_string(), names_of_network());
        self.extras.again.remove(id);
        let shown = self.extras.shown.entry(id.to_string()).or_default();
        shown.update = next_update(update);
        self.extras.look.get_or_insert(Instant::now() + LOOK_NOW);
    }

    fn stop_extra(&mut self, id: &str) {
        let own = &mut self.extras;
        own.running.remove(id);
        own.shown.remove(id);
        own.again.remove(id);
        own.finds += usize::from(own.found.remove(id).is_some());
        own.costs.remove(id);
        own.spent.remove(id);
        own.turn += 1;
        if own.popup.as_ref().is_some_and(|popup| popup.is_of(id)) && self.open == Some(View::Extra) {
            self.open = None;
        }
    }

    /// Tells one that is on what has happened. One whose program has done its work begins again for that.
    pub(super) fn tell_extra(&mut self, id: &str, event: &Value) {
        if !self.may_run(id) || self.extras.again.contains_key(id) {
            return;
        }
        if !self.extras.running.contains_key(id) {
            // Without a room it would only fail again.
            if matches!(self.extras.ends.get(id), Some(End::NoRoom(_))) {
                return;
            }
            self.start_extra(id);
        }
        let Some(running) = self.extras.running.get_mut(id) else { return };
        if !running.tell(event) {
            self.end_extra(id, End::Hangs);
        }
    }

    /// The person has used it, and it may do something for that.
    pub(super) fn use_extra(&mut self, id: &str, event: &Value) {
        if let Some(shown) = self.extras.shown.get_mut(id) {
            shown.use_now();
        }
        self.tell_extra(id, event);
    }

    /// Ends one that is not good for the others.
    fn end_extra(&mut self, id: &str, end: End) {
        if let Some(mut running) = self.extras.running.remove(id) {
            running.end();
            self.extra_has_failed(id, end);
        }
    }

    fn extra_has_failed(&mut self, id: &str, end: End) {
        let is_room = matches!(end, End::NoRoom(_));
        self.extras.ends.insert(id.to_string(), end);
        self.extras.turn += 1;
        if is_room {
            self.extras.shown.remove(id);
            return;
        }
        let failures = self.extras.failures.entry(id.to_string()).or_default();
        failures.retain(|then| then.elapsed() < WITHIN);
        failures.push(Instant::now());
        let count = failures.len();
        if count < FAILURES {
            let wait = Duration::from_secs(if count == 1 { 2 } else { 10 });
            self.extras.again.insert(id.to_string(), Instant::now() + wait);
            return;
        }
        let title = self.say(Word::ExtensionStopped).to_string();
        let why = self.why_ended(id);
        let name = self.extra(id).map_or(id, |manifest| &manifest.name).to_string();
        self.turn_extra_off(id);
        self.send_message(&name, &name, &format!("{title}\n{why}"));
    }

    /// The reason in the language of the person.
    pub(super) fn why_ended(&self, id: &str) -> String {
        let with = |word: Word, text: &str| match text.trim() {
            "" => self.say(word).to_string(),
            text => format!("{}: {text}", self.say(word)),
        };
        match self.extras.ends.get(id) {
            None | Some(End::Done) => String::new(),
            Some(End::Failed(text)) => with(Word::ItFailed, text),
            Some(End::NoRoom(text)) => with(Word::NoRoom, text),
            Some(End::TooMuch) => self.say(Word::SaysTooMuch).to_string(),
            Some(End::Nonsense) => self.say(Word::SaysNonsense).to_string(),
            Some(End::Hangs) => self.say(Word::DoesNotAnswer).to_string(),
            Some(End::Costly) => self.say(Word::TakesTooMuch).to_string(),
            Some(End::LeadsAway(place)) => with(Word::LeadsAway, place),
        }
    }

    // ---- What they say

    fn hear_extra(&mut self, number: u64, id: &str, heard: Heard) {
        let is_helper = self.extras.helpers.contains_key(&number);
        // One that was ended meanwhile may still have said something.
        if !is_helper && self.extras.running.get(id).is_none_or(|running| running.number != number) {
            return;
        }
        match heard {
            Heard::Said(said) if is_helper => match said {
                Said::Message(..) | Said::Copy(_) | Said::Open(_) | Said::Start(_) => {
                    self.take_said(id, said, true)
                }
                _ => {}
            },
            Heard::Said(said) => self.take_said(id, said, false),
            Heard::End(end) if is_helper => {
                self.extras.helpers.remove(&number);
                if end != End::Done {
                    let name = self.extra(id).map_or(id, |manifest| &manifest.name).to_string();
                    let before = self.extras.ends.insert(id.to_string(), end);
                    let why = self.why_ended(id);
                    match before {
                        Some(before) => self.extras.ends.insert(id.to_string(), before),
                        None => self.extras.ends.remove(id),
                    };
                    self.send_message(&name, &name, &why);
                }
            }
            Heard::End(end) => {
                self.extras.running.remove(id);
                self.extras.costs.remove(id);
                match end {
                    End::Done => _ = self.extras.ends.remove(id),
                    end => self.extra_has_failed(id, end),
                }
            }
        }
    }

    fn take_said(&mut self, id: &str, said: Said, is_helper: bool) {
        let Some(manifest) = self.extra(id) else { return };
        let (shows, name) = (manifest.shows, manifest.name.clone());
        let allowed = self.extras.choices.get(id).map(|choice| &choice.allowed[..]).unwrap_or_default();
        let may = |right: Right| manifest.needs(&right) && right.is_allowed(allowed);
        let (may_copy, may_start, may_tell) = (may(Right::Copy), may(Right::Programs), may(Right::Messages));
        let Some(shown) = self.extras.shown.get_mut(id) else { return };
        let is_asked = is_helper || shown.clicked.is_some_and(|then| then.elapsed() < AFTER_CLICK);
        if matches!(said, Said::Copy(_) | Said::Open(_) | Said::Start(_)) {
            if shown.deeds >= DEEDS {
                return;
            }
            shown.deeds += 1;
        }
        match said {
            Said::Bar(sign) if shows.bar => shown.bar = sign,
            Said::Tile(sign) if shows.tile => {
                self.media.resized |= shown.tile.is_some() != sign.is_some();
                shown.tile = sign;
            }
            Said::View(board) => {
                shown.take_fields(&board);
                shown.view = Some(board);
            }
            Said::Desktop(board) if shows.desktop => {
                if let Some(board) = &board {
                    shown.take_fields(board);
                }
                if shown.desktop != board {
                    shown.desktop = board;
                    self.extras.turn += 1;
                }
            }
            Said::Results(number, found) if shows.search && number == self.extras.wanted.1 => {
                self.extras.found.insert(id.to_string(), found);
                self.extras.finds += 1;
            }
            Said::Message(title, text) if may_tell => {
                shown.messages.retain(|then| then.elapsed() < Duration::from_secs(60));
                if shown.messages.len() < MESSAGES {
                    shown.messages.push(Instant::now());
                    self.send_message(&name, if title.is_empty() { &name } else { &title }, &text);
                }
            }
            Said::Copy(text) if may_copy && is_asked => copy(text),
            Said::Open(address) if may_start && is_asked => run(&["xdg-open", &address]),
            Said::Start(program) if may_start && is_asked => {
                if let Some(app) = self.apps.iter().find(|app| app.id == program).cloned() {
                    self.begin(&app);
                }
            }
            Said::Close
                if self.extras.popup == Some(Popup::Of(id.to_string())) && self.open == Some(View::Extra) =>
            {
                self.open = None;
            }
            // Of a later version, or what it may not do.
            _ => {}
        }
        self.load_pictures(id);
    }

    fn send_message(&self, program: &str, title: &str, text: &str) {
        let (program, title) = (program.to_string(), title.to_string());
        // What stands in the text of a message can have marks in it.
        let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        std::thread::spawn(move || {
            let icon = "/usr/share/plumora/pictures/extensions.png";
            let notice = crate::bus::Notice {
                program: &program,
                icon,
                title: &title,
                text: &text,
                ..Default::default()
            };
            if let Err(error) = crate::bus::show(&notice) {
                eprintln!("a message of an extension: {error}");
            }
        });
    }

    /// Reads the pictures that it shows now, and forgets the others.
    fn load_pictures(&mut self, id: &str) {
        let Some(one) = self.extras.all.iter().find(|one| one.id == id) else { return };
        let (folder, data) = (one.folder.clone(), extensions::data_folder(id));
        let Some(shown) = self.extras.shown.get_mut(id) else { return };
        let mut wanted = BTreeSet::new();
        for sign in shown.bar.iter().chain(&shown.tile) {
            wanted.insert(sign.icon.clone());
        }
        for board in shown.view.iter().chain(&shown.desktop) {
            pictures_in(&board.rows, &mut wanted);
        }
        wanted.retain(|name| is_picture(name));
        shown.pictures.retain(|name, _| wanted.contains(name));
        let size: usize = shown.pictures.values().flatten().map(|picture| picture.2.len()).sum();
        wanted.retain(|name| !shown.pictures.contains_key(name));
        // One after the other: all at once would take the memory of all, whatever is kept of them.
        if wanted.is_empty() || std::mem::replace(&mut shown.is_loading, true) {
            return;
        }
        let id = id.to_string();
        let read = move || read_pictures(&folder, data.as_deref(), wanted, PICTURES.saturating_sub(size));
        self.worker.ask(&format!("pictures {id}"), read, move |shell, pictures| {
            let Some(shown) = shell.extras.shown.get_mut(&id) else { return };
            shown.is_loading = false;
            shown.pictures.extend(pictures.into_iter().map(|(name, picture)| (name, picture.map(Rc::new))));
            shell.extras.turn += 1;
            // It can have said something else meanwhile.
            shell.load_pictures(&id);
        });
    }

    // ---- What goes on by itself

    /// Tells those whose time has come, and looks after them.
    pub fn follow_extras(&mut self) {
        let now = Instant::now();
        let is_seen = self.open == Some(View::Settings) && self.settings.is_at(Page::Extensions);
        if !is_seen {
            self.extras.clash = None;
            self.keep_typed();
        }
        self.see_costs(is_seen);
        self.follow_popup();
        let is_due = |due: &Instant| *due <= now;
        let ids: Vec<String> =
            self.extras.again.iter().filter(|(_, due)| is_due(due)).map(|(id, _)| id.clone()).collect();
        for id in ids {
            self.start_extra(&id);
        }
        let mut told = Vec::new();
        for (id, shown) in &mut self.extras.shown {
            if let Some((_, event)) = shown.waiting.take_if(|(due, _)| is_due(due)) {
                told.push((id.clone(), event));
            }
            if shown.update.is_some_and(|due| is_due(&due)) {
                shown.update = None;
                told.push((id.clone(), json!({ "type": "update" })));
            }
        }
        for (id, event) in told {
            let update = self.extra(&id).map_or(0, |manifest| manifest.update);
            if event["type"] == "update" {
                self.follow_names(&id);
            }
            self.tell_extra(&id, &event);
            if let Some(shown) = self.extras.shown.get_mut(&id).filter(|shown| shown.update.is_none()) {
                shown.update = next_update(update);
            }
        }
        if self.extras.wanted.2.is_some_and(|due| is_due(&due)) {
            self.extras.wanted.2 = None;
            let event =
                json!({ "type": "search", "number": self.extras.wanted.1, "text": self.extras.wanted.0 });
            for id in self.searching() {
                self.tell_extra(&id, &event);
            }
        }
        if self.extras.look.is_some_and(|due| is_due(&due)) {
            self.look_at_costs();
        }
    }

    /// When `follow_extras` has to be called again, if nothing happens before.
    pub fn extras_due(&self) -> Option<Instant> {
        let own = &self.extras;
        let shown =
            own.shown.values().flat_map(|shown| [shown.update, shown.waiting.as_ref().map(|(due, _)| *due)]);
        let others = [own.look, own.wanted.2].into_iter().chain(own.again.values().map(|due| Some(*due)));
        shown.chain(others).flatten().min()
    }

    /// Another network has other servers for names, and the room has the old file.
    fn follow_names(&mut self, id: &str) {
        let is_on_net = self.extra(id).is_some_and(|manifest| manifest.needs(&Right::Network));
        let old = self.extras.names.get(id).copied().flatten();
        if is_on_net && self.extras.running.contains_key(id) && old != names_of_network() {
            self.extras.running.remove(id);
        }
    }

    fn look_at_costs(&mut self) {
        let own = &self.extras;
        let all = own.running.iter().chain(own.helpers.values().map(|(id, helper)| (id, helper)));
        let running: Vec<(String, u32)> =
            all.filter_map(|(id, one)| Some((id.clone(), one.process()?))).collect();
        let pause = if own.is_seen { LOOK_NOW } else { LOOK };
        let is_nobody_there = own.running.is_empty() && own.helpers.is_empty();
        self.extras.look = (!is_nobody_there).then(|| Instant::now() + pause);
        if running.is_empty() {
            return;
        }
        let look = move || {
            let look = |(id, process): (String, u32)| {
                let (memory, time) = run::cost(process);
                let folder = extensions::data_folder(&id).unwrap_or_default();
                let (hidden, gone) = run::held(process);
                let disk = run::size_of(&folder, DISK).saturating_add(gone);
                (id, process, memory + hidden, time, disk)
            };
            running.into_iter().map(look).collect::<Vec<_>>()
        };
        self.worker.ask("cost of extensions", look, |shell, costs| {
            for (id, process, memory, time, disk) in costs {
                let is_it = |helper: &&mut (String, Running)| helper.1.process() == Some(process);
                if let Some((_, helper)) = shell.extras.helpers.values_mut().find(is_it) {
                    if memory > MEMORY || disk > DISK {
                        helper.end();
                    }
                    continue;
                }
                if shell.extras.running.get(&id).and_then(Running::process) != Some(process) {
                    continue;
                }
                let now = Instant::now();
                let (before, then) =
                    shell.extras.spent.insert(id.clone(), (time, now)).unwrap_or((time, now));
                let past = now.duration_since(then).as_secs_f32();
                let part = if past > 0.0 { time.saturating_sub(before).as_secs_f32() / past } else { 0.0 };
                shell.extras.costs.insert(id.clone(), (memory, part));
                // For a short time everybody may work.
                if memory > MEMORY || disk > DISK || part > PROCESSOR && past >= 0.9 * LOOK.as_secs_f32() {
                    shell.end_extra(&id, End::Costly);
                }
            }
        });
    }

    /// Whether somebody looks at the page with them.
    pub(super) fn see_costs(&mut self, is_seen: bool) {
        if std::mem::replace(&mut self.extras.is_seen, is_seen) != is_seen && is_seen {
            self.extras.look = Some(Instant::now());
        }
    }

    /// The look of the desktop has changed.
    pub(super) fn tell_look(&mut self) {
        let event = json!({ "type": "look", "dark": self.dark });
        let ids: Vec<String> = self.extras.running.keys().cloned().collect();
        ids.iter().for_each(|id| self.tell_extra(id, &event));
    }

    // ---- The search

    fn searching(&self) -> Vec<String> {
        let is_for = |one: &&Installed| one.manifest.as_ref().is_ok_and(|manifest| manifest.shows.search);
        let all = self.extras.all.iter().filter(is_for).map(|one| one.id.clone());
        all.filter(|id| self.may_run(id)).collect()
    }

    /// Asks them for this, if that is new.
    pub(super) fn ask_extras(&mut self, wanted: &str) {
        let own = &mut self.extras;
        if own.wanted.0 != wanted {
            own.found.clear();
            own.finds += 1;
            own.wanted = (wanted.to_string(), own.wanted.1 + 1, None);
            // One letter says nothing.
            if wanted.chars().count() > 1 && !self.searching().is_empty() {
                self.extras.wanted.2 = Some(Instant::now() + PAUSE);
            }
        }
    }

    /// What they have found for that.
    pub(super) fn found_by_extras(&self) -> Vec<(String, Found)> {
        let found = |(id, found): (&String, &Vec<Found>)| {
            let id = id.clone();
            found.clone().into_iter().map(move |one| (id.clone(), one)).collect::<Vec<_>>()
        };
        self.extras.found.iter().flat_map(found).collect()
    }

    /// The person has chosen what one has found.
    pub(super) fn choose_extra(&mut self, id: &str, found: &Found) {
        self.use_extra(id, &json!({ "type": "choose", "id": found.id, "text": self.extras.wanted.0 }));
    }

    pub(super) fn about_found(&self, id: &str, found: &Found) -> String {
        let name = self.extra(id).map_or(id, |manifest| &manifest.name);
        if found.text.is_empty() { name.to_string() } else { format!("{} · {name}", found.text) }
    }

    // ---- Files

    /// What can be done with all of these files, of all extensions that are on.
    pub(super) fn actions_for(&self, files: &[PathBuf]) -> Vec<(String, Action)> {
        let kinds: BTreeSet<&str> = files.iter().map(|file| kind_of(file)).collect();
        let mut all = Vec::new();
        for one in self.extras.all.iter().filter(|one| self.may_run(&one.id)) {
            let actions = one.manifest.as_ref().map(|manifest| &manifest.actions[..]).unwrap_or_default();
            let fitting = actions.iter().filter(|action| kinds.iter().all(|kind| fits(&action.kinds, kind)));
            all.extend(fitting.map(|action| (one.id.clone(), action.clone())));
        }
        all
    }

    /// Lets one do something with files, in a room of its own.
    pub fn do_with_files(&mut self, id: &str, action: &str, files: Vec<PathBuf>) {
        let known =
            self.extra(id).is_some_and(|manifest| manifest.actions.iter().any(|known| known.id == action));
        let files: Vec<PathBuf> = files.into_iter().filter(|file| file.is_absolute()).take(100).collect();
        let is_allowed =
            self.extras.choices.get(id).is_some_and(|choice| choice.allowed.contains(&Right::Files));
        // Not more than a computer can bear.
        if !known || !is_allowed || files.is_empty() || self.extras.helpers.len() >= 4 {
            return;
        }
        // The two talk in texts, and another file could have the name that is left of a damaged one.
        if let Some(file) = files.iter().find(|file| file.to_str().is_none()) {
            return self.tell_damaged(id, &file.to_string_lossy());
        }
        let name = |(index, file): (usize, &PathBuf)| {
            format!("/files/{index}/{}", file.file_name().unwrap_or_default().to_string_lossy())
        };
        let names: Vec<String> = files.iter().enumerate().map(name).collect();
        let Some(order) = self.order_for(id, files) else { return };
        self.extras.counter += 1;
        let number = self.extras.counter;
        let mut helper = run::start(order, number, self.worker.teller(), Self::hear_extra);
        helper.tell(&json!({ "type": "files", "action": action, "files": names }));
        helper.close();
        self.extras.shown.entry(id.to_string()).or_default().use_now();
        self.extras.helpers.insert(number, (id.to_string(), helper));
        self.extras.look.get_or_insert(Instant::now() + LOOK_NOW);
    }

    /// A file was chosen for an extension, but its name is no text.
    pub fn tell_damaged(&self, id: &str, file: &str) {
        let Some(name) = self.extra(id).map(|manifest| manifest.name.clone()) else { return };
        let file = crate::extensions::talk::clean(file, 300);
        self.send_message(&name, &name, &format!("{}: {file}", self.say(Word::DamagedName)));
    }

    /// Puts what they can do with files into the menu "Send To" of Thunar.
    fn offer_file_actions(&self) {
        let mut files = BTreeMap::new();
        for one in self.extras.all.iter().filter(|one| self.may_run(&one.id)) {
            for action in one.manifest.iter().flat_map(|manifest| &manifest.actions) {
                files.insert(format!("{SEND_TO}{}-{}.desktop", one.id, action.id), send_to(&one.id, action));
            }
        }
        self.worker.tell("files of extensions", move || {
            let Some(folder) =
                std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share/Thunar/sendto"))
            else {
                return;
            };
            for entry in folder.read_dir().into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with(SEND_TO) && !files.contains_key(&name) {
                    _ = std::fs::remove_file(entry.path());
                }
            }
            for (name, text) in files {
                let place = folder.join(name);
                if std::fs::read_to_string(&place).is_ok_and(|known| known == text) {
                    continue;
                }
                let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&place, text));
                if let Err(error) = written {
                    eprintln!("{}: {error}", place.display());
                }
            }
        });
    }
}

/// How our files in the folder of Thunar begin.
const SEND_TO: &str = "plumora-";

fn send_to(id: &str, action: &Action) -> String {
    let kinds: String = action.kinds.iter().map(|kind| format!("{kind};")).collect();
    let kinds = if kinds.is_empty() { String::new() } else { format!("MimeType={kinds}\n") };
    // Neither the identifier nor that of the action has a letter with a meaning here.
    let name = action.name.replace('\\', "\\\\");
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nIcon=/usr/share/plumora/pictures/extensions.png\n\
         Exec=plumora extension files {id} {} %F\n{kinds}",
        action.id
    )
}

/// The kind of a file, by its name.
fn kind_of(path: &Path) -> &'static str {
    if path.is_dir() {
        return "inode/directory";
    }
    let end = path.extension().map(|end| end.to_string_lossy().to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "txt" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "json" => "application/json",
        "mp3" => "audio/mpeg",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/x-wav",
        "flac" => "audio/flac",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        _ => "application/octet-stream",
    }
}

fn fits(kinds: &[String], kind: &str) -> bool {
    let fits = |wanted: &String| match wanted.strip_suffix('*') {
        Some(start) => kind.starts_with(start),
        None => wanted == kind,
    };
    kinds.is_empty() || kinds.iter().any(fits)
}

/// When `/etc/resolv.conf` was written, which other networks replace.
fn names_of_network() -> Option<SystemTime> {
    std::fs::metadata("/etc/resolv.conf").and_then(|about| about.modified()).ok()
}

/// After so many seconds. From a minute on, together with the clock on the bar: that wakes the computer once.
fn next_update(seconds: u32) -> Option<Instant> {
    let every = u64::from(seconds);
    let past = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let wait = match every {
        0 => return None,
        1..60 => Duration::from_secs(every),
        _ => Duration::from_secs(every - past.as_secs() % every) + Duration::from_millis(50),
    };
    Some(Instant::now() + wait)
}

/// The words are not on a command line, which others could read.
fn copy(text: String) {
    std::thread::spawn(move || {
        use std::io::Write;
        let mut order = std::process::Command::new("wl-copy");
        let order = order.args(["--type", "text/plain;charset=utf-8"]).stdin(std::process::Stdio::piped());
        let done = order.spawn().and_then(|mut child| {
            if let Some(mut input) = child.stdin.take() {
                input.write_all(text.as_bytes())?;
            }
            child.wait()
        });
        if let Err(error) = done {
            eprintln!("wl-copy: {error}");
        }
    });
}

fn is_picture(name: &str) -> bool {
    name.ends_with(".png")
}

fn pictures_in(rows: &[Line], wanted: &mut BTreeSet<String>) {
    for row in rows {
        match row {
            Line::Picture { file, .. } => _ = wanted.insert(file.clone()),
            Line::Value { icon, .. } | Line::Item { icon, .. } => _ = wanted.insert(icon.clone()),
            Line::Buttons(buttons) => wanted.extend(buttons.iter().map(|button| button.icon.clone())),
            Line::List(rows) => pictures_in(rows, wanted),
            _ => {}
        }
    }
}

/// These pictures, as long as there is room for them. One that cannot be shown stays empty.
fn read_pictures(
    folder: &Path,
    data: Option<&Path>,
    wanted: BTreeSet<String>,
    mut left: usize,
) -> Vec<(String, Option<Picture>)> {
    let read = |name: String| {
        let picture = read_picture(folder, data, &name).filter(|(.., pixels)| pixels.len() <= left);
        left -= picture.as_ref().map_or(0, |(.., pixels)| pixels.len());
        (name, picture)
    };
    wanted.into_iter().map(read).collect()
}

/// The picture that an extension has beside its name, if it is a file. Its data has none for that: it could change it.
fn face_of(one: &Installed) -> Option<(String, Picture)> {
    let picture = read_picture(&one.folder, None, &one.manifest.as_ref().ok()?.icon)?;
    (picture.2.len() <= FACE).then(|| (one.id.clone(), picture))
}

/// A picture of an extension: only from its own folder or from its data, and not too large.
fn read_picture(folder: &Path, data: Option<&Path>, name: &str) -> Option<(u32, u32, Vec<u8>)> {
    const FILE: u64 = 4 << 20;
    const POINTS: usize = 2000 * 2000 * 4;
    let bytes = match name.strip_prefix("/data/") {
        Some(name) => run::read_inside(data?, name, FILE),
        None => run::read_inside(folder, name.strip_prefix("/extension/").unwrap_or(name), FILE),
    };
    let picture = decode_png(std::io::Cursor::new(bytes.ok()?), POINTS).ok()?;
    Some(picture).filter(|(width, height, _)| (1..=2000).contains(width) && (1..=2000).contains(height))
}

impl Shown {
    /// The person has done something with it.
    fn use_now(&mut self) {
        (self.clicked, self.deeds) = (Some(Instant::now()), 0);
    }

    /// Keeps what the person has typed, unless the extension says something new for that field.
    fn take_fields(&mut self, board: &Rows) {
        let mut fields = Vec::new();
        fn look<'a>(rows: &'a [Line], fields: &mut Vec<(&'a String, &'a String)>) {
            for row in rows {
                match row {
                    Line::Field { id, value, .. } => fields.push((id, value)),
                    Line::List(rows) => look(rows, fields),
                    _ => {}
                }
            }
        }
        look(&board.rows, &mut fields);
        for (id, value) in fields {
            if self.fields.get(id).is_none_or(|(said, _)| said != value) {
                self.fields.insert(id.clone(), (value.clone(), value.clone()));
            }
        }
        // Nobody can make this grow.
        while self.fields.len() > 100 {
            self.fields.pop_first();
        }
    }
}

#[cfg(test)]
mod tests;
