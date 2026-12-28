//! The screen reader Orca: whether one is there, and the start and the end of it. What it reads is in `access`.

use crate::bars::Edge;
use crate::shell::{Shell, View, keep, kept};
use crate::system::Hands;
use crate::words::Word;
use crate::worker::Teller;
use crate::{apps, bus};
use alovira::access::AccessRequest;
use std::process::Command;
use std::time::{Duration, Instant};
use zbus::blocking::{Connection, MessageIterator, fdo::DBusProxy};
use zbus::names::BusName;
use zbus::zvariant::Value;
use zbus::{MatchRule, Message, message};

const PROGRAM: &str = "orca";
const KEPT: &str = "screen-reader";

/// The service that says whether a screen reader is there.
const STATUS: &str = "org.a11y.Bus";
const STATUS_PLACE: &str = "/org/a11y/bus";
const STATUS_FACE: &str = "org.a11y.Status";

/// From here Orca gets the keys. It looks for this name only once, when it starts.
const KEYS: &str = "org.freedesktop.a11y.Manager";
const PATIENCE: Duration = Duration::from_secs(2);
/// So long it can take to end, and until then no second one starts.
const FAREWELL: Duration = Duration::from_secs(8);
/// So long it may say goodbye before it is ended.
const GOODBYE: Duration = Duration::from_secs(3);

/// So long the last news can be found in the tree, and so much of it.
const FRESH: Duration = Duration::from_secs(10);
const LONGEST: usize = 1000;

#[derive(Default)]
pub struct Reader {
    /// Whether some screen reader is there now, also one that somebody has started in another way.
    pub is_on: bool,
    /// Whether the person wants Orca in every session.
    pub is_wanted: bool,
    /// Whether the login has a button for it.
    pub is_offered: bool,
    left: Option<Instant>,
    /// What it shall say by itself, with a number, for a moment.
    pub news: Option<(u64, String, Instant)>,
    /// The screen whose bar says it.
    pub speaker: Option<(u32, Edge)>,
    /// What it wants from the parts of the views: the view with its screen, the part and the deed.
    pub asked: Vec<((View, u32, Edge), u64, AccessRequest)>,
}

pub fn is_wanted() -> bool {
    kept(KEPT).is_some_and(|text| text.trim() == "on")
}

pub fn is_installed() -> bool {
    apps::is_there(PROGRAM)
}

/// Whether Orca runs, also one that somebody has started in another way.
pub fn is_running() -> bool {
    let user = rustix::process::getuid().as_raw().to_string();
    let output = Command::new("pgrep").args(["-u", &user, "-x", PROGRAM]).output();
    output.is_ok_and(|output| output.status.success())
}

/// Starts it when the compositor is ready to give it the keys. Without them it still reads, but does not hear
/// its own shortcuts.
fn start(is_leaving: bool) {
    if is_running() && !is_leaving {
        return;
    }
    if let Ok(bus) = Connection::session() {
        let since = Instant::now();
        while !has_owner(&bus, KEYS) && since.elapsed() < PATIENCE {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let mut words = vec![PROGRAM.to_string()];
    words.extend(is_leaving.then(|| "--replace".to_string()));
    apps::start(&words);
}

fn stop() {
    let user = rustix::process::getuid().as_raw().to_string();
    let ask = |sign: &str| _ = Command::new("pkill").args([sign, "-u", &user, "-x", PROGRAM]).status();
    ask("-TERM");
    // While Orca still starts, it ends what has not begun yet, begins, and hears nothing any more.
    let since = Instant::now();
    while is_running() {
        if since.elapsed() >= GOODBYE {
            ask("-KILL");
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    // Orca leaves it on, and then every program goes on describing itself to nobody.
    if let Ok(bus) = Connection::session()
        && has_owner(&bus, STATUS)
    {
        let value = (STATUS_FACE, "IsEnabled", Value::from(false));
        let place = (STATUS_PLACE, "org.freedesktop.DBus.Properties");
        if let Err(error) = bus.call_method(Some(STATUS), place.0, Some(place.1), "Set", &value) {
            eprintln!("programs still think that there is a screen reader: {error}");
        }
    }
}

impl Shell {
    pub fn set_reader(&mut self, on: bool) {
        if on && !is_installed() {
            // It asks whether to install it. At the login nobody may do that.
            if self.login.is_none() && apps::is_there("undora") {
                return crate::shell::run(&["undora", "screen-reader"]);
            }
            let (title, text) = (self.say(Word::ScreenReader), self.say(Word::ReaderMissing));
            let (title, text) = (title.to_string(), text.to_string());
            self.worker.tell(KEPT, move || {
                let icon = "preferences-desktop-accessibility";
                let notice = bus::Notice {
                    program: "Plumora",
                    icon,
                    title: &title,
                    text: &text,
                    ..Default::default()
                };
                if let Err(error) = bus::show(&notice) {
                    eprintln!("nobody hears that the screen reader is missing: {error}");
                }
            });
            return;
        }
        self.reader.is_wanted = on;
        keep(KEPT, if on { "on\n" } else { "off\n" });
        let is_login = self.login.is_some();
        let left = std::mem::replace(&mut self.reader.left, (!on).then(Instant::now));
        let is_leaving = left.is_some_and(|left| left.elapsed() < FAREWELL);
        self.worker.tell(KEPT, move || {
            if !is_login {
                // The compositor gives the keys to nobody while this is off.
                Hands::read().set();
            }
            if on { start(is_leaving) } else { stop() }
        });
    }

    /// Lets a screen reader say something at once, such as a message that has come.
    pub fn say_aloud(&mut self, text: &str) {
        if !self.reader.is_on || self.is_locked || text.trim().is_empty() {
            return;
        }
        let number = self.reader.news.as_ref().map_or(0, |(number, ..)| number + 1);
        self.reader.news = Some((number, text.chars().take(LONGEST).collect(), Instant::now()));
    }

    /// The news that belong into the tree now.
    pub fn news(&self) -> Option<(u64, &str)> {
        let (number, text, since) = self.reader.news.as_ref()?;
        (since.elapsed() < FRESH).then_some((*number, text))
    }

    /// The key for it. One that has ended by itself comes back: then the system still says that one is there.
    pub fn toggle_reader(&mut self) {
        self.worker.ask("reader key", is_running, |shell, is_there| shell.set_reader(!is_there));
    }

    /// At the start of the desktop.
    pub fn follow_reader(&mut self) {
        // The desktop may have started again behind the lock.
        self.worker.ask("lock", crate::lock::is_there, |shell, is_locked| shell.is_locked |= is_locked);
        self.reader.is_offered = is_installed();
        self.reader.is_wanted = is_wanted() && self.reader.is_offered;
        if self.reader.is_wanted {
            self.worker.tell(KEPT, || start(false));
        }
        let teller = self.worker.teller();
        std::thread::spawn(move || {
            if let Err(error) = watch(&teller) {
                eprintln!("a screen reader is not noticed: {error}");
            }
        });
    }
}

/// Waits for a screen reader, as long as the desktop is there. Nothing is started by asking for it.
fn watch(teller: &Teller) -> zbus::Result<()> {
    let bus = Connection::session()?;
    let news = MessageIterator::from(&bus);
    let proxy = DBusProxy::new(&bus)?;
    let signal = || MatchRule::builder().msg_type(message::Type::Signal);
    let owners = signal().sender("org.freedesktop.DBus")?.member("NameOwnerChanged")?.arg(0, STATUS)?;
    proxy.add_match_rule(owners.build())?;
    let changes = signal().sender(STATUS)?.path(STATUS_PLACE)?.member("PropertiesChanged")?;
    proxy.add_match_rule(changes.build())?;
    let mut is_on = has_owner(&bus, STATUS) && is_enabled(&bus);
    if is_on {
        teller.tell(|shell| shell.reader.is_on = true);
    }
    for message in news {
        if !says_something(&message?) {
            continue;
        }
        let now = has_owner(&bus, STATUS) && is_enabled(&bus);
        if std::mem::replace(&mut is_on, now) != now {
            teller.tell(move |shell| shell.reader.is_on = now);
        }
    }
    Ok(())
}

fn says_something(message: &Message) -> bool {
    let header = message.header();
    let member = header.member().map(|member| member.as_str());
    header.message_type() == message::Type::Signal
        && matches!(member, Some("NameOwnerChanged" | "PropertiesChanged"))
}

fn has_owner(bus: &Connection, name: &str) -> bool {
    let name = BusName::try_from(name);
    DBusProxy::new(bus).is_ok_and(|proxy| name.is_ok_and(|name| proxy.name_has_owner(name).unwrap_or(false)))
}

fn is_enabled(bus: &Connection) -> bool {
    let face = Some("org.freedesktop.DBus.Properties");
    let answer = bus.call_method(Some(STATUS), STATUS_PLACE, face, "Get", &(STATUS_FACE, "IsEnabled"));
    let is_on = |answer: Message| {
        let body = answer.body();
        let value: Value = body.deserialize().ok()?;
        bool::try_from(value).ok()
    };
    answer.ok().and_then(is_on).unwrap_or(false)
}
