//! The drives that somebody can open, by UDisks2, and the folders of other computers, by the programs for them that are
//! there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use plumora_base::{clean, complain, unescaped};
use plumora_files::distant;
use zbus::{Connection, Message, OwnedObjectPath, OwnedVariant, Variant, connection};

use crate::bell::Bell;

const UDISKS: &str = "org.freedesktop.UDisks2";
const TOP: &str = "/org/freedesktop/UDisks2";
const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const FILESYSTEM: &str = "org.freedesktop.UDisks2.Filesystem";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";
/// Somebody may have to show who they are.
const PATIENCE: Duration = Duration::from_secs(120);
/// What comes so soon after the first change belongs to it.
const PAUSE: Duration = Duration::from_millis(250);
/// Nobody tells when a folder of another computer comes or goes.
const AGAIN: Duration = Duration::from_secs(10);

/// These belong to the system, and are seen through the folder of the whole computer.
const SYSTEM: [&str; 8] = ["/", "/boot", "/boot/efi", "/efi", "/home", "/usr", "/var", "/nix"];

type Values = HashMap<String, OwnedVariant>;
type Objects = HashMap<OwnedObjectPath, HashMap<String, Values>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drive {
    /// Of UDisks.
    pub id: String,
    /// Empty if nobody has given it one.
    pub name: String,
    pub size: u64,
    /// Nothing if it is not open yet.
    pub place: Option<PathBuf>,
    /// It can be taken away from the computer.
    pub is_removable: bool,
    of: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Distant {
    pub name: String,
    pub place: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct World {
    pub drives: Vec<Drive>,
    pub distant: Vec<Distant>,
    /// Nobody can say which drives there are.
    pub is_deaf: bool,
}

pub enum Does {
    /// The window goes there afterwards.
    Open(String),
    /// So that it can be taken away.
    LetGo(Drive),
    /// A folder on another computer, such as `smb://computer/folder`.
    Connect(String),
}

pub enum Told {
    World(World),
    GoTo(PathBuf),
    /// The name of what did not work, and why.
    Failed(String, String),
    /// Now it can be taken away.
    Gone(String),
}

enum Event {
    Bus(Option<Message>),
    Does(Does),
}

pub struct Drives {
    does: Sender<Event>,
    comes: Receiver<Told>,
}

impl Drives {
    pub fn new(bell: Bell) -> Self {
        let ((does, asked), (tell, comes)) = (channel(), channel());
        let events = does.clone();
        _ = thread::Builder::new().name("drives".into()).spawn(move || {
            let tell = |told| {
                let is_heard = tell.send(told).is_ok();
                bell.ring();
                is_heard
            };
            follow(&events, &asked, &tell);
        });
        Self { does, comes }
    }

    pub fn act(&self, does: Does) {
        _ = self.does.send(Event::Does(does));
    }

    pub fn take(&self) -> Vec<Told> {
        self.comes.try_iter().collect()
    }
}

fn follow(events: &Sender<Event>, asked: &Receiver<Event>, tell: &dyn Fn(Told) -> bool) {
    let rules = [
        format!("type='signal',sender='{UDISKS}'"),
        format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{UDISKS}'"),
    ];
    let builder = connection::Builder::system();
    let bus = plumora_bus::begin_within(PATIENCE, builder, &rules, events, Event::Bus);
    let mut bus = bus.inspect_err(|error| complain!("plumora-files: the drives are not known: {error}")).ok();
    let (mut last, mut is_first, mut is_due) = (World::default(), true, true);
    loop {
        if is_due {
            let objects = bus.as_ref().and_then(objects);
            let is_deaf = objects.is_none();
            let drives = objects.map(|all| drives_in(&all)).unwrap_or_default();
            let world = World { drives, distant: all_distant(), is_deaf };
            if (is_first || world != last) && !tell(Told::World(world.clone())) {
                return;
            }
            (last, is_first, is_due) = (world, false, false);
        }
        match asked.recv_timeout(AGAIN) {
            Ok(Event::Bus(Some(_))) => {
                // Many of them come together.
                thread::sleep(PAUSE);
                is_due = true;
            }
            Ok(Event::Bus(None)) => (bus, is_due) = (None, true),
            Ok(Event::Does(does)) => {
                for told in act(does, bus.as_ref()) {
                    tell(told);
                }
                is_due = true;
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = all_distant();
                if now != last.distant {
                    last.distant = now;
                    if !tell(Told::World(last.clone())) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn objects(bus: &Connection) -> Option<Objects> {
    let all = zbus::block_on(bus.call_method(Some(UDISKS), TOP, Some(OBJECTS), "GetManagedObjects", &()));
    all.and_then(|answer| answer.body().deserialize::<Objects>()).ok()
}

fn of<T: TryFrom<OwnedVariant>>(values: &Values, name: &str) -> Option<T> {
    T::try_from(values.get(name)?.try_clone().ok()?).ok()
}

/// Those that hold files and that somebody would look for.
fn drives_in(all: &Objects) -> Vec<Drive> {
    let mut drives: Vec<Drive> = all
        .iter()
        .filter_map(|(id, parts)| {
            let (block, files) = (parts.get(BLOCK)?, parts.get(FILESYSTEM)?);
            if of(block, "HintIgnore") == Some(true) {
                return None;
            }
            let places: Vec<Vec<u8>> = of(files, "MountPoints").unwrap_or_default();
            let place = places.iter().map(|bytes| {
                let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
                PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(&bytes[..end]))
            });
            let place = place.min_by_key(|place| place.as_os_str().len());
            if place.as_deref().is_some_and(|place| SYSTEM.iter().any(|it| Path::new(it) == place)) {
                return None;
            }
            let drive: Option<OwnedObjectPath> = of(block, "Drive");
            let about = drive.as_ref().and_then(|drive| all.get(drive)?.get(DRIVE));
            let is = |name: &str| about.and_then(|about| of::<bool>(about, name)).unwrap_or(false);
            let named = [of::<String>(block, "HintName"), of(block, "IdLabel")].into_iter().flatten();
            let model = || about.and_then(|about| of::<String>(about, "Model")).unwrap_or_default();
            let name = named.map(|name| clean(&name)).find(|name| !name.trim().is_empty());
            Some(Drive {
                id: id.to_string(),
                name: name.unwrap_or_else(|| clean(&model())),
                size: of(block, "Size").unwrap_or(0),
                place,
                is_removable: is("Removable") || is("MediaRemovable") || is("Ejectable"),
                of: drive.map(|drive| drive.to_string()).unwrap_or_default(),
            })
        })
        .collect();
    drives.sort_by(|one, other| {
        (!one.is_removable, &one.name, &one.id).cmp(&(!other.is_removable, &other.name, &other.id))
    });
    drives
}

fn act(does: Does, bus: Option<&Connection>) -> Vec<Told> {
    let call = |id: &str, interface: &str, what: &str| {
        let bus = bus.ok_or(zbus::Error::InterfaceNotFound)?;
        let options: HashMap<&str, Variant<'_>> = HashMap::new();
        zbus::block_on(bus.call_method(Some(UDISKS), id, Some(interface), what, &(options,)))
    };
    let why = |error: &zbus::Error| {
        complain!("plumora-files: {error}");
        plumora_bus::refusal(error).map(|(_, text)| clean(&text)).unwrap_or_default()
    };
    match does {
        Does::Open(id) => match call(&id, FILESYSTEM, "Mount").and_then(|answer| answer.body().deserialize::<String>())
        {
            Ok(place) => vec![Told::GoTo(place.into())],
            Err(error) => vec![Told::Failed(String::new(), why(&error))],
        },
        Does::LetGo(drive) => {
            if let Err(error) = call(&drive.id, FILESYSTEM, "Unmount") {
                return vec![Told::Failed(drive.name, why(&error))];
            }
            // It may have other parts that are still open. Then it goes on, and nobody has to hear it.
            if call(&drive.of, DRIVE, "Eject").is_err() {
                _ = call(&drive.of, DRIVE, "PowerOff");
            }
            vec![Told::Gone(drive.name)]
        }
        Does::Connect(address) => match connect(&address) {
            Ok(place) => vec![Told::GoTo(place)],
            Err(error) => vec![Told::Failed(address, error)],
        },
    }
}

/// With the programs of GVfs. They ask nothing here, so a folder with a password needs one that is kept already.
fn connect(address: &str) -> Result<PathBuf, String> {
    let gio = |words: &[&str]| {
        let mut command = Command::new("gio");
        command.args(words).arg(address).env("LC_ALL", "C.UTF-8").stdin(Stdio::null());
        command.output().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound { String::new() } else { error.to_string() }
        })
    };
    let done = gio(&["mount"])?;
    let said = String::from_utf8_lossy(&done.stderr).trim().to_string();
    if !done.status.success() && !said.contains("already mounted") {
        return Err(clean(said.rsplit(": ").next().unwrap_or_default()));
    }
    let about = gio(&["info"])?;
    let about = String::from_utf8_lossy(&about.stdout).into_owned();
    let place = about.lines().find_map(|line| line.strip_prefix("local path: "));
    place.map(PathBuf::from).ok_or_else(|| "it has no place among the folders".into())
}

/// What is open already, by GVfs or by somebody who has mounted it.
fn all_distant() -> Vec<Distant> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(|folder| PathBuf::from(folder).join("gvfs"));
    let of_gvfs = runtime.iter().flat_map(std::fs::read_dir).flatten().flatten();
    let mut all: Vec<Distant> = of_gvfs
        .map(|entry| Distant { name: name_of(&entry.file_name().to_string_lossy()), place: entry.path() })
        .collect();
    all.extend(distant().into_iter().map(|mount| {
        let name = mount.place.file_name().map(|name| name.to_string_lossy().into_owned());
        Distant { name: clean(&name.unwrap_or_else(|| mount.from.to_string_lossy().into_owned())), place: mount.place }
    }));
    all.sort_by(|one, other| one.name.cmp(&other.name));
    all
}

/// GVfs calls them as in `smb-share:server=home,share=photos`.
fn name_of(folder: &str) -> String {
    let Some((_, about)) = folder.split_once(':') else { return clean(folder) };
    let value = |wanted: &str| {
        let mut parts = about.split(',').filter_map(|part| part.split_once('='));
        parts.find(|(name, _)| *name == wanted).map(|(_, value)| unescaped(value).to_string_lossy().into_owned())
    };
    let host = value("server").or_else(|| value("host")).unwrap_or_else(|| about.to_string());
    clean(&value("share").map_or(host.clone(), |share| format!("{share} · {host}")))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use zbus::{ObjectPath, OwnedObjectPath, OwnedVariant, Variant};

    use super::{BLOCK, DRIVE, FILESYSTEM, Objects, drives_in, name_of};

    fn values(all: &[(&str, Variant<'_>)]) -> HashMap<String, OwnedVariant> {
        all.iter().map(|(name, value)| (name.to_string(), value.try_to_owned().unwrap())).collect()
    }

    #[test]
    fn only_drives_that_somebody_would_look_for_are_shown() {
        let path = |name: &str| OwnedObjectPath::try_from(format!("/org/{name}")).unwrap();
        let mut all: Objects = HashMap::new();
        let about = [("Removable", Variant::from(true)), ("Model", Variant::from("Stick 3000"))];
        all.insert(path("stick"), HashMap::from([(DRIVE.to_string(), values(&about))]));
        let mut add = |name: &str, label: &str, ignores: bool, places: &[&str]| {
            let drive = ObjectPath::try_from("/org/stick").unwrap();
            let block = [
                ("Drive", Variant::from(drive)),
                ("IdLabel", Variant::from(label)),
                ("HintIgnore", Variant::from(ignores)),
                ("Size", Variant::from(64u64)),
            ];
            let places: Vec<Vec<u8>> = places.iter().map(|place| [place.as_bytes(), &[0]].concat()).collect();
            let files = values(&[("MountPoints", Variant::from(places))]);
            let parts = HashMap::from([(BLOCK.to_string(), values(&block)), (FILESYSTEM.to_string(), files)]);
            all.insert(path(name), parts);
        };
        add("a", "Photos", false, &["/run/media/emma/Photos"]);
        add("b", "", false, &[]);
        add("c", "EFI", true, &[]);
        add("d", "root", false, &["/"]);
        let drives = drives_in(&all);
        let names: Vec<_> = drives.iter().map(|drive| (drive.name.as_str(), drive.place.is_some())).collect();
        assert_eq!(names, [("Photos", true), ("Stick 3000", false)]);
        assert_eq!(drives[0].place.as_deref(), Some("/run/media/emma/Photos".as_ref()));
        assert!(drives[0].is_removable && drives[0].size == 64);
    }

    #[test]
    fn folders_of_other_computers_have_names() {
        assert_eq!(name_of("smb-share:server=home,share=my%20photos"), "my photos · home");
        assert_eq!(name_of("sftp:host=box,user=emma"), "box");
        assert_eq!(name_of("odd"), "odd");
    }
}
