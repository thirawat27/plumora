//! The services on the bus of the session by which programs keep the screen on or the computer awake, such as
//! while a film plays or a file is copied. The desktop shows who does, and the person can refuse it.

use crate::power::line;
use crate::system;
use crate::worker::Teller;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use zbus::blocking::fdo::DBusProxy;
use zbus::blocking::{Connection, connection};
use zbus::fdo::{self, RequestNameFlags};
use zbus::message::Header;

/// More at once is no program that means well.
const MOST: usize = 128;
const MOST_OF_ONE: usize = 16;
const LONGEST: usize = 60;
/// So long counts that a program says once that somebody is there. They repeat it before the minute is over.
const LEASE: Duration = Duration::from_secs(60);

/// What a program wants.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Wish {
    /// That the screen stays on and does not lock.
    Screen,
    /// Only that the computer does not sleep.
    Work,
}

#[derive(Debug)]
struct Request {
    /// What the program gives back to end it.
    number: u32,
    /// The name of its connection on the bus.
    client: String,
    /// The number of its process, once the bus has told it. Until then the request does not count.
    process: Option<u32>,
    wish: Wish,
    name: String,
    reason: String,
    until: Option<Instant>,
}

/// A program that keeps the computer awake, or would like to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Asker {
    pub process: u32,
    pub name: String,
    pub reason: String,
    /// Whether the person lets it.
    pub allowed: bool,
}

#[derive(Default, Debug)]
struct Requests {
    all: Vec<Request>,
    last: u32,
    /// The processes that the person has refused.
    refused: Vec<u32>,
}

impl Requests {
    fn add(&mut self, client: &str, wish: Wish, name: &str, reason: &str) -> Option<u32> {
        let own = self.all.iter().filter(|request| request.client == client).count();
        if self.all.len() >= MOST || own >= MOST_OF_ONE {
            return None;
        }
        loop {
            // Never 0, which programs take for "none".
            self.last = self.last.wrapping_add(1).max(1);
            if self.all.iter().all(|request| request.number != self.last) {
                break;
            }
        }
        self.all.push(Request {
            number: self.last,
            client: client.to_string(),
            process: None,
            wish,
            name: line(name, LONGEST),
            reason: line(reason, LONGEST),
            until: None,
        });
        Some(self.last)
    }

    fn know(&mut self, number: u32, process: u32) {
        if let Some(request) = self.all.iter_mut().find(|request| request.number == number) {
            request.process = Some(process);
        }
    }

    /// Nobody ends what another program has asked for.
    fn end(&mut self, client: &str, number: u32) {
        self.all.retain(|request| request.number != number || request.client != client);
    }

    /// A program has left the bus.
    fn leave(&mut self, client: &str) {
        self.all.retain(|request| request.client != client);
        let all = &self.all;
        // One that has only opened another connection stays refused.
        self.refused.retain(|process| {
            all.iter().any(|request| request.process == Some(*process))
                || Path::new(&format!("/proc/{process}")).exists()
        });
    }

    fn drop_old(&mut self, now: Instant) {
        self.all.retain(|request| request.until.is_none_or(|until| until > now));
    }

    fn holds(&self, wishes: &[Wish]) -> bool {
        let is_allowed = |process: &u32| !self.refused.contains(process);
        self.all
            .iter()
            .any(|request| wishes.contains(&request.wish) && request.process.as_ref().is_some_and(is_allowed))
    }

    /// Each program once, with the first reason that it gives.
    fn askers(&self) -> Vec<Asker> {
        let mut askers: Vec<Asker> = Vec::new();
        for request in &self.all {
            let Some(process) = request.process else { continue };
            match askers.iter_mut().find(|asker| asker.process == process) {
                Some(asker) if asker.reason.is_empty() => asker.reason.clone_from(&request.reason),
                Some(_) => {}
                None => askers.push(Asker {
                    process,
                    name: request.name.clone(),
                    reason: request.reason.clone(),
                    allowed: !self.refused.contains(&process),
                }),
            }
        }
        askers
    }

    fn allow(&mut self, process: u32, on: bool) {
        self.refused.retain(|refused| *refused != process);
        if !on && self.refused.len() < MOST {
            self.refused.push(process);
        }
    }
}

/// What the requests mean for the desktop now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// Whether the screen stays on, and whether the computer does not sleep by itself.
    pub screen: bool,
    pub work: bool,
    pub askers: Vec<Asker>,
    /// When one of them ends by itself.
    pub until: Option<Instant>,
}

/// What the desktop and the services share.
#[derive(Clone, Default)]
pub struct Table {
    requests: Arc<Mutex<Requests>>,
    bus: Arc<OnceLock<Connection>>,
}

impl Table {
    fn open(&self) -> MutexGuard<'_, Requests> {
        self.requests.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn now(&self) -> Asked {
        let mut requests = self.open();
        requests.drop_old(Instant::now());
        Asked {
            screen: requests.holds(&[Wish::Screen]),
            work: requests.holds(&[Wish::Screen, Wish::Work]),
            askers: requests.askers(),
            until: requests.all.iter().filter_map(|request| request.until).min(),
        }
    }

    pub fn allow(&self, process: u32, on: bool) {
        self.open().allow(process, on);
    }

    /// The screen has locked, or somebody has come back. Many programs want to know.
    pub fn tell_locked(&self, on: bool) {
        let Some(bus) = self.bus.get() else { return };
        for path in PATHS {
            _ = bus.emit_signal(None::<&str>, path, SAVER, "ActiveChanged", &(on,));
        }
    }
}

const SAVER: &str = "org.freedesktop.ScreenSaver";
const PATHS: [&str; 2] = ["/org/freedesktop/ScreenSaver", "/ScreenSaver"];
const WORK: &str = "org.freedesktop.PowerManagement";
const WORK_PATHS: [&str; 2] =
    ["/org/freedesktop/PowerManagement/Inhibit", "/org/freedesktop/PowerManagement"];

/// What both services do.
#[derive(Clone)]
struct Service {
    table: Table,
    teller: Teller,
}

impl Service {
    /// The shell reads the table when it comes to it: many changes at once are one for it.
    fn tell(&self) {
        self.teller.tell(crate::shell::Shell::take_asked);
    }

    async fn add(
        &self,
        head: &Header<'_>,
        bus: &zbus::Connection,
        wish: Wish,
        name: &str,
        reason: &str,
    ) -> fdo::Result<u32> {
        let client = client(head)?;
        let number = self.table.open().add(&client, wish, name, reason);
        let number = number.ok_or_else(|| fdo::Error::LimitsExceeded("too many requests".to_string()))?;
        // The program can have gone before its request was written down, and then nobody hears of that again.
        match process_of(bus, &client).await {
            Ok(process) => self.table.open().know(number, process),
            Err(error) => {
                self.table.open().end(&client, number);
                return Err(error);
            }
        }
        self.tell();
        Ok(number)
    }

    fn end(&self, head: &Header<'_>, number: u32) -> fdo::Result<()> {
        self.table.open().end(&client(head)?, number);
        self.tell();
        Ok(())
    }
}

fn client(head: &Header<'_>) -> fdo::Result<String> {
    let sender = head.sender().map(|sender| sender.to_string());
    sender.ok_or_else(|| fdo::Error::AccessDenied("who asks?".to_string()))
}

async fn process_of(bus: &zbus::Connection, client: &str) -> fdo::Result<u32> {
    let name = zbus::names::BusName::try_from(client).map_err(zbus::Error::from)?;
    fdo::DBusProxy::new(bus).await?.get_connection_unix_process_id(name).await
}

struct Saver(Service);

#[zbus::interface(name = "org.freedesktop.ScreenSaver")]
impl Saver {
    async fn inhibit(
        &self,
        application_name: &str,
        reason_for_inhibit: &str,
        #[zbus(header)] head: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
    ) -> fdo::Result<u32> {
        self.0.add(&head, bus, Wish::Screen, application_name, reason_for_inhibit).await
    }

    #[zbus(name = "UnInhibit")]
    async fn end(&self, cookie: u32, #[zbus(header)] head: Header<'_>) -> fdo::Result<()> {
        self.0.end(&head, cookie)
    }

    /// Counts for a minute, so that whoever does this again and again is seen like all others.
    async fn simulate_user_activity(
        &self,
        #[zbus(header)] head: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
    ) -> fdo::Result<()> {
        let client = client(&head)?;
        let until = Some(Instant::now() + LEASE);
        let extend = |requests: &mut Requests| {
            let mut own = requests.all.iter_mut().filter(|request| request.client == client);
            own.find(|request| request.until.is_some()).map(|request| request.until = until)
        };
        if extend(&mut self.0.table.open()).is_none() {
            let process = process_of(bus, &client).await?;
            let name = std::fs::read_to_string(format!("/proc/{process}/comm")).unwrap_or_default();
            let number = self.0.add(&head, bus, Wish::Screen, &name, "").await?;
            let mut requests = self.0.table.open();
            if let Some(request) = requests.all.iter_mut().find(|request| request.number == number) {
                request.until = until;
            }
        }
        self.0.tell();
        Ok(())
    }

    /// Whether the screen is locked.
    async fn get_active(&self) -> bool {
        is_locked()
    }

    async fn lock(&self) {
        if !is_locked() {
            crate::shell::run(&["plumora-lock"]);
        }
    }
}

/// The lock is there also when the desktop has started again, so that nothing is remembered here.
fn is_locked() -> bool {
    system::ask(&["pgrep", "-x", "-U", &rustix::process::getuid().as_raw().to_string(), "gtklock"]).is_some()
}

struct Work(Service);

#[zbus::interface(name = "org.freedesktop.PowerManagement.Inhibit")]
impl Work {
    async fn inhibit(
        &self,
        application: &str,
        reason: &str,
        #[zbus(header)] head: Header<'_>,
        #[zbus(connection)] bus: &zbus::Connection,
    ) -> fdo::Result<u32> {
        self.0.add(&head, bus, Wish::Work, application, reason).await
    }

    #[zbus(name = "UnInhibit")]
    async fn end(&self, cookie: u32, #[zbus(header)] head: Header<'_>) -> fdo::Result<()> {
        self.0.end(&head, cookie)
    }

    async fn has_inhibit(&self) -> bool {
        self.0.table.open().holds(&[Wish::Screen, Wish::Work])
    }
}

/// Opens the services, and listens for programs that go without a word, for as long as the desktop runs.
pub fn serve(table: Table, teller: Teller) {
    std::thread::spawn(move || {
        if let Err(error) = listen(table, teller) {
            eprintln!("programs cannot keep the screen on: {error}");
        }
    });
}

fn listen(table: Table, teller: Teller) -> zbus::Result<()> {
    let service = Service { table: table.clone(), teller };
    let mut bus = connection::Builder::session()?;
    for path in PATHS {
        bus = bus.serve_at(path, Saver(service.clone()))?;
    }
    for path in WORK_PATHS {
        bus = bus.serve_at(path, Work(service.clone()))?;
    }
    let bus = bus.build()?;
    // On a connection of its own: signals that wait to be read would keep the calls of programs away.
    let gone = DBusProxy::new(&Connection::session()?)?.receive_name_owner_changed()?;
    for name in [SAVER, WORK, "org.freedesktop.PowerManagement.Inhibit"] {
        // Where another program does it already, this one waits until that has ended.
        bus.request_name_with_flags(name, RequestNameFlags::ReplaceExisting.into())?;
    }
    _ = table.bus.set(bus);
    for change in gone {
        let Ok(change) = change.args() else { continue };
        let has_left = change.new_owner().is_none() && change.name().starts_with(':');
        if has_left && table.open().all.iter().any(|request| request.client == change.name().as_str()) {
            table.open().leave(change.name().as_str());
            service.tell();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(requests: &mut Requests, client: &str, process: u32, wish: Wish) -> u32 {
        let number = requests.add(client, wish, &format!("program {process}"), "a film").unwrap();
        requests.know(number, process);
        number
    }

    #[test]
    fn a_request_ends_with_its_program() {
        let mut requests = Requests::default();
        let first = ask(&mut requests, ":1.5", 5, Wish::Screen);
        ask(&mut requests, ":1.6", 6, Wish::Work);
        assert!(requests.holds(&[Wish::Screen]) && requests.askers().len() == 2);
        // Another program cannot end it.
        requests.end(":1.6", first);
        assert!(requests.holds(&[Wish::Screen]));
        requests.leave(":1.5");
        assert!(!requests.holds(&[Wish::Screen]) && requests.holds(&[Wish::Work]));
        requests.leave(":1.6");
        assert!(requests.all.is_empty());
    }

    #[test]
    fn a_program_can_be_refused_and_let_again() {
        let mut requests = Requests::default();
        // The process of the test is there for as long as this runs.
        let own = std::process::id();
        let first = ask(&mut requests, ":1.5", own, Wish::Screen);
        requests.allow(own, false);
        assert!(!requests.holds(&[Wish::Screen]) && !requests.askers()[0].allowed);
        // Asking again, also by another way, does not help it.
        requests.end(":1.5", first);
        requests.leave(":1.5");
        ask(&mut requests, ":1.9", own, Wish::Screen);
        assert!(!requests.holds(&[Wish::Screen]) && requests.askers().len() == 1);
        requests.allow(own, true);
        assert!(requests.holds(&[Wish::Screen]));
    }

    #[test]
    fn a_program_that_never_stops_asking_is_stopped() {
        let mut requests = Requests::default();
        let mut count = |client: &str| {
            (0..1000).filter(|_| requests.add(client, Wish::Screen, "a", "b").is_some()).count()
        };
        assert_eq!(count(":1.1"), MOST_OF_ONE);
        assert_eq!((2..100).map(|client| count(&format!(":1.{client}"))).sum::<usize>(), MOST - MOST_OF_ONE);
        // Nobody knows yet who they are.
        assert!(!requests.holds(&[Wish::Screen]) && requests.askers().is_empty());
    }

    #[test]
    fn a_number_is_never_nothing_and_never_there_twice() {
        let mut requests = Requests { last: u32::MAX - 1, ..Default::default() };
        let numbers: Vec<u32> = (0..3).map(|_| ask(&mut requests, ":1.1", 1, Wish::Screen)).collect();
        assert_eq!(numbers, [u32::MAX, 1, 2]);
        requests.last = 0;
        assert_eq!(ask(&mut requests, ":1.1", 1, Wish::Screen), 3);
    }

    #[test]
    fn a_sign_of_life_counts_for_a_while() {
        let mut requests = Requests::default();
        ask(&mut requests, ":1.1", 1, Wish::Screen);
        let now = Instant::now();
        requests.all[0].until = Some(now + LEASE);
        requests.drop_old(now);
        assert!(requests.holds(&[Wish::Screen]));
        requests.drop_old(now + LEASE);
        assert!(!requests.holds(&[Wish::Screen]));
    }

    #[test]
    fn what_a_program_says_is_one_short_line() {
        let mut requests = Requests::default();
        let number = requests.add(":1.1", Wish::Screen, "a\n\u{202E}b\u{7}", &"x".repeat(1 << 20)).unwrap();
        requests.know(number, 1);
        let asker = &requests.askers()[0];
        assert_eq!((asker.name.as_str(), asker.reason.chars().count()), ("a b", LONGEST));
    }
}
