//! The networks: which there are, and what the person does with them. `world` keeps what NetworkManager
//! tells, `service` talks to it, and `view` shows it in the panel and in the settings.

use super::*;
use service::{Begun, Failure, Phase, Question, Secret, Service, Wanted, Way};
use std::sync::Arc;
use std::time::Instant;
pub(super) use world::Link;
use world::{Guard, Hotspot, Lists, Net, Stand, Trouble};

mod service;
mod view;
mod world;

/// How long a network may take until nobody believes in it any more.
const LIMIT: Duration = Duration::from_secs(90);
/// After this time NetworkManager is not expected to answer.
const SILENCE: Duration = Duration::from_secs(5);
/// How long a switch stands where the hand has put it, whatever is told meanwhile.
const TRUST: Duration = Duration::from_secs(5);
const SHORTEST: usize = 8;

/// What can be chosen. The names are those of NetworkManager.
#[derive(Clone, Debug, PartialEq)]
enum Entry {
    Wifi,
    Net(Vec<u8>, Guard),
    Hidden,
    Wire(String),
    Tunnel(String),
    Mobile(String),
    Hotspot,
}

/// A connection that begins.
struct Doing {
    number: u64,
    entry: Entry,
    /// What people call it.
    name: String,
    device: String,
    since: Instant,
    begun: Option<Begun>,
    stand: Stand,
    /// Whether NetworkManager has told of it already.
    is_seen: bool,
}

#[derive(Default)]
pub(super) struct Networks {
    service: Option<Arc<Service>>,
    teller: Option<crate::worker::Teller>,
    phase: Phase,
    lists: Lists,
    /// The turn of the service from which the lists are.
    turn: Option<u64>,
    /// Whether the panel shows them in place of its switches.
    pub(super) is_open: bool,
    /// The one that shows what can be done with it.
    chosen: Option<Entry>,
    /// Whether that was just now, so that its field gets the keyboard.
    is_new: bool,
    /// Whether it still has to come into the view, and where it was found.
    seeks: bool,
    found: Option<Rect>,
    /// Whether all networks are shown, and not only the first ones.
    shows_all: bool,
    /// What is typed: the name of a hidden network, and passwords.
    name: String,
    secrets: Vec<Secret>,
    /// Whether the passwords can be read.
    is_shown: bool,
    /// The password of the hotspot, for a moment.
    hotspot: Option<Secret>,
    failure: Option<(Entry, Failure)>,
    /// What begins now, one for each device: a VPN can begin while the radio does.
    doing: Vec<Doing>,
    /// Counts what has begun.
    count: u64,
    /// What waits for an answer. Another click there does nothing.
    busy: Vec<Entry>,
    /// Where the hand has put the switch of Wi-Fi.
    wished: Option<(bool, Instant)>,
    /// Since when the devices search, and when they had searched before that.
    searching: Option<(Instant, Vec<(String, i64)>)>,
    question: Option<Arc<Question>>,
    /// How high all of it was in the settings.
    height: f32,
}

impl Networks {
    /// Where passwords are typed. There are always as many places as are shown.
    fn secret(&mut self, index: usize) -> &mut Secret {
        while self.secrets.len() <= index {
            self.secrets.push(Secret::new());
        }
        let secret = &mut self.secrets[index];
        // A text that grows would leave copies behind.
        if secret.0.capacity() == 0 {
            *secret = Secret::new();
        }
        secret
    }

    /// Forgets what was typed.
    fn wipe(&mut self) {
        self.secrets.clear();
        self.name.clear();
        (self.is_shown, self.hotspot) = (false, None);
    }

    /// Takes over what NetworkManager asks. If it asks no more, nobody needs what was typed for it.
    fn follow_question(&mut self, now: &Option<Arc<Question>>) {
        if self.question.is_some() && now.is_none() {
            self.wipe();
        }
        self.question.clone_from(now);
    }

    fn net(&self, entry: &Entry) -> Option<&Net> {
        let Entry::Net(ssid, guard) = entry else { return None };
        self.lists.nets.iter().find(|net| net.ssid == *ssid && net.guard == *guard)
    }

    fn failure_at(&self, entry: &Entry) -> Option<Failure> {
        self.failure.as_ref().filter(|(known, _)| known == entry).map(|(_, failure)| *failure)
    }

    /// Where the network stands that is open.
    fn place_in_list(&self) -> Option<usize> {
        let Some(Entry::Net(ssid, guard)) = &self.chosen else { return None };
        self.lists.nets.iter().position(|net| net.ssid == *ssid && net.guard == *guard)
    }

    /// Whether a network has to be told a password, which is so if the saved one was turned away.
    fn needs_password(&self, net: &Net) -> bool {
        let entry = Entry::Net(net.ssid.clone(), net.guard);
        let is_wrong = || {
            matches!(
                self.failure_at(&entry),
                Some(Failure::WrongPassword | Failure::Refused | Failure::Short)
            )
        };
        net.guard == Guard::Password && net.stand == Stand::Off && (net.known.is_empty() || is_wrong())
    }

    /// Takes out one that is over.
    fn done(&mut self, is_it: impl Fn(&Doing) -> bool) -> Option<Doing> {
        self.doing.iter().position(is_it).map(|place| self.doing.remove(place))
    }

    fn is_doing(&self, entry: &Entry) -> bool {
        self.doing.iter().any(|doing| doing.entry == *entry)
    }

    /// Whether something that has a switch is on, or will be in a moment.
    fn is_on(&self, entry: &Entry, stand: Stand) -> bool {
        (stand != Stand::Off || self.is_doing(entry)) && !self.busy.contains(entry)
    }
}

/// Whether a password can open a network. The oldest kind of WPA takes from 8 to 63 signs, or the key itself.
fn is_too_short(secret: &Secret, is_newest: bool) -> bool {
    secret.0.is_empty() || !is_newest && secret.0.len() < SHORTEST
}

/// The page that opens the way. It comes from the settings of NetworkManager, and is a usual address.
fn page_of_portal(page: &str) -> &str {
    /// This one is there for that.
    const USUAL: &str = "http://nmcheck.gnome.org/";
    let is_usual = |sign: u8| sign.is_ascii_graphic() && !b"\"'\\`<>".contains(&sign);
    // With a certificate the network could not show its own page in its place.
    if page.starts_with("http://") && page.len() < 512 && page.bytes().all(is_usual) { page } else { USUAL }
}

impl Shell {
    /// Hears of the networks from now on.
    pub(super) fn follow_service(&mut self) {
        let teller = self.worker.teller();
        self.networks.service = Some(service::start(teller.clone()));
        self.networks.teller = Some(teller);
    }

    /// What connects the computer, where NetworkManager does not tell it.
    pub(super) fn look_at_network(&mut self) {
        if self.networks.phase != Phase::Ready {
            self.network = network().into();
        }
    }

    /// Something has changed.
    fn follow_networks(&mut self) {
        let Some(service) = self.networks.service.clone() else { return };
        let inside = service.look();
        self.networks.phase = inside.phase;
        self.networks.follow_question(&inside.question);
        if inside.phase == Phase::Ready {
            self.network.clone_from(&inside.link);
        }
        drop(inside);
        self.look_at_network();
        self.follow_doing();
    }

    /// Takes over what the lists show, and wants to hear of the next change.
    fn read_networks(&mut self) {
        let Some(service) = self.networks.service.clone() else { return };
        service.want();
        let inside = service.look();
        let own = &mut self.networks;
        if own.turn != Some(inside.turn) {
            (own.turn, own.phase) = (Some(inside.turn), inside.phase);
            own.follow_question(&inside.question);
            let before = own.place_in_list();
            own.lists = inside.world.lists();
            // One that is new counts as a saved one while it is tried, and goes back when that failed.
            if own.failure.is_some() || !own.doing.is_empty() {
                own.seeks |= own.place_in_list() != before;
            }
        }
        drop(inside);
        let is_there = |on: bool| on == own.lists.wifi_on;
        own.wished = own.wished.filter(|(on, since)| !is_there(*on) && since.elapsed() < TRUST);
        own.searching = own
            .searching
            .take()
            .filter(|(since, before)| *before == own.lists.radios && since.elapsed() < TRUST);
        self.follow_doing();
    }

    /// Whether somebody sees the lists.
    fn sees_networks(&self) -> bool {
        match self.open {
            Some(View::Quick) => self.networks.is_open,
            Some(View::Settings) => self.settings.is_at(Page::Connections),
            _ => false,
        }
    }

    /// Nobody sees the lists any more, so that nothing that was typed has to stay.
    pub fn rest_networks(&mut self) {
        let own = &self.networks;
        let has_typed = own.chosen.is_some() || own.hotspot.is_some() || !own.secrets.is_empty();
        if has_typed && !self.sees_networks() {
            self.networks.wipe();
            self.networks.chosen = None;
        }
    }

    /// The panel or the settings begin to show them.
    pub(super) fn begin_networks(&mut self) {
        let own = &mut self.networks;
        own.wipe();
        (own.chosen, own.shows_all) = (None, false);
        own.failure = own.failure.take().filter(|_| own.doing.is_empty());
        self.read_networks();
        self.search_networks();
    }

    pub(super) fn show_networks_in_panel(&mut self) {
        if self.open != Some(View::Quick) {
            self.toggle(View::Quick);
        }
        self.networks.is_open = true;
        self.begin_networks();
    }

    /// NetworkManager asks for a password.
    pub(super) fn be_asked_for_network(&mut self) {
        self.follow_networks();
        // Behind the lock nobody would see it.
        if self.networks.question.is_some() && !self.is_locked {
            self.networks.wipe();
            self.networks.is_new = true;
            if !self.sees_networks() {
                self.show_networks_in_panel();
                self.networks.is_new = true;
            }
        }
    }

    /// Does something that has to wait for NetworkManager.
    fn with_service<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Service) -> T + Send + 'static,
        tell: impl FnOnce(&mut Shell, T) + Send + 'static,
    ) {
        let (Some(service), Some(teller)) = (self.networks.service.clone(), self.networks.teller.clone())
        else {
            return;
        };
        std::thread::spawn(move || {
            let answer = work(&service);
            teller.tell(move |shell| tell(shell, answer));
        });
    }

    /// The same for something that is only done, or not.
    fn change_network(
        &mut self,
        entry: Entry,
        work: impl FnOnce(&Service) -> Result<(), Failure> + Send + 'static,
    ) {
        if self.networks.busy.contains(&entry) {
            return;
        }
        self.networks.busy.push(entry.clone());
        self.networks.failure = None;
        self.with_service(work, move |shell, done| {
            let own = &mut shell.networks;
            own.busy.retain(|known| *known != entry);
            if let Err(failure) = done {
                if entry == Entry::Wifi {
                    own.wished = None;
                }
                own.failure = Some((entry, failure));
            }
        });
    }

    fn search_networks(&mut self) {
        let radios = self.networks.lists.radios.clone();
        if radios.is_empty() || !self.networks.lists.wifi_on || self.networks.searching.is_some() {
            return;
        }
        let devices: Vec<String> = radios.iter().map(|(device, _)| device.clone()).collect();
        self.networks.searching = Some((Instant::now(), radios));
        self.with_service(
            move |service| devices.iter().for_each(|device| service.search(device)),
            |_, ()| {},
        );
    }

    fn set_wifi(&mut self, on: bool) {
        self.networks.wished = Some((on, Instant::now()));
        self.change_network(Entry::Wifi, move |service| service.set_wifi(on));
    }

    /// Whether what has a switch shall be on.
    fn switch_network(&mut self, entry: Entry, on: bool) {
        if on {
            return self.connect_network(entry);
        }
        if self.networks.is_doing(&entry) {
            return self.cancel_network(|doing| doing.entry == entry);
        }
        let lists = &self.networks.lists;
        let active = match &entry {
            Entry::Net(..) => self.networks.net(&entry).map(|net| &net.active),
            Entry::Wire(device) => {
                lists.wires.iter().find(|wire| wire.device == *device).map(|wire| &wire.active)
            }
            Entry::Tunnel(path) => {
                lists.tunnels.iter().find(|tunnel| tunnel.connection == *path).map(|tunnel| &tunnel.active)
            }
            Entry::Mobile(_) => lists.mobile.as_ref().map(|mobile| &mobile.active),
            Entry::Hotspot => lists.hotspot.as_ref().map(|hotspot| &hotspot.active),
            Entry::Wifi | Entry::Hidden => None,
        };
        if let Some(active) = active.filter(|active| active.len() > 1).cloned() {
            self.change_network(entry, move |service| service.disconnect(&active));
        }
    }

    fn connect_network(&mut self, entry: Entry) {
        if self.networks.is_doing(&entry) || self.networks.busy.contains(&entry) {
            return;
        }
        let Some((wanted, name, device, point)) = self.wanted_at(&entry) else { return };
        // Two that want the same radio only push each other away, so that the one before ends.
        // A tunnel needs none.
        self.cancel_network(|doing| doing.device == device && device != "/");
        let own = &mut self.networks;
        own.count += 1;
        own.failure = None;
        own.doing.push(Doing {
            number: own.count,
            entry,
            name,
            device: device.clone(),
            since: Instant::now(),
            begun: None,
            stand: Stand::Begins,
            is_seen: false,
        });
        let number = own.count;
        self.with_service(
            move |service| {
                service.look().world.forget_failures();
                service.connect(wanted, &device, &point)
            },
            move |shell, begun| shell.has_begun(number, begun),
        );
    }

    /// What NetworkManager needs to know for a connection, its name, its device and the point of the radio.
    fn wanted_at(&mut self, entry: &Entry) -> Option<(Wanted, String, String, String)> {
        let own = &mut self.networks;
        let nowhere = || "/".to_string();
        let found = match entry {
            Entry::Wifi => return None,
            Entry::Net(..) => {
                let net = own.net(entry)?.clone();
                let secret = own.needs_password(&net).then(|| std::mem::take(own.secret(0)));
                if secret.as_ref().is_some_and(|secret| is_too_short(secret, net.is_newest)) {
                    // What was typed stays, so that only the rest has to be added.
                    *own.secret(0) = secret.unwrap_or_default();
                    own.failure = Some((entry.clone(), Failure::Short));
                    (own.is_new, own.seeks) = (true, true);
                    return None;
                }
                own.secrets.clear();
                let point = if net.point.is_empty() { nowhere() } else { net.point.clone() };
                let wanted = match (net.known.first(), net.guard, secret) {
                    (Some(known), _, secret) => Wanted::Saved { connection: known.clone(), secret },
                    (None, Guard::Password, Some(secret)) => Wanted::New {
                        ssid: net.ssid,
                        way: Way::Password { secret, is_newest: net.is_newest },
                        is_hidden: false,
                    },
                    (None, Guard::Open, _) => {
                        let way = if net.is_veiled { Way::Veiled } else { Way::Nothing };
                        Wanted::New { ssid: net.ssid, way, is_hidden: false }
                    }
                    _ => return None,
                };
                (wanted, net.name, net.device, point)
            }
            Entry::Hidden => {
                let name = own.name.trim().to_string();
                let device = own.lists.radios.first()?.0.clone();
                // A network has a name of 32 bytes at most.
                if name.is_empty() || name.len() > 32 {
                    return None;
                }
                let secret = std::mem::take(own.secret(0));
                if !secret.0.is_empty() && is_too_short(&secret, false) {
                    *own.secret(0) = secret;
                    own.failure = Some((Entry::Hidden, Failure::Short));
                    (own.is_new, own.seeks) = (true, true);
                    return None;
                }
                own.secrets.clear();
                let way = if secret.0.is_empty() {
                    Way::Nothing
                } else {
                    Way::Password { secret, is_newest: false }
                };
                let wanted = Wanted::New { ssid: name.clone().into_bytes(), way, is_hidden: true };
                (wanted, name, device, nowhere())
            }
            Entry::Wire(device) => (Wanted::Any, String::new(), device.clone(), nowhere()),
            Entry::Mobile(device) => {
                (Wanted::Any, own.lists.mobile.as_ref()?.name.clone(), device.clone(), nowhere())
            }
            Entry::Tunnel(path) => {
                let tunnel = own.lists.tunnels.iter().find(|tunnel| tunnel.connection == *path)?;
                let wanted = Wanted::Saved { connection: path.clone(), secret: None };
                (wanted, tunnel.name.clone(), nowhere(), nowhere())
            }
            Entry::Hotspot => {
                let Hotspot { device, connection, .. } = own.lists.hotspot.clone()?;
                let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
                let mut name = host.trim().to_string();
                name.truncate(name.floor_char_boundary(32));
                let wanted = match connection {
                    Some(connection) => Wanted::Saved { connection, secret: None },
                    None => Wanted::Hotspot { name: if name.is_empty() { "Plumora".into() } else { name } },
                };
                (wanted, String::new(), device, nowhere())
            }
        };
        Some(found)
    }

    /// NetworkManager has taken what was wanted, or not.
    fn has_begun(&mut self, number: u64, begun: Result<Begun, Failure>) {
        let doing = self.networks.doing.iter_mut().find(|doing| doing.number == number);
        match (doing, begun) {
            (Some(doing), Ok(begun)) => {
                doing.begun = Some(begun);
                self.follow_networks();
            }
            (Some(_), Err(failure)) => self.has_failed(number, failure),
            // Nobody wants it any more.
            (None, Ok(begun)) => self.with_service(move |service| service.undo(&begun), |_, ()| {}),
            (None, Err(_)) => {}
        }
    }

    /// How far it is with what has begun.
    fn follow_doing(&mut self) {
        let numbers: Vec<u64> = self.networks.doing.iter().map(|doing| doing.number).collect();
        numbers.into_iter().for_each(|number| self.follow_one(number));
    }

    fn follow_one(&mut self, number: u64) {
        let Some(service) = self.networks.service.clone() else { return };
        let Some(doing) = self.networks.doing.iter_mut().find(|doing| doing.number == number) else { return };
        // The panel may have closed meanwhile.
        service.want();
        let inside = service.look();
        if inside.question.is_some() {
            // Whoever looks for a password may take their time.
            doing.since = Instant::now();
        }
        let is_late = doing.since.elapsed() > LIMIT;
        if inside.phase == Phase::Missing {
            drop(inside);
            return self.has_failed(number, Failure::Silent);
        }
        let Some(begun) = &doing.begun else {
            drop(inside);
            if is_late {
                self.has_failed(number, Failure::Silent);
            }
            return;
        };
        let stand = inside.world.stand_of(&begun.active, &doing.device);
        let failure = inside.world.failure_of(&begun.active, &doing.device);
        drop(inside);
        match stand {
            Some(Stand::On) => self.has_worked(number),
            Some(stand @ (Stand::Begins | Stand::Nearly)) if !is_late => {
                (doing.stand, doing.is_seen) = (stand, true);
            }
            None if !doing.is_seen && failure.is_none() && !is_late => {}
            _ => {
                let other = if is_late { Failure::NoAddress } else { Failure::Other };
                self.has_failed(number, failure.unwrap_or(other));
            }
        }
    }

    fn has_worked(&mut self, number: u64) {
        let own = &mut self.networks;
        let Some(doing) = own.done(|doing| doing.number == number) else { return };
        // What belongs to the hotspot is needed only now.
        if own.chosen.as_ref() == Some(&doing.entry) && doing.entry != Entry::Hotspot {
            own.chosen = None;
        }
    }

    fn has_failed(&mut self, number: u64, mut failure: Failure) {
        let Some(doing) = self.networks.done(|doing| doing.number == number) else { return };
        if let (Some(service), Entry::Tunnel(path)) = (&self.networks.service, &doing.entry)
            && service.look().refused.take().as_ref() == Some(path)
        {
            failure = Failure::OwnDialog;
        }
        if let Some(begun) = doing.begun {
            self.with_service(move |service| service.undo(&begun), |_, ()| {});
        }
        if self.sees_networks() {
            // The field for the password comes, and is what is needed next.
            if matches!(doing.entry, Entry::Net(..) | Entry::Hidden) && self.networks.question.is_none() {
                self.networks.chosen = Some(doing.entry.clone());
                self.networks.is_new = true;
            }
            self.networks.seeks = true;
        } else {
            let (name, text) = (doing.name, self.say(word_of(failure)));
            let title = if name.is_empty() { self.name_of_choice(&doing.entry).to_string() } else { name };
            self.worker.tell("network-notice", move || {
                let notice = crate::bus::Notice {
                    program: "network",
                    icon: "network-error",
                    title: &title,
                    text,
                    urgency: 1,
                    ..Default::default()
                };
                if let Err(error) = crate::bus::show(&notice) {
                    eprintln!("nobody hears that a network did not work: {error}");
                }
            });
        }
        self.networks.failure = Some((doing.entry, failure));
    }

    fn cancel_network(&mut self, is_it: impl Fn(&Doing) -> bool) {
        let Some(doing) = self.networks.done(is_it) else { return };
        // If NetworkManager has not taken it yet, `has_begun` ends it later.
        if let Some(begun) = doing.begun {
            self.with_service(move |service| service.undo(&begun), |_, ()| {});
        }
    }

    fn forget_network(&mut self, entry: Entry) {
        let Some(known) = self.networks.net(&entry).map(|net| net.known.clone()) else { return };
        if !known.is_empty() {
            self.networks.chosen = None;
            self.change_network(entry, move |service| service.forget(&known));
        }
    }

    /// Tells NetworkManager the passwords for which it has asked, or that there are none.
    fn answer_network(&mut self, with_secrets: bool) {
        let own = &mut self.networks;
        let Some(question) = own.question.clone() else { return };
        let count = question.fields.len();
        let mut secrets: Vec<Secret> = std::mem::take(&mut own.secrets);
        secrets.resize_with(count, Secret::new);
        if with_secrets && secrets.iter().any(|secret| secret.0.is_empty()) {
            own.secrets = secrets;
            return;
        }
        own.wipe();
        own.question = None;
        if let Some(service) = &own.service {
            service.look().question = None;
        }
        if !with_secrets {
            let tunnel = Entry::Tunnel(question.connection.clone());
            own.doing.retain(|doing| doing.entry != tunnel);
        }
        self.with_service(
            move |service| service.answer(&question, with_secrets.then_some(secrets)),
            |_, ()| {},
        );
    }

    /// Shows the password that others need for the hotspot.
    fn show_hotspot(&mut self) {
        let hotspot = self.networks.lists.hotspot.as_ref();
        let Some(connection) = hotspot.and_then(|hotspot| hotspot.connection.clone()) else { return };
        self.with_service(
            move |service| service.password_of(&connection),
            |shell, secret| match secret {
                Ok(secret) if shell.sees_networks() => shell.networks.hotspot = Some(secret),
                Ok(_) => {}
                Err(failure) => shell.networks.failure = Some((Entry::Hotspot, failure)),
            },
        );
    }

    /// Opens the program for everything that is not here.
    fn show_details(&mut self, entry: Option<&Entry>) {
        let net = entry.and_then(|entry| self.networks.net(entry));
        let uuid = net.map(|net| net.uuid.clone()).unwrap_or_default();
        let is_uuid = !uuid.is_empty() && uuid.bytes().all(|sign| sign.is_ascii_hexdigit() || sign == b'-');
        self.open = None;
        if is_uuid {
            run(&["nm-connection-editor", &format!("--edit={uuid}")]);
        } else if net.is_some() {
            run(&["nm-connection-editor", "--create", "--type=802-11-wireless"]);
        } else {
            run(&["nm-connection-editor"]);
        }
    }

    fn open_portal(&mut self) {
        let page = page_of_portal(&self.networks.lists.page).to_string();
        self.open = None;
        run(&["xdg-open", &page]);
    }

    fn name_of_choice(&self, entry: &Entry) -> &'static str {
        self.say(match entry {
            Entry::Wifi | Entry::Net(..) => Word::WiFi,
            Entry::Hidden => Word::HiddenNetwork,
            Entry::Wire(_) => Word::Wired,
            Entry::Tunnel(_) => Word::Vpn,
            Entry::Mobile(_) => Word::MobileData,
            Entry::Hotspot => Word::Hotspot,
        })
    }
}

/// What people read when something did not work.
fn word_of(failure: Failure) -> Word {
    match failure {
        Failure::WrongPassword => Word::WrongPassword,
        Failure::Refused => Word::PerhapsWrong,
        Failure::NoAddress => Word::NoAddress,
        Failure::TooFar => Word::TooFar,
        Failure::NotAllowed => Word::NotAllowed,
        Failure::Silent => Word::NetworkSilent,
        Failure::OwnDialog => Word::OwnDialog,
        Failure::Short => Word::ShortPassword,
        Failure::Other => Word::CannotConnect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::frame;
    use alovira::input::Event;

    /// The desktop with a NetworkManager that has told this, and nothing that listens to it.
    fn with(world: world::World) -> Shell {
        let service = Service::default();
        *service.look() = service::Inside { world, phase: Phase::Ready, turn: 1, ..Default::default() };
        let mut shell = Shell { screen: (1366, 768), language: Language::new(0), ..Default::default() };
        shell.networks.service = Some(Arc::new(service));
        shell.networks.teller = Some(shell.worker.teller());
        shell.show_networks_in_panel();
        shell
    }

    #[test]
    fn a_question_that_is_taken_back_leaves_no_password() {
        let mut shell = with(world::tests::at_home());
        let service = shell.networks.service.clone().unwrap();
        for takes_over in [Shell::follow_networks, Shell::read_networks] {
            service.look().question = Some(Arc::new(service::tests::asked()));
            shell.be_asked_for_network();
            shell.networks.secret(0).0.push_str("typed");
            shell.follow_networks();
            assert_eq!(shell.networks.secret(0).0, "typed");
            let mut inside = service.look();
            (inside.question, inside.turn) = (None, inside.turn + 1);
            drop(inside);
            takes_over(&mut shell);
            assert!(shell.networks.question.is_none() && shell.networks.secrets.is_empty());
        }
    }

    #[test]
    fn every_state_can_be_drawn_on_every_screen() {
        let mut ctx = Context::new(alovira::text::TextEngine::new());
        // English, Arabic and German.
        for (screen, language) in [((1920, 1080), 0), ((800, 480), 2), ((1024, 768), 3)] {
            let mut shell = with(world::tests::at_home());
            shell.screen = screen;
            shell.language = Language::new(language);
            for net in shell.networks.lists.nets.clone() {
                let entry = Entry::Net(net.ssid.clone(), net.guard);
                shell.networks.failure = Some((entry.clone(), Failure::Refused));
                shell.networks.chosen = Some(entry);
                frame(&mut shell, &mut ctx, View::Quick, Vec::new());
            }
            for phase in [Phase::Missing, Phase::Strange, Phase::Asked(Instant::now())] {
                shell.networks.service.as_ref().unwrap().look().phase = phase;
                shell.networks.turn = None;
                frame(&mut shell, &mut ctx, View::Quick, Vec::new());
                assert_eq!(shell.networks.phase, phase);
            }
        }
    }

    #[test]
    fn a_network_that_moves_in_the_list_is_followed() {
        let mut shell = with(world::tests::at_home());
        let entry = Entry::Net(b"Grandma".to_vec(), Guard::Password);
        shell.networks.chosen = Some(entry.clone());
        shell.networks.failure = Some((entry, Failure::Refused));
        let mut change = |change: &dyn Fn(&mut world::World)| {
            let service = shell.networks.service.clone().unwrap();
            change(&mut service.look().world);
            service.look().turn += 1;
            shell.networks.seeks = false;
            shell.read_networks();
            shell.networks.seeks
        };
        assert!(!change(&|_| {}));
        assert!(change(&|world| _ = world.remove("/known/3")));
        assert!(!change(&|_| {}));
    }

    #[test]
    fn a_password_has_to_be_long_enough() {
        let long = |text: &str| Secret(text.to_string());
        assert!(is_too_short(&long("1234567"), false) && !is_too_short(&long("12345678"), false));
        assert!(is_too_short(&long(""), true) && !is_too_short(&long("x"), true));
    }

    #[test]
    fn what_was_typed_is_gone_with_the_panel() {
        let mut shell = with(world::tests::at_home());
        shell.networks.chosen = Some(Entry::Hidden);
        shell.networks.secret(0).0.push_str("correct horse");
        shell.networks.name.push_str("Cellar");
        shell.rest_networks();
        assert_eq!(shell.networks.secrets.len(), 1);
        shell.open = None;
        shell.rest_networks();
        assert!(shell.networks.secrets.is_empty() && shell.networks.name.is_empty());
        assert!(shell.networks.chosen.is_none());
    }

    #[test]
    fn a_wrong_password_brings_the_field() {
        let mut shell = with(world::tests::at_home());
        let entry = Entry::Net(b"Grandma".to_vec(), Guard::Password);
        let net = shell.networks.net(&entry).unwrap().clone();
        assert!(!shell.networks.needs_password(&net));
        shell.networks.doing.push(Doing {
            number: 1,
            entry: entry.clone(),
            name: net.name.clone(),
            device: net.device.clone(),
            since: Instant::now(),
            begun: Some(Begun { active: "/gone".to_string(), made: None }),
            stand: Stand::Begins,
            is_seen: true,
        });
        shell.networks.service.as_ref().unwrap().look().world.fail(&net.device, 7);
        shell.follow_doing();
        assert!(shell.networks.doing.is_empty());
        assert_eq!(shell.networks.failure_at(&entry), Some(Failure::WrongPassword));
        assert!(shell.networks.needs_password(&net) && shell.networks.chosen == Some(entry));
    }

    #[test]
    fn the_one_that_was_chosen_last_counts() {
        let mut shell = with(world::tests::at_home());
        let doing =
            |shell: &Shell| shell.networks.doing.first().map(|doing| (doing.number, doing.entry.clone()));
        let first = Entry::Net(b"Grandma".to_vec(), Guard::Password);
        shell.connect_network(first.clone());
        assert_eq!(doing(&shell), Some((1, first.clone())));
        shell.connect_network(first.clone());
        assert_eq!(doing(&shell), Some((1, first)));
        shell.networks.name.push_str("Cellar");
        shell.connect_network(Entry::Hidden);
        assert_eq!(doing(&shell), Some((2, Entry::Hidden)));
        // What the first one becomes changes nothing any more.
        shell.has_begun(1, Err(Failure::Refused));
        assert!(shell.networks.failure.is_none() && doing(&shell).is_some());
    }

    #[test]
    fn a_vpn_begins_beside_the_radio() {
        let mut shell = with(world::tests::at_home());
        let net = Entry::Net(b"Grandma".to_vec(), Guard::Password);
        let work =
            world::Tunnel { connection: "/work".to_string(), name: "Work".to_string(), ..Default::default() };
        shell.networks.lists.tunnels.push(work);
        let tunnel = Entry::Tunnel("/work".to_string());
        shell.connect_network(net.clone());
        shell.connect_network(tunnel.clone());
        assert!(shell.networks.is_doing(&net) && shell.networks.is_doing(&tunnel));
        // Neither does another tunnel push it away.
        let home =
            world::Tunnel { connection: "/home".to_string(), name: "Home".to_string(), ..Default::default() };
        shell.networks.lists.tunnels.push(home);
        shell.connect_network(Entry::Tunnel("/home".to_string()));
        assert!(shell.networks.is_doing(&tunnel));
        // What becomes of one says nothing about the other.
        shell.has_begun(2, Err(Failure::Refused));
        assert_eq!(shell.networks.failure_at(&tunnel), Some(Failure::Refused));
        assert!(shell.networks.is_doing(&net) && !shell.networks.is_doing(&tunnel));
        shell.connect_network(tunnel.clone());
        shell.switch_network(net.clone(), false);
        assert!(!shell.networks.is_doing(&net) && shell.networks.is_doing(&tunnel));
    }

    #[test]
    fn nobody_waits_for_ever() {
        let mut shell = with(world::tests::at_home());
        let mut wait = |seconds: u64, begun: Option<Begun>| {
            shell.networks.failure = None;
            shell.networks.doing = vec![Doing {
                number: 1,
                entry: Entry::Hidden,
                name: "Cellar".to_string(),
                device: "/radio".to_string(),
                since: Instant::now().checked_sub(Duration::from_secs(seconds)).unwrap(),
                begun,
                stand: Stand::Begins,
                is_seen: false,
            }];
            shell.follow_doing();
            shell.networks.failure_at(&Entry::Hidden)
        };
        let begun = || Some(Begun { active: "/later".to_string(), made: None });
        assert_eq!([wait(1, None), wait(1, begun())], [None, None]);
        assert_eq!(wait(100, None), Some(Failure::Silent));
        assert_eq!(wait(100, begun()), Some(Failure::NoAddress));
    }

    #[test]
    fn all_that_a_network_needs_is_seen() {
        let mut ctx = Context::new(alovira::text::TextEngine::new());
        let mut shell = with(world::tests::at_home());
        shell.networks.lists.nets = (0..9)
            .map(|number| Net {
                ssid: vec![number],
                name: number.to_string(),
                ..shell.networks.lists.nets[1].clone()
            })
            .map(|net| Net { known: Vec::new(), guard: Guard::Password, ..net })
            .collect();
        shell.networks.shows_all = true;
        let entry = Entry::Net(vec![8], Guard::Password);
        for failure in [None, Some(Failure::Refused)] {
            shell.networks.chosen = Some(entry.clone());
            shell.networks.failure = failure.map(|failure| (entry.clone(), failure));
            (shell.networks.is_new, shell.networks.seeks) = (true, true);
            for _ in 0..4 {
                frame(&mut shell, &mut ctx, View::Quick, Vec::new());
            }
            shell.networks.seeks = true;
            frame(&mut shell, &mut ctx, View::Quick, Vec::new());
            let place = shell.networks.found.take().unwrap();
            assert!(place.max.y < shell.size(View::Quick).1 as f32 - 20.0, "{failure:?}: {place:?}");
        }
    }

    #[test]
    fn a_click_on_the_tile_opens_the_networks() {
        let (mut shell, mut ctx) =
            (with(world::tests::at_home()), Context::new(alovira::text::TextEngine::new()));
        shell.networks.is_open = false;
        frame(&mut shell, &mut ctx, View::Quick, Vec::new());
        let place = vec2(60.0, 50.0);
        for event in [Event::PointerMoved(place), Event::PointerDown, Event::PointerUp] {
            frame(&mut shell, &mut ctx, View::Quick, vec![event]);
        }
        assert!(shell.networks.is_open && shell.open == Some(View::Quick));
    }

    #[test]
    fn only_a_usual_address_is_opened() {
        assert_eq!(page_of_portal("http://a.example/x?y=1"), "http://a.example/x?y=1");
        for page in ["", "https://a.example/", "file:///etc/passwd", "http://a b", "--help", "http://a/'x"] {
            assert_eq!(page_of_portal(page), "http://nmcheck.gnome.org/", "{page}");
        }
    }

    #[test]
    fn everything_in_the_list_can_be_heard() {
        let shell = &mut with(world::tests::at_home());
        told::tests::go_through(shell, View::Quick);
        for net in shell.networks.lists.nets.clone() {
            let entry = Entry::Net(net.ssid.clone(), net.guard);
            shell.networks.failure = Some((entry.clone(), Failure::Refused));
            shell.networks.chosen = Some(entry);
            told::tests::go_through(shell, View::Quick);
        }
        shell.networks.chosen = Some(Entry::Hidden);
        told::tests::go_through(shell, View::Quick);
    }

    #[test]
    fn the_password_of_the_hotspot_is_gone_with_the_panel() {
        let mut shell = with(world::tests::at_home());
        shell.networks.hotspot = Some(Secret("correct horse".to_string()));
        shell.rest_networks();
        assert!(shell.networks.hotspot.is_some());
        shell.open = None;
        shell.rest_networks();
        assert!(shell.networks.hotspot.is_none());
    }
}
