//! The disks and sticks that are plugged in, as the service for them (udisks2) tells it. It also opens them
//! and lets them go. Without it only those are known that somebody has mounted.

use super::{OsStr, OsString, OsStringExt, Path, PathBuf};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::fdo::ManagedObjects;
use zbus::zvariant::{OwnedValue, Value};

const SERVICE: &str = "org.freedesktop.UDisks2";
const BLOCK: &str = "org.freedesktop.UDisks2.Block";
const FILES: &str = "org.freedesktop.UDisks2.Filesystem";
const DRIVE: &str = "org.freedesktop.UDisks2.Drive";

/// One change seldom comes alone.
const REST: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disk {
    /// It is the same when the disk comes back.
    pub id: String,
    pub name: String,
    /// Where its files are, once it is open.
    pub place: Option<PathBuf>,
    pub is_optical: bool,
    /// What the service calls it, and the device that it is a part of.
    block: String,
    drive: String,
    can_eject: bool,
    can_power_off: bool,
}

impl Disk {
    /// One of which only the place is known.
    pub fn at(place: PathBuf) -> Self {
        let name = place.file_name().unwrap_or(place.as_os_str()).to_string_lossy().into_owned();
        Self { id: place.to_string_lossy().into_owned(), name, place: Some(place), ..Self::default() }
    }
}

type Facts = HashMap<String, OwnedValue>;

fn text(facts: &Facts, name: &str) -> String {
    let value = facts.get(name).map(|value| &**value);
    match value {
        Some(Value::Str(text)) => text.to_string(),
        Some(Value::ObjectPath(path)) => path.to_string(),
        _ => String::new(),
    }
}

fn is(facts: &Facts, name: &str) -> bool {
    matches!(facts.get(name).map(|value| &**value), Some(Value::Bool(true)))
}

/// Text that ends with a zero, as the kernel has it.
fn paths(facts: &Facts, name: &str) -> Vec<PathBuf> {
    let value = facts.get(name).and_then(|value| value.try_clone().ok());
    let all = value.and_then(|value| Vec::<Vec<u8>>::try_from(value).ok()).unwrap_or_default();
    let plain = |mut path: Vec<u8>| {
        path.retain(|byte| *byte != 0);
        PathBuf::from(OsString::from_vec(path))
    };
    all.into_iter().map(plain).collect()
}

/// Those that belong to the person: what the system is made of stays out.
fn found(objects: &ManagedObjects) -> Vec<Disk> {
    let part = |path: &str, name: &str| {
        let (_, parts) = objects.iter().find(|(known, _)| known.as_str() == path)?;
        parts.iter().find(|(known, _)| known.as_str() == name).map(|(_, facts)| facts)
    };
    let mut disks: Vec<Disk> = Vec::new();
    for path in objects.keys().map(|path| path.as_str()) {
        let (Some(block), Some(files)) = (part(path, BLOCK), part(path, FILES)) else { continue };
        let place = paths(files, "MountPoints").into_iter().next();
        let is_media = |place: &PathBuf| place.starts_with("/media") || place.starts_with("/run/media");
        let is_own = !is(block, "HintSystem") || place.as_ref().is_some_and(is_media);
        if is(block, "HintIgnore") || !is_own {
            continue;
        }
        let drive = text(block, "Drive");
        let none = Facts::new();
        let device = part(&drive, DRIVE).unwrap_or(&none);
        let maker = format!("{} {}", text(device, "Vendor"), text(device, "Model"));
        let end = path.rsplit('/').next().unwrap_or(path).to_string();
        let first = |texts: [String; 3]| texts.into_iter().find(|text| !text.is_empty()).unwrap_or_default();
        disks.push(Disk {
            id: first([text(block, "IdUUID"), end.clone(), String::new()]),
            name: match first([text(block, "HintName"), text(block, "IdLabel"), maker.trim().to_string()]) {
                name if name.is_empty() => end,
                name => name,
            },
            place,
            is_optical: is(device, "Optical"),
            block: path.to_string(),
            can_eject: is(device, "Ejectable"),
            can_power_off: is(device, "CanPowerOff"),
            drive,
        });
    }
    disks.sort_by(|one, other| one.block.cmp(&other.block));
    // Two copies of one disk have the same number.
    let mut seen = std::collections::HashSet::new();
    for disk in &mut disks {
        if !seen.insert(disk.id.clone()) {
            disk.id = disk.block.clone();
        }
    }
    disks
}

fn read(bus: &Connection) -> zbus::Result<Vec<Disk>> {
    let place = "/org/freedesktop/UDisks2";
    let service = Proxy::new(bus, SERVICE, place, "org.freedesktop.DBus.ObjectManager")?;
    let objects: ManagedObjects = service.call("GetManagedObjects", &())?;
    Ok(found(&objects))
}

/// Listens to the service in a thread of its own, until this goes.
pub struct Disks(Arc<Mutex<Option<Connection>>>);

impl Disks {
    /// Tells all of them now, and again whenever one comes, goes or is opened. Nothing if nobody knows them.
    pub fn follow(tell: impl Fn(Option<Vec<Disk>>) + Send + 'static) -> Self {
        let own = Arc::new(Mutex::new(None));
        let place = own.clone();
        std::thread::spawn(move || {
            if let Err(error) = listen(&place, &tell) {
                eprintln!("the disks are not known: {error}");
                tell(None);
            }
        });
        Self(own)
    }
}

impl Drop for Disks {
    fn drop(&mut self) {
        let bus = self.0.lock().unwrap_or_else(|error| error.into_inner()).take();
        _ = bus.map(Connection::close);
    }
}

fn listen(place: &Mutex<Option<Connection>>, tell: &dyn Fn(Option<Vec<Disk>>)) -> zbus::Result<()> {
    let bus = Connection::system()?;
    let rule = zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(SERVICE)?.build();
    let news = MessageIterator::for_match_rule(rule, &bus, Some(64))?;
    *place.lock().unwrap_or_else(|error| error.into_inner()) = Some(bus.clone());
    let mut known = read(&bus)?;
    tell(Some(known.clone()));
    for message in news {
        // What it does itself, such as to mount something, ends with a change of the disk.
        let is_job = message?.header().path().is_some_and(|path| path.contains("/jobs/"));
        if is_job {
            continue;
        }
        std::thread::sleep(REST);
        let now = read(&bus)?;
        if now != known {
            known = now;
            tell(Some(known.clone()));
        }
    }
    Ok(())
}

/// Opens a disk, which can ask for a password. Where its files are then.
pub fn open(disk: &Disk) -> zbus::Result<PathBuf> {
    let bus = Connection::system()?;
    let part = Proxy::new(&bus, SERVICE, disk.block.as_str(), FILES)?;
    let place: String = part.call("Mount", &(HashMap::<&str, Value>::new(),))?;
    Ok(PathBuf::from(place))
}

/// Closes a disk and lets it go, so that it can be taken out.
pub fn let_go(disk: &Disk) -> Result<(), String> {
    if disk.block.is_empty() {
        let Some(place) = &disk.place else { return Ok(()) };
        return let_go_place(place);
    }
    let say = |error: zbus::Error| match error {
        // Without the name of the error, which is for programs.
        zbus::Error::MethodError(_, Some(text), _) => text,
        other => other.to_string(),
    };
    let bus = Connection::system().map_err(say)?;
    let nothing = || (HashMap::<&str, Value>::new(),);
    if disk.place.is_some() {
        let part = Proxy::new(&bus, SERVICE, disk.block.as_str(), FILES).map_err(say)?;
        part.call::<_, _, ()>("Unmount", &nothing()).map_err(say)?;
    }
    let method = match (disk.can_eject, disk.can_power_off) {
        (true, _) => "Eject",
        (_, true) => "PowerOff",
        _ => return Ok(()),
    };
    // Another part of it can still be open. This one is closed, and that is what was asked.
    let drive = Proxy::new(&bus, SERVICE, disk.drive.as_str(), DRIVE).map_err(say)?;
    if let Err(error) = drive.call::<_, _, ()>(method, &nothing()) {
        eprintln!("{} stays: {}", disk.name, say(error));
    }
    Ok(())
}

fn let_go_place(place: &Path) -> Result<(), String> {
    // Not every disk can be put out; the others are only let go.
    let run = |way: &str| {
        let words = [OsStr::new("mount"), OsStr::new(way), place.as_os_str()];
        std::process::Command::new("gio").args(words).env("LC_ALL", "C").output()
    };
    let is_out = run("--eject").is_ok_and(|output| output.status.success());
    let output = if is_out { return Ok(()) } else { run("--unmount").map_err(|error| error.to_string())? };
    let text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    output.status.success().then_some(()).ok_or(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::names::OwnedInterfaceName;
    use zbus::zvariant::OwnedObjectPath;

    fn facts<const N: usize>(all: [(&str, Value); N]) -> Facts {
        all.into_iter().map(|(name, value)| (name.to_string(), value.try_to_owned().unwrap())).collect()
    }

    fn path(name: &str) -> Value<'static> {
        zbus::zvariant::ObjectPath::try_from(format!("/d/{name}")).unwrap().into()
    }

    #[test]
    fn only_what_was_plugged_in_is_shown() {
        let block = |uuid: &str, label: &str, is_system: bool, drive: &str| {
            facts([
                ("IdUUID", uuid.into()),
                ("IdLabel", label.into()),
                ("HintSystem", is_system.into()),
                ("HintIgnore", false.into()),
                ("Drive", path(drive)),
            ])
        };
        let mounted = |places: &[&str]| {
            let places: Vec<Vec<u8>> = places.iter().map(|place| format!("{place}\0").into_bytes()).collect();
            facts([("MountPoints", places.into())])
        };
        let drive = facts([
            ("Vendor", "Kingston".into()),
            ("Model", "Traveler".into()),
            ("CanPowerOff", true.into()),
        ]);
        let objects: ManagedObjects = [
            ("sda1", vec![(BLOCK, block("1", "root", true, "disk")), (FILES, mounted(&["/"]))]),
            ("sdb1", vec![(BLOCK, block("2", "", false, "stick")), (FILES, mounted(&[]))]),
            (
                "sdb2",
                vec![(BLOCK, block("2", "Fotos", false, "stick")), (FILES, mounted(&["/media/me/Fotos"]))],
            ),
            ("sdb3", vec![(BLOCK, block("4", "no files", false, "stick"))]),
            ("stick", vec![(DRIVE, drive)]),
        ]
        .into_iter()
        .map(|(name, parts)| {
            let parts =
                parts.into_iter().map(|(name, facts)| (OwnedInterfaceName::try_from(name).unwrap(), facts));
            (OwnedObjectPath::try_from(format!("/d/{name}")).unwrap(), parts.collect())
        })
        .collect();
        let disks = found(&objects);
        let names: Vec<_> = disks.iter().map(|disk| (disk.name.as_str(), disk.id.as_str())).collect();
        assert_eq!(names, [("Kingston Traveler", "2"), ("Fotos", "/d/sdb2")]);
        assert_eq!(disks[1].place.as_deref(), Some(Path::new("/media/me/Fotos")));
        assert!(disks[0].place.is_none() && disks[0].can_power_off && !disks[0].can_eject);
        assert!(found(&ManagedObjects::new()).is_empty());
    }
}
