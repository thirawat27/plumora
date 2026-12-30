//! Finds the signs of all programs on the bus, and hears when they change. Programs look for one who gathers
//! them, the watcher. That is the desktop, unless another program does it already: then the desktop asks it.
//!
//! The thread that hears the bus never waits for an answer, because the answers come through it. Each sign is
//! read in a thread of its own, so that a program that hangs keeps nobody waiting.

use super::item::{self, Place, Sign, Status};
use super::wire::{Reader, read};
use crate::dbus::{self, Connection, MessageIterator, refusal};
use crate::shell::Shell;
use crate::worker::Teller;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};
use zbus::Message;
use zbus::message::{Builder, Flags, Header, Type};
use zbus::object_server::SignalEmitter;

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const PLACE: &str = "/StatusNotifierWatcher";
const BUS: &str = "org.freedesktop.DBus";
/// The names under which signs can be before a watcher is there.
const ITEMS: [&str; 2] = ["org.kde.StatusNotifierItem-", "org.freedesktop.StatusNotifierItem-"];

/// How long a program may take to answer.
const PATIENCE: Duration = Duration::from_secs(3);
/// Signals come together. The sign is read once for those within this time.
const PAUSE: Duration = Duration::from_millis(40);
/// One that moves all the time is read more seldom after a while, and the bar is not drawn more often than
/// this for all of them together.
const MOVING: (u32, Duration) = (20, Duration::from_millis(250));
const TOGETHER: Duration = Duration::from_millis(100);
/// How often one that does not answer is asked again, and after which time.
const TRIES: u32 = 3;
const TRY_AGAIN: Duration = Duration::from_secs(5);
/// Nor is a bus that is not there looked for more often than this after some time.
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
/// How many signs there can be, and how many of one program.
const MOST: usize = 64;
const MOST_OF_ONE: usize = 16;

pub struct Service {
    bus: Connection,
    teller: Teller,
    /// Sends what nobody waits for, in its order.
    out: Sender<Message>,
    state: Mutex<State>,
    /// Whether the shell knows already that the open menu has changed.
    has_told: AtomicBool,
}

#[derive(Default)]
struct State {
    items: Vec<Item>,
    /// How many are on their way in.
    coming: usize,
    /// The connection of another watcher.
    other: Option<String>,
    /// Whether the desktop itself is the watcher.
    is_watcher: bool,
    /// The menu that is open: its program and its path.
    menu: Option<Place>,
    /// When the shell heard of the signs last, and whether it will hear of them soon.
    told: Option<Instant>,
    will_tell: bool,
    is_over: bool,
}

struct Item {
    place: Place,
    /// The name with which it has come, if it has one.
    name: Option<String>,
    sign: Option<Arc<Sign>>,
    is_read: bool,
    /// Whether it has changed while it was read.
    is_old: bool,
}

/// How others see an item: by its name if it has one, and its path.
fn said(item: &Item) -> String {
    format!("{}{}", item.name.as_ref().unwrap_or(&item.place.owner), item.place.path)
}

/// Begins a call whose answer nobody needs.
pub fn quiet<'a>(owner: &'a str, path: &'a str, interface: &'a str, member: &'a str) -> Option<Builder<'a>> {
    let call = Message::method_call(path, member).destination(owner).interface(interface);
    Some(call.with_flags(Flags::NO_REPLY_EXPECTED))
}

/// Asks the bus itself, and waits for the answer.
macro_rules! ask_bus {
    ($bus:expr, $member:literal, $body:expr) => {
        $bus.call_method(Some(BUS), "/org/freedesktop/DBus", Some(BUS), $member, $body)
    };
}

/// What programs call.
struct Watcher(Arc<OnceLock<Weak<Service>>>);

impl Watcher {
    fn service(&self) -> Option<Arc<Service>> {
        self.0.get()?.upgrade()
    }
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: Header<'_>,
    ) -> zbus::fdo::Result<()> {
        let sender = header.sender().map(|sender| sender.to_string()).unwrap_or_default();
        let is_taken = self.service().is_some_and(|known| known.add(service, &sender));
        let refused = || zbus::fdo::Error::InvalidArgs("there is no such item, or there are too many".into());
        is_taken.then_some(()).ok_or_else(refused)
    }

    /// The desktop shows them itself, and needs no other host.
    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.service().map_or(Vec::new(), |service| service.open().items.iter().map(said).collect())
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

/// Begins to look for signs, in a thread that goes on until `stop`. A bus that ends can come back.
pub fn start(teller: Teller) {
    let run = move || {
        let mut pause = TRY_AGAIN;
        loop {
            let start = Instant::now();
            match run(teller.clone()) {
                Ok(true) => return,
                Ok(false) => eprintln!("the bus of the session has ended"),
                Err(error) => {
                    eprintln!("the signs of programs in the background are not shown: {error}");
                }
            }
            pause = if start.elapsed() > LONGEST_PAUSE { TRY_AGAIN } else { (pause * 2).min(LONGEST_PAUSE) };
            std::thread::sleep(pause);
        }
    };
    if let Err(error) = std::thread::Builder::new().name("tray".into()).spawn(run) {
        eprintln!("the signs of programs in the background are not shown: {error}");
    }
}

/// Returns whether nobody wants to see signs any more.
fn run(teller: Teller) -> zbus::Result<bool> {
    let known = Arc::new(OnceLock::new());
    let bus =
        dbus::Builder::session().method_timeout(PATIENCE).serve_at(PLACE, Watcher(known.clone())).build()?;
    let heard = MessageIterator::from(&bus);
    let (out, waiting) = channel::<Message>();
    let voice = bus.clone();
    std::thread::Builder::new()
        .spawn(move || waiting.iter().for_each(|message| _ = voice.send(&message)))
        .map_err(|error| zbus::Error::Failure(error.to_string()))?;
    let service =
        Arc::new(Service { bus, teller, out, state: Mutex::default(), has_told: AtomicBool::new(false) });
    _ = known.set(Arc::downgrade(&service));
    let given = service.clone();
    service.teller.tell(move |shell| shell.take_tray(given));

    service.follow_name(WATCHER, true);
    let first = service.clone();
    spawn(move || first.introduce());
    for message in heard.map_while(Result::ok) {
        if message.message_type() == Type::Signal {
            service.hear(&message);
        }
        if service.open().is_over {
            break;
        }
    }
    let mut state = service.open();
    state.items.clear();
    service.tell(&mut state);
    let is_over = state.is_over;
    drop(state);
    let lost = service.clone();
    service.teller.tell(move |shell| shell.lose_tray(&lost));
    Ok(is_over)
}

fn spawn(work: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().spawn(work) {
        eprintln!("a sign of a program is not read: {error}");
    }
}

impl Service {
    fn open(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn stop(&self) {
        self.open().is_over = true;
        // The thread that hears the bus ends with it.
        let bus = self.bus.clone();
        spawn(move || _ = bus.close());
    }

    /// Sends something without waiting.
    pub fn send(&self, message: Option<Message>) {
        _ = message.map(|message| self.out.send(message));
    }

    /// Hears a kind of signals from now on, or no longer.
    fn follow(&self, rule: &str, on: bool) {
        let member = if on { "AddMatch" } else { "RemoveMatch" };
        let call = quiet(BUS, "/org/freedesktop/DBus", BUS, member);
        self.send(call.and_then(|call| call.build(&(rule,)).ok()));
    }

    fn follow_name(&self, name: &str, on: bool) {
        self.follow(&format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{name}'"), on);
    }

    /// The signals of a program from one of its places.
    fn follow_place(&self, place: &Place, on: bool) {
        self.follow(&format!("type='signal',sender='{}',path='{}'", place.owner, place.path), on);
    }

    fn follow_item(&self, item: &Item, on: bool) {
        self.follow_name(&item.place.owner, on);
        if let Some(name) = &item.name {
            self.follow_name(name, on);
        }
        self.follow_place(&item.place, on);
    }

    fn owner_of(&self, name: &str) -> Option<String> {
        let answer = ask_bus!(self.bus, "GetNameOwner", &(name,)).ok()?;
        read(&answer, "s", |reader| reader.text().map(str::to_string))
    }

    fn is_me(&self, owner: &str) -> bool {
        self.bus.unique_name().is_some_and(|name| name.as_str() == owner)
    }

    /// Takes the name of the watcher, or waits in the queue for it, and finds who was there before.
    fn introduce(self: &Arc<Self>) {
        // Some look for such a name of a host.
        let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        for name in [host.as_str(), WATCHER] {
            if let Err(error) = ask_bus!(self.bus, "RequestName", &(name, 0_u32)) {
                eprintln!("{name}: {error}");
            }
        }
        self.follow_watcher(self.owner_of(WATCHER));
        let Ok(names) = ask_bus!(self.bus, "ListNames", &()) else { return };
        let mut found = Vec::new();
        read(&names, "as", |reader| {
            reader.list(4, |reader| {
                let name = reader.text()?;
                if ITEMS.iter().any(|start| name.starts_with(start)) {
                    found.push(name.to_string());
                }
                Some(true)
            })
        });
        found.iter().for_each(|name| _ = self.add(name, ""));
    }

    /// Another program gathers the signs now, or the desktop does. This waits for answers.
    fn follow_watcher(self: &Arc<Self>, owner: Option<String>) {
        let is_watcher = owner.as_ref().is_some_and(|owner| self.is_me(owner));
        let other = owner.filter(|_| !is_watcher);
        let before = {
            let mut state = self.open();
            if state.other == other && state.is_watcher == is_watcher {
                return;
            }
            state.is_watcher = is_watcher;
            std::mem::replace(&mut state.other, other.clone())
        };
        let place = |owner: String| Place { owner, path: PLACE.to_string() };
        if let Some(before) = before {
            self.follow_place(&place(before), false);
        }
        if is_watcher {
            self.emit("StatusNotifierHostRegistered", None);
        }
        let Some(other) = other else { return };
        self.follow_place(&place(other.clone()), true);
        let call = |interface: &str, member: &str, body: &[&str]| match body {
            [one] => self.bus.call_method(Some(other.as_str()), PLACE, Some(interface), member, &(one,)),
            _ => self.bus.call_method(
                Some(other.as_str()),
                PLACE,
                Some(interface),
                member,
                &(body[0], body[1]),
            ),
        };
        let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
        _ = call(WATCHER, "RegisterStatusNotifierHost", &[&host]);
        let Ok(answer) =
            call("org.freedesktop.DBus.Properties", "Get", &[WATCHER, "RegisteredStatusNotifierItems"])
        else {
            return;
        };
        let mut found = Vec::new();
        read(&answer, "v", |reader| {
            reader.any(|kind, reader| {
                (kind == "as").then_some(())?;
                reader.list(4, |reader| {
                    found.push(reader.text()?.to_string());
                    Some(found.len() < MOST)
                })
            })
        });
        found.iter().for_each(|text| _ = self.add(text, ""));
    }

    fn emit(&self, member: &str, text: Option<&str>) {
        let signal = || {
            let signal = Message::signal(PLACE, WATCHER, member);
            match text {
                Some(text) => signal.build(&(text,)).ok(),
                None => signal.build(&()).ok(),
            }
        };
        self.send(signal());
    }

    /// Somebody says that there is a sign. Returns whether that is possible.
    fn add(self: &Arc<Self>, text: &str, sender: &str) -> bool {
        let Some(place) = item::place(text, sender) else { return false };
        {
            let mut state = self.open();
            if state.is_over || state.items.len() + state.coming >= MOST {
                return false;
            }
            state.coming += 1;
        }
        let service = self.clone();
        spawn(move || {
            service.take_in(place);
            service.open().coming -= 1;
        });
        true
    }

    fn take_in(self: &Arc<Self>, mut place: Place) {
        let mut name = None;
        if !place.owner.starts_with(':') {
            let Some(owner) = self.owner_of(&place.owner) else { return };
            name = Some(std::mem::replace(&mut place.owner, owner));
        }
        let text = {
            let mut state = self.open();
            if let Some(known) = state.items.iter_mut().find(|item| item.place == place) {
                if known.name.is_none()
                    && let Some(name) = name
                {
                    self.follow_name(&name, true);
                    known.name = Some(name);
                }
                None
            } else if state.items.iter().filter(|item| item.place.owner == place.owner).count() >= MOST_OF_ONE
            {
                return;
            } else {
                let item = Item { place: place.clone(), name, sign: None, is_read: false, is_old: false };
                self.follow_item(&item, true);
                let text = said(&item);
                state.items.push(item);
                state.is_watcher.then_some(text)
            }
        };
        if let Some(text) = text {
            self.emit("StatusNotifierItemRegistered", Some(&text));
        }
        self.read(&place);
    }

    fn remove(self: &Arc<Self>, is_gone: impl Fn(&Item) -> bool) {
        let (gone, is_watcher) = {
            let mut state = self.open();
            let gone: Vec<Item> = state.items.extract_if(.., |item| is_gone(item)).collect();
            (gone, state.is_watcher)
        };
        for item in &gone {
            self.follow_item(item, false);
            if is_watcher {
                self.emit("StatusNotifierItemUnregistered", Some(&said(item)));
            }
        }
        if gone.iter().any(|item| item.sign.is_some()) {
            self.tell_signs();
        }
    }

    fn hear(self: &Arc<Self>, message: &Message) {
        let header = message.header();
        let (Some(sender), Some(path), Some(member)) = (header.sender(), header.path(), header.member())
        else {
            return;
        };
        let (sender, path, member) = (sender.as_str(), path.as_str(), member.as_str());
        if sender == BUS {
            if member == "NameOwnerChanged" {
                self.hear_of_name(message);
            }
            return;
        }
        let (is_menu, is_other) = {
            let state = self.open();
            let is_menu = state.menu.as_ref().is_some_and(|menu| menu.owner == sender && menu.path == path);
            (is_menu, path == PLACE && state.other.as_deref() == Some(sender))
        };
        if is_menu
            && matches!(member, "LayoutUpdated" | "ItemsPropertiesUpdated")
            && !self.has_told.swap(true, Ordering::Relaxed)
        {
            self.teller.tell(|shell| shell.read_menu_again());
        }
        if is_other {
            let text = read(message, "s", |reader| reader.text().map(str::to_string)).unwrap_or_default();
            match member {
                "StatusNotifierItemRegistered" => _ = self.add(&text, ""),
                "StatusNotifierItemUnregistered" => self.remove(|item| {
                    said(item) == text || format!("{}{}", item.place.owner, item.place.path) == text
                }),
                _ => {}
            }
        }
        // Everything that it says there is about it.
        self.read(&Place { owner: sender.to_string(), path: path.to_string() });
    }

    /// A program has come or gone.
    fn hear_of_name(self: &Arc<Self>, message: &Message) {
        let names = |reader: &mut Reader| {
            let (name, _, new) = (reader.text()?, reader.text()?, reader.text()?);
            Some((name.to_string(), new.to_string()))
        };
        let Some((name, new)) = read(message, "sss", names) else { return };
        if name == WATCHER {
            let service = self.clone();
            // It can have changed again meanwhile.
            return spawn(move || service.follow_watcher(service.owner_of(WATCHER)));
        }
        self.remove(|item| {
            item.place.owner == name || item.name.as_ref() == Some(&name) && item.place.owner != new
        });
    }

    /// Reads a sign, unless that is done already: then it is read once more after it.
    fn read(self: &Arc<Self>, place: &Place) {
        let is_first = {
            let mut state = self.open();
            let Some(item) = state.items.iter_mut().find(|item| item.place == *place) else { return };
            if std::mem::replace(&mut item.is_read, true) {
                item.is_old = true;
                return;
            }
            item.sign.is_none()
        };
        let (service, place) = (self.clone(), place.clone());
        spawn(move || {
            if !is_first {
                std::thread::sleep(PAUSE);
            }
            service.read_now(&place);
        });
    }

    fn read_now(self: &Arc<Self>, place: &Place) {
        let (mut tries, mut turns) = (0, 0);
        loop {
            if let Some(item) = self.open().items.iter_mut().find(|item| item.place == *place) {
                item.is_old = false;
            }
            let start = Instant::now();
            let sign = item::ask(&self.bus, place);
            // One that changes all the time and sends large pictures gets no more than a fifth of a processor.
            turns += 1;
            let least = if turns > MOVING.0 { MOVING.1 } else { PAUSE * 2 };
            let pause = (start.elapsed() * 4).clamp(least, TRY_AGAIN);
            if sign == Err(true) {
                return self.remove(|item| item.place == *place);
            }
            tries = if sign.is_ok() { 0 } else { tries + 1 };
            let (is_new, is_done) = {
                let mut state = self.open();
                let Some(item) = state.items.iter_mut().find(|item| item.place == *place) else { return };
                let is_new = sign.as_ref().is_ok_and(|sign| item.sign.as_deref() != Some(sign));
                if is_new {
                    item.sign = sign.ok().map(Arc::new);
                }
                // One that has never answered may only be busy with its start.
                let is_waiting = (1..TRIES).contains(&tries) && item.sign.is_none();
                item.is_read = item.is_old || is_waiting;
                (is_new, !item.is_read)
            };
            if is_new {
                self.tell_signs();
            }
            if is_done {
                return;
            }
            std::thread::sleep(if tries > 0 { TRY_AGAIN } else { pause });
        }
    }

    /// Tells the shell what there is to show, now or in a moment.
    fn tell_signs(self: &Arc<Self>) {
        let mut state = self.open();
        if state.will_tell {
            return;
        }
        let Some(rest) = state.told.and_then(|told| TOGETHER.checked_sub(told.elapsed())) else {
            return self.tell(&mut state);
        };
        state.will_tell = true;
        let service = self.clone();
        spawn(move || {
            std::thread::sleep(rest);
            service.tell(&mut service.open());
        });
    }

    fn tell(&self, state: &mut State) {
        // Whoever has stopped it has taken its signs away, and another one may have shown new ones since then.
        if state.is_over {
            return;
        }
        (state.told, state.will_tell) = (Some(Instant::now()), false);
        let shown = state.items.iter().filter_map(|item| Some((item.place.clone(), item.sign.clone()?)));
        let signs: Vec<_> = shown.filter(|(_, sign)| sign.status != Status::Passive).collect();
        // While the state is held, so that the newest one is told last.
        self.teller.tell(move |shell: &mut Shell| shell.take_signs(signs));
    }

    /// Does what a click on a sign means. Returns whether its program knows that; one that does not answer
    /// may still do it.
    pub fn activate(&self, place: &Place, sign: &Sign, at: (i32, i32), word: Option<Message>) -> bool {
        _ = word.map(|word| self.bus.send(&word));
        let owner = Some(place.owner.as_str());
        let answer = self.bus.call_method(owner, place.path.as_str(), Some(sign.interface), "Activate", &at);
        !answer.is_err_and(|error| refusal(&error).is_some())
    }

    /// Gives the program of a sign the word with which it can take the front.
    pub fn front(place: &Place, sign: &Sign, word: &str) -> Option<Message> {
        let call = || quiet(&place.owner, &place.path, sign.interface, "ProvideXdgActivationToken");
        if word.is_empty() { None } else { call()?.build(&(word,)).ok() }
    }

    /// Tells the program of a sign something at once.
    pub fn say(
        &self,
        place: &Place,
        sign: &Sign,
        member: &str,
        with: impl FnOnce(Builder) -> zbus::Result<Message>,
    ) {
        let call = quiet(&place.owner, &place.path, sign.interface, member);
        self.send(call.and_then(|call| with(call).ok()));
    }

    pub fn menu(&self, menu: &Place, parent: i32, opens: bool) -> Option<Vec<super::menu::Line>> {
        self.has_told.store(false, Ordering::Relaxed);
        super::menu::ask(&self.bus, &menu.owner, &menu.path, parent, opens)
    }

    /// Hears from now on when this menu changes.
    pub fn follow_menu(&self, menu: Option<Place>) {
        let before = {
            let mut state = self.open();
            if state.menu == menu {
                return;
            }
            std::mem::replace(&mut state.menu, menu.clone())
        };
        if let Some(before) = before {
            self.follow_place(&before, false);
        }
        if let Some(menu) = menu {
            self.follow_place(&menu, true);
        }
    }
}
