//! What is plugged in and can be taken out: sticks, memory cards and discs over UDisks2, cameras and players
//! over GIO. A thread of its own waits for them. It tells the shell what is there; the shell says what to do.

use crate::apps;
use crate::lock;
use crate::shell::{keep, kept, run};
use crate::system::{ask, programs};
use crate::worker::Teller;
use rustix::net::netlink::{self, SocketAddrNetlink};
use rustix::net::{AddressFamily, RecvFlags, SocketFlags, SocketType, bind, recv, socket_with};
use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use undora_shared::page::{Mark, Page, Shown};
use zbus::blocking::{Connection, MessageIterator, Proxy, connection};
use zbus::proxy::MethodFlags;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, Message, message::Type};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sort {
    Stick,
    Card,
    Disc,
    Camera,
    Player,
}

impl Sort {
    /// Each with its name in the file of the choices.
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Stick, "stick"),
        (Self::Card, "card"),
        (Self::Disc, "disc"),
        (Self::Camera, "camera"),
        (Self::Player, "player"),
    ];

    pub fn picture(self) -> &'static str {
        match self {
            Self::Stick => "usb",
            Self::Card => "card",
            Self::Disc => "disc",
            Self::Camera => "camera",
            Self::Player => "phone",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// Its path on the bus, or its address for GIO.
    pub id: String,
    /// The same when it comes back.
    pub key: String,
    /// Empty if it has none.
    pub name: String,
    /// In bytes, or 0 if nobody knows.
    pub size: u64,
    pub sort: Sort,
    /// Where its files are, once it is open.
    pub place: Option<PathBuf>,
    /// Whether it needs a password first.
    pub is_locked: bool,
    /// Whether it is a part of the computer that somebody has opened, or something else that did not come by
    /// itself.
    pub is_inner: bool,
    way: Way,
}

/// How it is opened and taken out.
#[derive(Clone, Debug, PartialEq)]
enum Way {
    /// The drive, the part that is open behind a password, and whether the drive can be ejected and turned off.
    /// The address is for a disc with music, which has no files.
    Drive { drive: String, clear: Option<String>, music: Option<String>, ejects: bool, turns_off: bool },
    /// Something that the file manager opens by its address, such as a camera.
    Address(String),
}

impl Device {
    /// Whether two of them come out together, as two parts of one stick do.
    pub fn is_with(&self, other: &Self) -> bool {
        match (&self.way, &other.way) {
            (Way::Drive { drive, .. }, Way::Drive { drive: with, .. })
                if !self.is_inner && !other.is_inner =>
            {
                drive == with
            }
            _ => self.id == other.id,
        }
    }
}

/// What happens when something is plugged in.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Then {
    #[default]
    Ask,
    Open,
    Nothing,
    Program(String),
}

const CHOICES: &str = "plugged-in";

/// The choice for each sort.
pub fn choices() -> [Then; 5] {
    read_choices(&kept(CHOICES).unwrap_or_default())
}

fn read_choices(text: &str) -> [Then; 5] {
    Sort::ALL.map(|(_, name)| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        match line.map(str::trim) {
            Some("open") => Then::Open,
            Some("nothing") => Then::Nothing,
            Some(id) if !id.is_empty() && id != "ask" && !id.contains('/') => Then::Program(id.to_string()),
            _ => Then::Ask,
        }
    })
}

pub fn keep_choices(choices: &[Then; 5]) {
    let line = |((_, name), then): (&(Sort, &str), &Then)| match then {
        Then::Ask => format!("{name}=ask\n"),
        Then::Open => format!("{name}=open\n"),
        Then::Nothing => format!("{name}=nothing\n"),
        Then::Program(id) => format!("{name}={id}\n"),
    };
    keep(CHOICES, &Sort::ALL.iter().zip(choices).map(line).collect::<String>());
}

/// Why something did not work.
#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// These programs still use it; none of them if nobody may know.
    Used(Vec<String>),
    /// The person does not want it any more.
    Given,
    Other,
}

/// What the shell wants.
#[derive(Debug)]
pub enum Order {
    /// Opens it, with a program if there is one, else with the file manager. The question is for the
    /// password.
    Open(String, Option<String>, Box<Question>),
    Eject(String),
    Say(Box<Say>),
}

/// The window that asks for a password, and what it says after a wrong one.
#[derive(Debug, Default)]
pub struct Question {
    pub page: Page,
    pub wrong: String,
}

/// A message about a device, with what its buttons do.
#[derive(Clone, Debug, Default)]
pub struct Say {
    pub picture: &'static str,
    pub title: String,
    pub text: String,
    pub device: String,
    pub buttons: Vec<(Button, String)>,
    pub is_bad: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    Open,
    Eject,
    Settings,
}

impl Button {
    const ALL: [(Self, &'static str); 3] =
        [(Self::Open, "default"), (Self::Eject, "eject"), (Self::Settings, "settings")];
}

pub enum Event {
    Order(Order),
    /// Something is different on the bus.
    Changed,
    /// Something was opened or closed somewhere.
    Mounted,
    /// These cameras and players are there now, and whether they were before us.
    Cables(Vec<Device>, bool),
    /// This one on the bus says that somebody has clicked in the message with this number.
    Clicked((String, u32), String),
    /// The bus of the system is there. Nothing if it is not.
    Connected(Option<Disks>),
    /// The service has not answered in time, and is asked again.
    Again,
    /// An order has ended.
    Done(Box<Device>, bool, Result<(), Trouble>),
    /// The question about a device has this number.
    Said((String, u32), String),
}

// ---- What there is

type Properties = HashMap<String, OwnedValue>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Properties>>;

const DISKS: &str = "org.freedesktop.UDisks2";
/// So many are shown. More are a mistake, or somebody who plays tricks.
const MOST: usize = 24;
const LONGEST: usize = 80;
/// Something that never stops to change is looked at all the same.
const LONGEST_WAIT: Duration = Duration::from_secs(2);

fn get<T: TryFrom<OwnedValue>>(properties: &Properties, name: &str) -> Option<T> {
    properties.get(name)?.try_clone().ok()?.try_into().ok()
}

fn is(properties: &Properties, name: &str) -> bool {
    get(properties, name).unwrap_or_default()
}

fn text(properties: &Properties, name: &str) -> String {
    clean(&get::<String>(properties, name).unwrap_or_default())
}

/// A name that somebody has written on a stick can have anything in it.
fn clean(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control() && !is_turner(*c)).take(LONGEST).collect();
    name.trim().to_string()
}

/// Signs that nobody sees, and that turn the direction of what stands behind them.
fn is_turner(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

fn path_of(properties: &Properties, name: &str) -> String {
    get::<OwnedObjectPath>(properties, name).map(|path| path.to_string()).unwrap_or_default()
}

fn devices(objects: &Objects) -> Vec<Device> {
    let part = |path: &str, name: &str| {
        let object = objects.iter().find(|(known, _)| known.as_str() == path)?.1;
        object.get(&format!("{DISKS}.{name}"))
    };
    // The place of a file system ends with a zero, as in C.
    let place = |path: &str| {
        let places: Vec<Vec<u8>> = get(part(path, "Filesystem")?, "MountPoints")?;
        let first: Vec<u8> = places.into_iter().next()?.into_iter().take_while(|byte| *byte != 0).collect();
        Some(PathBuf::from(std::ffi::OsString::from_vec(first))).filter(|place| place.is_absolute())
    };
    // What the computer is made of stays out.
    let comes = |path: &str| {
        let block = part(path, "Block").filter(|block| !is(block, "HintSystem"));
        block.is_some_and(|block| part(&path_of(block, "Drive"), "Drive").is_some())
    };
    let mut found = Vec::new();
    for path in objects.keys().map(|path| path.as_str()) {
        let Some(block) = part(path, "Block") else { continue };
        let drive_path = path_of(block, "Drive");
        let is_inner = !comes(path);
        // Unless somebody has opened it like a stick. What is behind a password belongs to its stick.
        let is_opened = || {
            place(path).is_some_and(|place| is_for_media(&place))
                && !comes(&path_of(block, "CryptoBackingDevice"))
        };
        if is(block, "HintIgnore") || is_inner && !is_opened() {
            continue;
        }
        let none = Properties::new();
        let drive = part(&drive_path, "Drive").unwrap_or(&none);
        let is_locked = part(path, "Encrypted").is_some();
        let tracks: u32 = get(drive, "OpticalNumAudioTracks").unwrap_or_default();
        let is_music = tracks > 0 && is(drive, "Optical");
        if !is_locked && !is_music && part(path, "Filesystem").is_none() {
            continue;
        }
        let behind = |known: &&OwnedObjectPath| {
            part(known.as_str(), "Block").is_some_and(|block| path_of(block, "CryptoBackingDevice") == path)
        };
        let clear = objects.keys().filter(|_| is_locked).find(behind).map(|clear| clear.to_string());
        let label = |path: &str| part(path, "Block").map(|block| text(block, "IdLabel")).unwrap_or_default();
        let maker = [text(drive, "Vendor"), text(drive, "Model")].join(" ");
        let names = [
            text(block, "HintName"),
            clear.as_deref().map(label).unwrap_or_default(),
            label(path),
            clean(&maker),
        ];
        let is_drive_ejected = !is_inner && (is(drive, "Ejectable") || is(drive, "Optical"));
        let own = text(block, "IdUUID");
        let sort = sort_of(drive);
        found.push(Device {
            id: path.to_string(),
            key: if own.is_empty() { path.rsplit('/').next().unwrap_or(path).to_string() } else { own },
            name: names.into_iter().find(|name| !name.is_empty()).unwrap_or_default(),
            size: get(block, "Size").unwrap_or_default(),
            sort,
            place: clear.as_deref().map_or_else(|| place(path), place),
            is_locked: is_locked && clear.is_none(),
            is_inner,
            way: {
                let music = || {
                    let name = String::from_utf8(get(block, "Device")?).ok()?;
                    Some(format!("cdda://{}/", name.trim_end_matches('\0').strip_prefix("/dev/")?))
                };
                // A reader for cards that is turned off would not see the next one.
                let turns_off = !is_inner && sort == Sort::Stick && is(drive, "CanPowerOff");
                let music = music().filter(|_| is_music);
                Way::Drive { drive: drive_path, clear, music, ejects: is_drive_ejected, turns_off }
            },
        });
    }
    found.sort_by(|a, b| (a.sort as u8, &a.id).cmp(&(b.sort as u8, &b.id)));
    found.truncate(MOST);
    found
}

fn is_for_media(place: &Path) -> bool {
    place.starts_with("/media") || place.starts_with("/run/media")
}

/// What is open for this person. That is all that is known without the service for the disks.
fn mounted() -> Vec<Device> {
    let mounts = std::fs::read("/proc/self/mountinfo").unwrap_or_default();
    let place = |place: PathBuf| {
        let id = place.to_string_lossy().into_owned();
        Device {
            key: id.clone(),
            name: clean(&place.file_name().unwrap_or_default().to_string_lossy()),
            size: 0,
            sort: Sort::Stick,
            is_locked: false,
            is_inner: true,
            way: Way::Address(id.clone()),
            place: Some(place),
            id,
        }
    };
    let person = std::env::var("USER").unwrap_or_default();
    crate::desk::drives(&mounts, &person).into_iter().take(MOST).map(place).collect()
}

/// Two copies of one disk have the same number, and two phones can have the same name.
fn with_own_keys(mut devices: Vec<Device>) -> Vec<Device> {
    let mut seen = HashSet::new();
    for device in &mut devices {
        if !seen.insert(device.key.clone()) {
            device.key.clone_from(&device.id);
        }
    }
    devices
}

fn sort_of(drive: &Properties) -> Sort {
    let kinds: Vec<String> = get(drive, "MediaCompatibility").unwrap_or_default();
    let is_card = |kind: &String| kind.starts_with("flash");
    if is(drive, "Optical") || kinds.iter().any(|kind| kind.starts_with("optical")) {
        Sort::Disc
    } else if kinds.iter().any(is_card)
        || text(drive, "Media").starts_with("flash")
        || text(drive, "ConnectionBus") == "sdio"
    {
        Sort::Card
    } else {
        Sort::Stick
    }
}

/// Cameras, phones and players, as `gio mount --list --detail` tells it. Its words are English for us.
fn read_volumes(text: &str) -> Vec<Device> {
    let mut found: Vec<Device> = Vec::new();
    let mut name = String::new();
    let mut last = None;
    for line in text.lines() {
        let line = line.trim();
        let after = |start: &str| line.strip_prefix(start)?.split_once(": ").map(|(_, rest)| rest);
        if line.starts_with("Drive(") {
            last = None;
        } else if let Some(rest) = after("Volume(") {
            (name, last) = (clean(rest), None);
        } else if let Some(address) = line.strip_prefix("activation_root=") {
            let sort = match address.split("://").next() {
                Some("gphoto2") => Sort::Camera,
                Some("mtp" | "afc") => Sort::Player,
                _ => continue,
            };
            if address.chars().any(|c| c.is_control() || c.is_whitespace()) || found.len() >= MOST {
                continue;
            }
            last = Some(found.len());
            // The address has the number of the plug in it.
            let key = if name.is_empty() { address.to_string() } else { name.clone() };
            found.push(Device {
                id: address.to_string(),
                key,
                name: std::mem::take(&mut name),
                size: 0,
                sort,
                place: None,
                is_locked: false,
                is_inner: false,
                way: Way::Address(address.to_string()),
            });
        } else if after("Mount(").is_some()
            && let Some(device) = last.and_then(|last| found.get_mut(last))
        {
            device.place = Some(PathBuf::from(&device.id));
        }
    }
    found
}

/// Whether a camera or a player was there before us. Asking GIO starts programs of its own that stay.
fn has_cables() -> bool {
    let files = Path::new("/run/udev/data").read_dir().into_iter().flatten().flatten();
    // The devices of USB have the number 189.
    let mut files = files.filter(|file| file.file_name().to_string_lossy().starts_with("c189:"));
    files.any(|file| std::fs::read(file.path()).is_ok_and(|text| is_for_gio(&text)))
}

fn is_for_gio(text: &[u8]) -> bool {
    let words: [&[u8]; 3] = [b"ID_GPHOTO2=1", b"ID_MTP_DEVICE=1", b"ID_MEDIA_PLAYER="];
    words.iter().any(|word| text.windows(word.len()).any(|part| part == *word))
}

fn volumes() -> Vec<Device> {
    read_volumes(&ask(&["gio", "mount", "--list", "--detail"]).unwrap_or_default())
}

/// Waits for what udev says about cables. It wakes nobody as long as nothing is plugged in.
fn follow_cables(events: &Sender<Event>) -> rustix::io::Result<()> {
    /// Those that udev has looked at, not those of the kernel itself.
    const LOOKED_AT: u32 = 2;
    let kind = Some(netlink::KOBJECT_UEVENT);
    let socket = socket_with(AddressFamily::NETLINK, SocketType::DGRAM, SocketFlags::CLOEXEC, kind)?;
    bind(&socket, &SocketAddrNetlink::new(0, LOOKED_AT))?;
    let mut known = if has_cables() { volumes() } else { Vec::new() };
    if !known.is_empty() && events.send(Event::Cables(known.clone(), true)).is_err() {
        return Ok(());
    }
    let mut bytes = vec![0; 16 * 1024];
    loop {
        match recv(&socket, bytes.as_mut_slice(), RecvFlags::empty()) {
            Ok((length, _)) if !bytes.get(..length).is_some_and(is_for_gio) => continue,
            // If so much was said at once that some of it is lost, look too.
            Ok(_) | Err(rustix::io::Errno::NOBUFS) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(error) => return Err(error),
        }
        // GIO hears of it at the same time as we do, and needs a moment.
        for _ in 0..3 {
            std::thread::sleep(Duration::from_millis(700));
            while recv(&socket, bytes.as_mut_slice(), RecvFlags::DONTWAIT).is_ok() {}
            let now = volumes();
            if now != known {
                known.clone_from(&now);
                if events.send(Event::Cables(now, false)).is_err() {
                    return Ok(());
                }
                break;
            }
        }
    }
}

// ---- The thread

/// So long the service may take to say how things are, and so long it is left alone when it did not.
const PATIENCE: Duration = Duration::from_secs(5);
const REST: Duration = Duration::from_secs(10);

/// The ways to the service of the disks.
#[derive(Clone)]
pub struct Disks {
    /// For what is to be done. Nobody knows how long that takes: a password is asked for, or gigabytes are
    /// still to be written.
    orders: Connection,
    /// For how things are, which is known at once. A service that hangs holds nobody up here.
    questions: Connection,
}

impl Disks {
    fn connect() -> zbus::Result<Self> {
        let questions = connection::Builder::system()?.method_timeout(PATIENCE).build()?;
        Ok(Self { orders: Connection::system()?, questions })
    }

    fn all(&self) -> zbus::Result<Objects> {
        let place = "/org/freedesktop/UDisks2";
        let manager = Some("org.freedesktop.DBus.ObjectManager");
        let answer = self.questions.call_method(Some(DISKS), place, manager, "GetManagedObjects", &())?;
        answer.body().deserialize()
    }

    /// Whether a part of a device is there. Without an answer it is not gone.
    fn has(&self, id: &str, part: &str) -> bool {
        let properties = Some("org.freedesktop.DBus.Properties");
        let answer = self.questions.call_method(Some(DISKS), id, properties, "GetAll", &(part,));
        answer.map_or_else(|error| is_late(&error), |_| true)
    }
}

fn is_late(error: &zbus::Error) -> bool {
    matches!(error, zbus::Error::InputOutput(error) if error.kind() == std::io::ErrorKind::TimedOut)
}

/// Follows the drives from now on. What it is told goes through the sender.
pub fn follow(teller: Teller) -> Sender<Event> {
    let (sender, events) = channel();
    let own = sender.clone();
    std::thread::spawn(move || Service::new(teller, own).run(&events));
    sender
}

struct Service {
    teller: Teller,
    events: Sender<Event>,
    disks: Option<Disks>,
    /// Whether their service has answered the last time.
    has_disks: bool,
    /// Whether it did not, and is asked again soon.
    is_late: bool,
    session: Option<Connection>,
    /// Those of the disks, and those of the cables.
    known: [Vec<Device>; 2],
    /// Those with which something is done now.
    busy: HashSet<String>,
    /// Who shows the messages that wait for an answer, and their numbers, with their devices. Everybody can
    /// say that somebody has clicked; only who shows it knows.
    said: HashMap<(String, u32), String>,
}

impl Service {
    fn new(teller: Teller, events: Sender<Event>) -> Self {
        let known = [Vec::new(), Vec::new()];
        Self {
            teller,
            events,
            disks: None,
            has_disks: false,
            is_late: false,
            session: None,
            known,
            busy: HashSet::new(),
            said: HashMap::new(),
        }
    }

    fn run(mut self, events: &Receiver<Event>) {
        // A bus that hangs keeps nobody from the rest.
        let own = self.events.clone();
        std::thread::spawn(move || {
            let disks = Disks::connect().and_then(|disks| listen(&disks.orders, &own).map(|()| disks));
            let disks = disks.inspect_err(|error| eprintln!("drives: {error}"));
            _ = own.send(Event::Connected(disks.ok()));
        });
        let cables = self.events.clone();
        std::thread::spawn(move || {
            if let Err(error) = follow_cables(&cables) {
                eprintln!("drives: cameras are not seen: {error}");
            }
        });
        while let Ok(event) = events.recv() {
            match event {
                Event::Changed => {
                    // One stick brings many of them.
                    let mut others = Vec::new();
                    let begin = Instant::now();
                    while begin.elapsed() < LONGEST_WAIT
                        && let Ok(event) = events.recv_timeout(Duration::from_millis(200))
                    {
                        if !matches!(event, Event::Changed) {
                            others.push(event);
                        }
                    }
                    self.look_at_disks();
                    others.into_iter().for_each(|event| self.take(event));
                }
                event => self.take(event),
            }
        }
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Changed => self.look_at_disks(),
            Event::Connected(disks) => {
                self.disks = disks;
                self.look_at_disks();
            }
            Event::Again => {
                self.is_late = false;
                self.look_at_disks();
            }
            // With the service it is known already.
            Event::Mounted if self.has_disks => {}
            Event::Mounted => self.look_at_disks(),
            Event::Cables(now, first) => self.compare(1, now, first),
            Event::Order(Order::Say(say)) => self.say(*say),
            Event::Order(order) => self.obey(order),
            Event::Said(number, device) => _ = self.said.insert(number, device),
            Event::Clicked(number, key) => {
                let Some(device) = self.said.remove(&number) else { return };
                let button = Button::ALL.iter().find(|(_, name)| *name == key).map(|(button, _)| *button);
                if let Some(button) = button {
                    self.teller.tell(move |shell| shell.answer_about_drive(&device, button));
                }
            }
            Event::Done(device, is_out, result) => {
                self.busy.remove(&device.id);
                self.look_at_disks();
                self.teller.tell(move |shell| shell.drive_is_done(&device, is_out, result));
            }
        }
    }

    fn look_at_disks(&mut self) {
        // While it is late, all others would only wait too.
        self.hear_disks(if self.is_late { None } else { self.disks.as_ref().map(Disks::all) });
    }

    /// Takes what the service has said, or nothing if it was not asked.
    fn hear_disks(&mut self, answer: Option<zbus::Result<Objects>>) {
        if let Some(Err(error)) = &answer
            && is_late(error)
        {
            self.is_late = true;
            let events = self.events.clone();
            std::thread::spawn(move || {
                std::thread::sleep(REST);
                _ = events.send(Event::Again);
            });
        }
        // Until it says something else, all is as it was.
        if self.is_late && self.has_disks {
            return self.tell(Vec::new(), true);
        }
        // Without the service there is nothing. What it knows when it comes back is not new.
        let objects = answer.and_then(Result::ok);
        let first = !std::mem::replace(&mut self.has_disks, objects.is_some());
        self.compare(0, objects.map_or_else(mounted, |objects| devices(&objects)), first);
    }

    /// Tells the shell what is there now, and what of it is new.
    fn compare(&mut self, half: usize, now: Vec<Device>, first: bool) {
        let before = std::mem::replace(&mut self.known[half], now);
        let now = &self.known[half];
        let is_in = |all: &[Device], device: &Device| all.iter().any(|known| known.id == device.id);
        let new: Vec<Device> = now
            .iter()
            .filter(|device| !first && !device.is_inner && !is_in(&before, device))
            .cloned()
            .collect();
        // Nobody needs to answer about something that is gone.
        let gone: Vec<Device> = before.iter().filter(|device| !is_in(now, device)).cloned().collect();
        let is_same = before == *now;
        self.take_back(&gone);
        self.tell(new, is_same);
    }

    /// Closes the messages about these.
    fn take_back(&mut self, devices: &[Device]) {
        let is_about = |id: &String| devices.iter().any(|device| device.id == *id);
        for ((_, number), _) in self.said.extract_if(|_, id| is_about(id)) {
            let place = ["org.freedesktop.Notifications", "/org/freedesktop/Notifications"];
            if let Some(bus) = &self.session
                && let Ok(messages) = Proxy::new(bus, place[0], place[1], place[0])
            {
                _ = messages.call_noreply("CloseNotification", &(number,));
            }
        }
    }

    fn tell(&self, new: Vec<Device>, is_same: bool) {
        let all = with_own_keys(self.known.concat());
        let busy: Vec<String> = self.busy.iter().cloned().collect();
        // Behind a lock nothing opens by itself.
        let is_locked = !new.is_empty() && lock::is_there();
        if !is_same || !new.is_empty() {
            self.teller.tell(move |shell| shell.take_drives(all, busy, new, is_locked));
        } else {
            self.teller.tell(move |shell| shell.drives.busy = busy);
        }
    }

    /// Opens something or takes it out, in a thread of its own: writing the rest can take minutes.
    fn obey(&mut self, order: Order) {
        let (Order::Open(id, ..) | Order::Eject(id)) = &order else { return };
        let Some(device) = self.known.iter().flatten().find(|device| device.id == *id).cloned() else {
            return;
        };
        if self.known.iter().flatten().any(|other| device.is_with(other) && self.busy.contains(&other.id)) {
            return;
        }
        let with: Vec<Device> =
            self.known.iter().flatten().filter(|other| device.is_with(other)).cloned().collect();
        // What was said about it before is over.
        self.take_back(&with);
        self.busy.insert(device.id.clone());
        self.tell(Vec::new(), true);
        let (disks, events) = (self.disks.clone(), self.events.clone());
        std::thread::spawn(move || {
            let is_out = matches!(order, Order::Eject(_));
            let result = match order {
                Order::Open(_, program, question) => {
                    open(disks.as_ref(), &device, program.as_deref(), question)
                }
                _ => take_out(disks.as_ref(), &with),
            };
            if matches!(device.way, Way::Address(_)) {
                _ = events.send(Event::Cables(volumes(), false));
            }
            _ = events.send(Event::Done(Box::new(device), is_out, result));
        });
    }

    fn say(&mut self, say: Say) {
        if self.session.is_none() {
            self.session = Connection::session().inspect_err(|error| eprintln!("drives: {error}")).ok();
            if let Some(bus) = &self.session
                && let Err(error) = follow_answers(bus, &self.events)
            {
                eprintln!("drives: {error}");
            }
        }
        let Some(bus) = self.session.clone() else { return };
        let events = self.events.clone();
        // Whoever shows it may not answer.
        std::thread::spawn(move || match show(&bus, &say) {
            Ok(number) if !say.buttons.is_empty() => _ = events.send(Event::Said(number, say.device)),
            Ok(_) => {}
            Err(error) => eprintln!("drives: {error}"),
        });
    }
}

/// Hears when something is different with the disks.
fn listen(bus: &Connection, events: &Sender<Event>) -> zbus::Result<()> {
    let all = MatchRule::builder().msg_type(Type::Signal).sender(DISKS)?.build();
    // Whether the service comes or goes.
    let service = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .add_arg(DISKS)?
        .build();
    for rule in [all, service] {
        let signals = MessageIterator::for_match_rule(rule, bus, Some(256))?;
        let events = events.clone();
        std::thread::spawn(move || {
            for _ in signals {
                if events.send(Event::Changed).is_err() {
                    return;
                }
            }
        });
    }
    Ok(())
}

fn follow_answers(bus: &Connection, events: &Sender<Event>) -> zbus::Result<()> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .interface("org.freedesktop.Notifications")?
        .member("ActionInvoked")?
        .build();
    let signals = MessageIterator::for_match_rule(rule, bus, Some(16))?;
    let events = events.clone();
    std::thread::spawn(move || {
        for signal in signals.flatten() {
            if let Ok((number, key)) = signal.body().deserialize::<(u32, String)>()
                && events.send(Event::Clicked((sender(&signal), number), key)).is_err()
            {
                return;
            }
        }
    });
    Ok(())
}

fn sender(message: &Message) -> String {
    message.header().sender().map(ToString::to_string).unwrap_or_default()
}

/// Shows a message. Returns who does that, and its number there.
fn show(bus: &Connection, say: &Say) -> zbus::Result<(String, u32)> {
    let key =
        |button: Button| Button::ALL.iter().find(|(known, _)| *known == button).map_or("", |(_, key)| key);
    let buttons: Vec<&str> =
        say.buttons.iter().flat_map(|(button, name)| [key(*button), name.as_str()]).collect();
    let picture = format!("/usr/share/plumora/icons/{}.svg", say.picture);
    let urgency = if say.is_bad { 2_u8 } else { 1 };
    let hints: HashMap<&str, Value> =
        [("urgency", Value::from(urgency)), ("category", Value::from("device"))].into();
    // The text can have signs that make it bold; what stands on a stick has none.
    let text = say.text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let place = ["org.freedesktop.Notifications", "/org/freedesktop/Notifications"];
    // One that is bad stays long enough to be read, and not for ever.
    let time = if say.is_bad { 20_000 } else { -1 };
    let body = ("Plumora", 0_u32, picture, &say.title, text, buttons, hints, time);
    let answer = bus.call_method(Some(place[0]), place[1], Some(place[0]), "Notify", &body)?;
    Ok((sender(&answer), answer.body().deserialize()?))
}

// ---- What is done

/// Asks the service for something. If a right is missing, the person is asked for it.
fn order<R>(
    bus: &Connection,
    path: &str,
    part: &str,
    name: &str,
    body: &(impl zbus::export::serde::Serialize + zbus::zvariant::DynamicType),
) -> zbus::Result<R>
where
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    let proxy = Proxy::new(bus, DISKS, path, format!("{DISKS}.{part}"))?;
    let answer = proxy.call_with_flags(name, MethodFlags::AllowInteractiveAuth.into(), body)?;
    answer.ok_or_else(|| zbus::Error::Failure("no answer".to_string()))
}

const NO_OPTIONS: [(&str, Value); 0] = [];

fn options() -> HashMap<&'static str, Value<'static>> {
    NO_OPTIONS.into()
}

fn open(
    disks: Option<&Disks>,
    device: &Device,
    program: Option<&str>,
    question: Box<Question>,
) -> Result<(), Trouble> {
    let place = match &device.way {
        Way::Address(address) => {
            if device.place.is_none() && !tries(&["gio", "mount", address]) {
                return Err(Trouble::Other);
            }
            address.clone()
        }
        Way::Drive { music: Some(address), .. } => {
            // Nobody has told us whether it is open already.
            if ask(&["gio", "info", address]).is_none() && !tries(&["gio", "mount", address]) {
                return Err(Trouble::Other);
            }
            address.clone()
        }
        Way::Drive { clear, .. } => {
            let disks = disks.ok_or(Trouble::Other)?;
            let place = match &device.place {
                Some(place) => place.clone(),
                None => {
                    let clear = match clear {
                        Some(clear) => clear.clone(),
                        None if device.is_locked => unlock(disks, &device.id, question)?,
                        None => device.id.clone(),
                    };
                    let place: String = order(&disks.orders, &clear, "Filesystem", "Mount", &(options(),))
                        .map_err(trouble)?;
                    PathBuf::from(place)
                }
            };
            place.to_str().ok_or(Trouble::Other)?.to_string()
        }
    };
    let opening = program.and_then(|id| apps::opening(id, &place).or_else(|| apps::command_of(id)));
    match opening {
        Some(words) if program.is_some_and(apps::is_for_terminal) => {
            apps::start(&programs::in_terminal(&words))
        }
        Some(words) => apps::start(&words),
        None => run(&["gio", "open", &place]),
    }
    Ok(())
}

/// Asks for the password until it fits. It only goes through a pipe and over the bus.
fn unlock(disks: &Disks, id: &str, question: Box<Question>) -> Result<String, Trouble> {
    let Question { mut page, wrong } = *question;
    let part = format!("{DISKS}.Encrypted");
    // The question goes away with the stick.
    let is_there = || disks.has(id, &part);
    loop {
        let mut answer = match page.show_while(is_there) {
            Shown::Answered(answer) => answer,
            Shown::Nowhere => return Err(Trouble::Other),
            Shown::Closed => return Err(Trouble::Given),
        };
        let password = answer.fields.first().filter(|_| answer.button == "yes");
        let clear: Option<zbus::Result<OwnedObjectPath>> =
            password.map(|password| order(&disks.orders, id, "Encrypted", "Unlock", &(password, options())));
        answer.wipe();
        let clear = clear.ok_or(Trouble::Given)?;
        match clear {
            Ok(path) => return Ok(path.to_string()),
            Err(zbus::Error::MethodError(name, ..)) if name.as_str() == format!("{DISKS}.Error.Failed") => {
                (page.mark, page.head) = (Mark::Care, wrong.clone());
            }
            Err(error) => return Err(trouble(error)),
        }
    }
}

/// Closes all parts of a drive, writes what is still to be written, and lets it go.
fn take_out(disks: Option<&Disks>, parts: &[Device]) -> Result<(), Trouble> {
    let bus = disks.map(|disks| &disks.orders);
    for part in parts {
        match (&part.way, &part.place) {
            (Way::Address(address), Some(_)) => {
                if !tries(&["gio", "mount", "--unmount", address]) {
                    return Err(Trouble::Used(Vec::new()));
                }
            }
            (Way::Address(_), None) => {}
            // Whether somebody listens to it, the drive says itself.
            (Way::Drive { music: Some(address), .. }, _) => _ = ask(&["gio", "mount", "--unmount", address]),
            (Way::Drive { clear, .. }, place) => {
                let bus = bus.ok_or(Trouble::Other)?;
                let inner = clear.as_ref().unwrap_or(&part.id);
                if let Some(place) = place {
                    let done = order::<()>(bus, inner, "Filesystem", "Unmount", &(options(),));
                    done.map_err(|error| match trouble(error) {
                        Trouble::Used(_) => Trouble::Used(users_of(place)),
                        other => other,
                    })?;
                }
                if clear.is_some() {
                    order::<()>(bus, &part.id, "Encrypted", "Lock", &(options(),)).map_err(trouble)?;
                }
            }
        }
    }
    let Some(Device { way: Way::Drive { drive, ejects, turns_off, .. }, .. }) = parts.first() else {
        return Ok(());
    };
    let bus = bus.ok_or(Trouble::Other)?;
    if *ejects {
        order::<()>(bus, drive, "Drive", "Eject", &(options(),)).map_err(trouble)?;
    }
    // All is written: if only this does not work, it can come out all the same.
    if *turns_off && let Err(error) = order::<()>(bus, drive, "Drive", "PowerOff", &(options(),)) {
        eprintln!("drives: {error}");
    }
    Ok(())
}

fn tries(words: &[&str]) -> bool {
    let done = Command::new(words[0]).args(&words[1..]).stdin(Stdio::null()).stdout(Stdio::null()).status();
    done.inspect_err(|error| eprintln!("drives: {}: {error}", words[0])).is_ok_and(|status| status.success())
}

fn trouble(error: zbus::Error) -> Trouble {
    if let zbus::Error::MethodError(name, text, _) = &error {
        let name = name.as_str().rsplit('.').next().unwrap_or_default();
        if name == "DeviceBusy" || text.as_ref().is_some_and(|text| text.contains("busy")) {
            return Trouble::Used(Vec::new());
        }
        if name == "NotAuthorizedDismissed" {
            return Trouble::Given;
        }
    }
    eprintln!("drives: {error}");
    Trouble::Other
}

/// The names of the programs of this person that have something open below a folder.
fn users_of(place: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for process in Path::new("/proc").read_dir().into_iter().flatten().flatten() {
        let path = process.path();
        if !process.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let open = path.join("fd").read_dir().into_iter().flatten().flatten().map(|file| file.path());
        let mut links = ["cwd", "exe", "root"].map(|name| path.join(name)).into_iter().chain(open);
        if links.any(|link| std::fs::read_link(link).is_ok_and(|file| file.starts_with(place))) {
            let name = clean(&std::fs::read_to_string(path.join("comm")).unwrap_or_default());
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names.sort();
    names
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn device(id: &str, sort: Sort, place: Option<&str>) -> Device {
        let way = Way::Drive {
            drive: format!("{id}-drive"),
            clear: None,
            music: None,
            ejects: true,
            turns_off: true,
        };
        let (name, place) = (id.to_string(), place.map(PathBuf::from));
        let (id, key, size) = (id.to_string(), format!("{id}-key"), 32_000_000_000);
        Device { id, key, name, size, sort, place, is_locked: false, is_inner: false, way }
    }

    fn value<'a>(value: impl Into<Value<'a>>) -> OwnedValue {
        value.into().try_into().unwrap()
    }

    fn path(name: &str) -> OwnedObjectPath {
        format!("/a/{name}").try_into().unwrap()
    }

    fn add(objects: &mut Objects, name: &str, part: &str, values: Vec<(&str, OwnedValue)>) {
        let values = values.into_iter().map(|(name, value)| (name.to_string(), value)).collect();
        objects.entry(path(name)).or_default().insert(format!("{DISKS}.{part}"), values);
    }

    fn on(drive: &str) -> (&'static str, OwnedValue) {
        ("Drive", value(Value::from(path(drive).into_inner())))
    }

    fn stick(objects: &mut Objects) {
        add(
            objects,
            "usb",
            "Drive",
            vec![("Vendor", value("A")), ("Model", value("B")), ("CanPowerOff", value(true))],
        );
        add(
            objects,
            "sdb1",
            "Block",
            vec![on("usb"), ("IdLabel", value(" MY\nST\u{202e}ICK ")), ("Size", value(5_u64))],
        );
        let places = vec![b"/media/me/a b\0".to_vec()];
        add(objects, "sdb1", "Filesystem", vec![("MountPoints", value(places))]);
    }

    #[test]
    fn only_what_can_be_taken_out_is_shown() {
        let mut all = Objects::new();
        assert!(devices(&all).is_empty());
        stick(&mut all);
        add(&mut all, "disk", "Drive", vec![]);
        add(&mut all, "sda1", "Block", vec![on("disk"), ("HintSystem", value(true))]);
        add(&mut all, "sda1", "Filesystem", vec![]);
        // Without files, without a drive, and nonsense.
        add(&mut all, "sdb", "Block", vec![on("usb")]);
        add(&mut all, "loop0", "Block", vec![on("nothing")]);
        add(&mut all, "loop0", "Filesystem", vec![]);
        add(&mut all, "sda2", "Block", vec![on("disk"), ("HintSystem", value(true))]);
        add(&mut all, "sda2", "Filesystem", vec![("MountPoints", value(vec![b"/\0".to_vec()]))]);
        add(&mut all, "x", "Block", vec![("Drive", value("text")), ("IdLabel", value(7_u32))]);
        let found = devices(&all);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].name.as_str(), found[0].size, found[0].sort), ("MYSTICK", 5, Sort::Stick));
        assert_eq!(found[0].place.as_deref(), Some(Path::new("/media/me/a b")));
        assert!(matches!(&found[0].way, Way::Drive { turns_off: true, ejects: false, .. }));
    }

    #[test]
    fn what_somebody_has_opened_is_there_without_coming() {
        let mut all = Objects::new();
        stick(&mut all);
        add(&mut all, "disk", "Drive", vec![("Ejectable", value(true)), ("CanPowerOff", value(true))]);
        for name in ["sda3", "sda4"] {
            let own = [("HintSystem", value(true)), ("IdUUID", value("7"))];
            add(&mut all, name, "Block", [on("disk")].into_iter().chain(own).collect());
            let place = format!("/media/me/{name}\0").into_bytes();
            add(&mut all, name, "Filesystem", vec![("MountPoints", value(vec![place]))]);
        }
        let found = with_own_keys(devices(&all));
        assert_eq!(found.iter().map(|one| one.is_inner).collect::<Vec<_>>(), [true, true, false]);
        // The other part stays, and so does the drive.
        assert!(!found[0].is_with(&found[1]) && found[0].is_with(&found[0]));
        assert!(matches!(&found[0].way, Way::Drive { turns_off: false, ejects: false, .. }));
        assert_eq!(found.iter().map(|one| one.key.as_str()).collect::<Vec<_>>(), ["7", "/a/sda4", "sdb1"]);
    }

    #[test]
    fn a_locked_stick_is_one_with_what_is_behind_it() {
        let mut all = Objects::new();
        stick(&mut all);
        add(&mut all, "sdb2", "Block", vec![on("usb")]);
        add(&mut all, "sdb2", "Encrypted", vec![]);
        let locked = devices(&all);
        assert!(
            locked.len() == 2
                && locked[1].is_locked
                && locked[1].name == "A B"
                && locked[0].is_with(&locked[1])
        );
        let behind = ("CryptoBackingDevice", value(Value::from(path("sdb2").into_inner())));
        add(&mut all, "dm0", "Block", vec![on("none"), behind, ("IdLabel", value("secret"))]);
        add(&mut all, "dm0", "Filesystem", vec![("MountPoints", value(vec![b"/media/me/s\0".to_vec()]))]);
        let open = devices(&all);
        assert!(open.len() == 2 && !open[1].is_locked && open[1].name == "secret");
        assert_eq!(open[1].place.as_deref(), Some(Path::new("/media/me/s")));
    }

    #[test]
    fn discs_and_cards_are_known() {
        let mut all = Objects::new();
        let kinds = |kinds: Vec<&str>| ("MediaCompatibility", value(kinds));
        add(&mut all, "cd", "Drive", vec![("Optical", value(true)), ("OpticalNumAudioTracks", value(9_u32))]);
        add(&mut all, "sr0", "Block", vec![on("cd"), ("Device", value(b"/dev/sr0\0".to_vec()))]);
        add(&mut all, "reader", "Drive", vec![kinds(vec!["flash_sd"]), ("CanPowerOff", value(true))]);
        add(&mut all, "sdc1", "Block", vec![on("reader")]);
        add(&mut all, "sdc1", "Filesystem", vec![]);
        let found = devices(&all);
        assert_eq!(found.iter().map(|one| one.sort).collect::<Vec<_>>(), [Sort::Card, Sort::Disc]);
        assert!(matches!(&found[1].way, Way::Drive { music: Some(address), .. } if address == "cdda://sr0/"));
        assert!(matches!(&found[0].way, Way::Drive { turns_off: false, .. }));
    }

    #[test]
    fn cameras_and_players_come_from_gio() {
        let text = "Drive(0): Disk\n  Type: GProxyDrive\n  Volume(0): Data\n    activation_root=file:///x\n\
            Volume(1): Canon <b>EOS\n  Type: GProxyVolume (GProxyVolumeMonitorGPhoto2)\n  ids:\n   unix-device: '/dev/bus/usb/1/5'\n  activation_root=gphoto2://Canon_EOS/\n  \
            Mount(0): Canon -> gphoto2://Canon_EOS/\nVolume(2): Pixel\n  activation_root=mtp://Google_Pixel/\nVolume(3): Bad\n  activation_root=mtp://a b/\n";
        let found = read_volumes(text);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!((found[0].sort, found[0].name.as_str()), (Sort::Camera, "Canon <b>EOS"));
        assert!(found[0].place.is_some() && found[1].place.is_none() && found[1].sort == Sort::Player);
        assert!(
            read_volumes("").is_empty() && read_volumes("Mount(0): a -> b\nactivation_root=\n").is_empty()
        );
        assert!(is_for_gio(b"libudev\0ACTION=add\0ID_MTP_DEVICE=1\0") && !is_for_gio(b"ID_MTP_DEVICE=0"));
    }

    #[test]
    fn a_service_that_does_not_answer_in_time_changes_nothing() {
        let late = || Some(Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into()));
        let worker = crate::worker::Worker::default();
        let mut service = Service::new(worker.teller(), channel().0);
        // It was not there yet, so that nothing is known of it.
        service.hear_disks(late());
        assert!(service.is_late && !service.has_disks);
        let mut all = Objects::new();
        stick(&mut all);
        service.hear_disks(Some(Ok(all)));
        service.is_late = false;
        assert!(service.has_disks && service.known[0].len() == 1);
        service.hear_disks(late());
        assert!(service.is_late && service.known[0].len() == 1);
        // Others change something meanwhile, and it is not asked again so soon.
        service.take(Event::Changed);
        assert!(service.has_disks && service.known[0].len() == 1);
        // One that has gone takes all with it.
        service.is_late = false;
        service.hear_disks(Some(Err(zbus::Error::Failure("gone".to_string()))));
        assert!(!service.has_disks && service.known[0].iter().all(|device| device.id != "/a/sdb1"));
    }

    #[test]
    fn only_who_shows_a_message_says_what_was_clicked() {
        let worker = crate::worker::Worker::default();
        let mut service = Service::new(worker.teller(), std::sync::mpsc::channel().0);
        let from = |name: &str| (name.to_string(), 7);
        service.take(Event::Said(from(":1.5"), "stick".to_string()));
        service.take(Event::Clicked(from(":1.9"), "eject".to_string()));
        assert_eq!(service.said.len(), 1);
        service.take(Event::Clicked(from(":1.5"), "eject".to_string()));
        assert!(service.said.is_empty());
    }

    #[test]
    fn choices_are_kept() {
        assert_eq!(read_choices(""), [const { Then::Ask }; 5]);
        let read = read_choices("stick=open\ncard=org.a.b\ndisc=\ncamera=../x\nplayer=nothing\nfoo=bar\n");
        let program = Then::Program("org.a.b".to_string());
        assert_eq!(read, [Then::Open, program, Then::Ask, Then::Ask, Then::Nothing]);
    }

    #[test]
    fn whoever_uses_a_folder_is_named() {
        let folder = std::env::temp_dir().join(format!("plumora-drives-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(users_of(&folder).is_empty());
        let file = std::fs::File::create(folder.join("a")).unwrap();
        assert_eq!(users_of(&folder.canonicalize().unwrap()).len(), 1);
        drop(file);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
