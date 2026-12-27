//! What PipeWire knows: the ways for sound with their volume, the cards, the programs that play or hear, and
//! who uses the microphone or the camera. `pw-dump` tells every change by itself, so that nobody asks again
//! and again.

use crate::apps;
use rustix::fs::inotify;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{BufReader, Read};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// As loud as a device or a program can become here, where 1 is what was recorded.
pub const LOUDEST: f32 = 1.5;
/// Up to this nobody hears anything, 80 dB below what was recorded. Channels that are not alike stay here
/// in place of complete silence, so that they keep their parts: PipeWire tells six digits of a volume.
const SILENT: f32 = 0.047;
/// How long a name of a program or a device can be. Any program can give itself one.
const LONGEST: usize = 80;

/// Everything the desktop shows about the sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sounds {
    /// Whether PipeWire answers.
    pub there: bool,
    pub outputs: Vec<Way>,
    pub inputs: Vec<Way>,
    pub cards: Vec<Card>,
    pub programs: Vec<Program>,
    pub ears: Vec<Ear>,
    /// Whether somebody gets a picture of the screen.
    pub screen: bool,
}

/// A way for sound out of the computer, or into it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    pub number: u32,
    /// Another number, which is never given again.
    pub serial: u64,
    pub name: String,
    pub chosen: bool,
    pub muted: bool,
    /// How loud each channel is, as people hear it.
    pub volumes: Vec<f32>,
    /// Their names, such as `FL`.
    pub channels: Vec<String>,
    /// The sockets of the card that this way can use, such as the headphones.
    pub ports: Vec<Port>,
    /// The card, and its number for this way.
    card: Option<(u32, u32)>,
}

/// One of the sockets of a card, or one of the ways in which it works.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Port {
    pub number: u32,
    pub name: String,
    pub chosen: bool,
}

/// A device with more than one way to work: speakers or HDMI, or a headset with and without its microphone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub number: u32,
    pub name: String,
    pub profiles: Vec<Port>,
}

/// A program that plays something, or hears.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    pub number: u32,
    pub name: String,
    /// The file of the program, which finds its icon.
    pub file: String,
    /// What it plays, if it says that.
    pub title: String,
    pub hears: bool,
    pub muted: bool,
    pub volumes: Vec<f32>,
    /// The number of the way that somebody has chosen for it.
    pub way: Option<u32>,
}

/// A program that uses the microphone or the camera now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ear {
    pub name: String,
    pub file: String,
    pub camera: bool,
}

/// How loud something with these channels is: as its loudest one.
pub fn loudness(volumes: &[f32]) -> f32 {
    let loudest = volumes.iter().copied().fold(0.0, f32::max);
    if loudest <= SILENT * 1.02 { 0.0 } else { loudest }
}

/// The same channels, louder or quieter. Each keeps its part.
pub fn as_loud(volumes: &[f32], new: f32) -> Vec<f32> {
    let loudest = volumes.iter().copied().fold(0.0, f32::max);
    let are_alike = volumes.iter().all(|volume| loudest - volume < 0.001);
    let new = new.clamp(if are_alike { 0.0 } else { SILENT }, LOUDEST);
    let part = |volume: &f32| if loudest > 0.0 { (volume / loudest).clamp(0.0, 1.0) } else { 1.0 };
    volumes.iter().map(|volume| new * part(volume)).collect()
}

const LEFT: [&str; 10] = ["FL", "RL", "SL", "FLC", "RLC", "FLW", "FLH", "TFL", "TRL", "TSL"];
const RIGHT: [&str; 10] = ["FR", "RR", "SR", "FRC", "RRC", "FRW", "FRH", "TFR", "TRR", "TSR"];

impl Way {
    pub fn volume(&self) -> f32 {
        loudness(&self.volumes)
    }

    fn loudest_of(&self, names: &[&str]) -> Option<f32> {
        let channels = self.channels.iter().zip(&self.volumes);
        channels
            .filter(|(name, _)| names.contains(&name.as_str()))
            .map(|(_, volume)| *volume)
            .reduce(f32::max)
    }

    /// From -1, where only the left is heard, to 1. `None` if there are no two sides.
    pub fn balance(&self) -> Option<f32> {
        let (left, right) = (self.loudest_of(&LEFT)?, self.loudest_of(&RIGHT)?);
        let all = left.max(right);
        Some(if all <= 0.0 { 0.0 } else { (right - left) / all })
    }

    /// The channels with another balance, as loud as before.
    pub fn balanced(&self, balance: f32) -> Vec<f32> {
        let (all, balance) = (self.volumes.iter().copied().fold(SILENT, f32::max), balance.clamp(-1.0, 1.0));
        let volumes = self.channels.iter().zip(&self.volumes).map(|(name, volume)| {
            if LEFT.contains(&name.as_str()) {
                all * (1.0 - balance.max(0.0))
            } else if RIGHT.contains(&name.as_str()) {
                all * (1.0 + balance.min(0.0))
            } else {
                *volume
            }
        });
        volumes.collect()
    }

    /// Makes its channels so loud. A way of a card is changed there, which also remembers it.
    pub fn set_volumes(&self, volumes: &[f32]) -> bool {
        if self.channels.is_empty() {
            let volume = format!("{:.3}", loudness(volumes));
            return apps::call(&["wpctl", "set-volume", &self.number.to_string(), &volume]);
        }
        let volumes = linear(volumes);
        let port = self.ports.iter().find(|port| port.chosen);
        match (self.card, port) {
            (Some((card, place)), Some(port)) => tell(
                card,
                "Route",
                &format!(
                    "{{ index: {}, device: {place}, props: {{ channelVolumes: {volumes} }}, save: true }}",
                    port.number
                ),
            ),
            _ => tell(self.number, "Props", &format!("{{ channelVolumes: {volumes} }}")),
        }
    }

    pub fn take_port(&self, port: u32) -> bool {
        let Some((card, place)) = self.card else { return false };
        tell(card, "Route", &format!("{{ index: {port}, device: {place}, save: true }}"))
    }
}

impl Program {
    pub fn volume(&self) -> f32 {
        loudness(&self.volumes)
    }
}

pub fn set_volumes_of_program(number: u32, volumes: &[f32]) -> bool {
    tell(number, "Props", &format!("{{ channelVolumes: {} }}", linear(volumes)))
}

pub fn set_profile(card: u32, profile: u32) -> bool {
    tell(card, "Profile", &format!("{{ index: {profile}, save: true }}"))
}

/// Everything plays there from now on that has no way of its own.
pub fn choose_way(number: u32) -> bool {
    apps::call(&["wpctl", "set-default", &number.to_string()])
}

pub fn set_muted(number: u32, muted: bool) -> bool {
    apps::call(&["wpctl", "set-mute", &number.to_string(), if muted { "1" } else { "0" }])
}

/// A program plays on this way, or on the one of all others again.
pub fn send_program(number: u32, way: Option<u64>) -> bool {
    let number = number.to_string();
    match way {
        Some(way) => apps::call(&["pw-metadata", &number, "target.object", &way.to_string(), "Spa:Id"]),
        None => apps::call(&["pw-metadata", "-d", &number, "target.object"]),
    }
}

/// PipeWire multiplies the sound, and people hear the cube root of that.
fn linear(volumes: &[f32]) -> String {
    let volumes: Vec<String> = volumes.iter().map(|volume| format!("{:.6}", volume.powi(3))).collect();
    format!("[ {} ]", volumes.join(", "))
}

fn tell(number: u32, what: &str, value: &str) -> bool {
    apps::call(&["pw-cli", "set-param", &number.to_string(), what, value])
}

// ---- What `pw-dump` says

/// The parts of PipeWire of which the desktop wants to know something.
enum Thing {
    Node(Box<Node>),
    Card(Box<Sockets>),
    Link(u32, u32),
    /// The names of the ways that are chosen, and the ways of single programs.
    Chosen {
        output: String,
        input: String,
        ways: BTreeMap<u32, String>,
    },
}

#[derive(Default)]
struct Node {
    serial: u64,
    /// What it is, such as `Audio/Sink`.
    class: String,
    /// Its name for programs, and for people.
    name: String,
    title: String,
    program: String,
    file: String,
    plays: String,
    volumes: Vec<f32>,
    channels: Vec<String>,
    muted: bool,
    is_running: bool,
    is_camera: bool,
    /// A picture of the screen, which is there only while somebody wants it.
    is_screen: bool,
    /// A part of a filter, a meter, or a sound of the desktop: nobody wants to see it.
    is_inner: bool,
    card: Option<(u32, u32)>,
}

#[derive(Default)]
struct Sockets {
    name: String,
    profiles: Vec<Port>,
    ports: Vec<Socket>,
}

struct Socket {
    port: Port,
    is_input: bool,
    /// For which ways of the card it is, and of which it is the one in use.
    places: Vec<u32>,
    used_by: Vec<u32>,
}

/// All of them, by their numbers.
#[derive(Default)]
pub struct Table(BTreeMap<u32, Thing>);

impl Table {
    /// Everything as it is now, for a program that lives only for a moment.
    pub fn read() -> Option<Self> {
        let mut table = Self::default();
        table.take(dump(&[])?);
        (!table.0.is_empty()).then_some(table)
    }

    /// Takes over a list of changes. Of what was chosen it says only which part is new, and nothing about
    /// what is no longer chosen: this has to be read again, and here is its number.
    fn take(&mut self, changes: Value) -> Option<u32> {
        let mut to_read = None;
        for change in changes.as_array().into_iter().flatten() {
            let Some(number) = change["id"].as_u64().and_then(|number| u32::try_from(number).ok()) else {
                continue;
            };
            match read(change) {
                Some(Thing::Chosen { .. }) if self.0.contains_key(&number) => to_read = Some(number),
                Some(thing) => _ = self.0.insert(number, thing),
                None => _ = self.0.remove(&number),
            }
        }
        to_read
    }

    /// Takes the whole of one part in the place of what was known.
    fn renew(&mut self, number: u32, whole: Value) {
        if whole.as_array().is_some_and(|parts| !parts.is_empty()) {
            self.0.remove(&number);
            self.take(whole);
        }
    }

    fn nodes(&self) -> impl Iterator<Item = (u32, &Node)> {
        self.0.iter().filter_map(|(number, thing)| match thing {
            Thing::Node(node) => Some((*number, &**node)),
            _ => None,
        })
    }

    /// The nodes from which this one gets its sound or its picture.
    fn sources_of(&self, number: u32) -> impl Iterator<Item = &Node> {
        let links = self.0.values().filter_map(move |thing| match thing {
            Thing::Link(from, to) if *to == number => Some(from),
            _ => None,
        });
        links.filter_map(|from| match self.0.get(from) {
            Some(Thing::Node(node)) => Some(&**node),
            _ => None,
        })
    }

    pub fn sounds(&self) -> Sounds {
        let none = (String::new(), String::new(), BTreeMap::new());
        let chosen = self.0.values().find_map(|thing| match thing {
            Thing::Chosen { output, input, ways } => Some((output, input, ways)),
            _ => None,
        });
        let (output, input, ways) = chosen.unwrap_or((&none.0, &none.1, &none.2));
        let ways_of = |class: &str, chosen: &str| {
            let nodes = self.nodes().filter(|(_, node)| node.class.starts_with(class));
            nodes.map(|(number, node)| self.way(number, node, chosen)).collect::<Vec<_>>()
        };
        let outputs = ways_of("Audio/Sink", output);
        let inputs = ways_of("Audio/Source", input);
        let all = || outputs.iter().chain(&inputs);
        let find = |target: &str| {
            // Both are allowed there: the number that is never given again, and the name.
            let serial = target.parse().ok();
            let node = self.nodes().find(|(_, node)| Some(node.serial) == serial || node.name == target)?;
            all().find(|way| way.number == node.0).map(|way| way.number)
        };
        let programs = self.nodes().filter(|(_, node)| !node.is_inner).filter_map(|(number, node)| {
            let hears = match node.class.as_str() {
                "Stream/Output/Audio" => false,
                "Stream/Input/Audio" => true,
                _ => return None,
            };
            Some(Program {
                number,
                name: node.program.clone(),
                file: node.file.clone(),
                title: if node.plays == node.program { String::new() } else { node.plays.clone() },
                hears,
                muted: node.muted,
                volumes: node.volumes.clone(),
                way: ways.get(&number).and_then(|target| find(target)),
            })
        });
        let cards = self.0.iter().filter_map(|(number, thing)| match thing {
            Thing::Card(card) if card.profiles.len() > 1 => {
                Some(Card { number: *number, name: card.name.clone(), profiles: card.profiles.clone() })
            }
            _ => None,
        });
        let (programs, cards) = (programs.collect(), cards.collect());
        let screen = self.nodes().any(|(_, node)| node.is_screen);
        Sounds { there: !self.0.is_empty(), cards, programs, ears: self.ears(), screen, outputs, inputs }
    }

    fn way(&self, number: u32, node: &Node, chosen: &str) -> Way {
        let is_input = node.class.starts_with("Audio/Source");
        let ports = node.card.and_then(|(card, place)| match self.0.get(&card) {
            Some(Thing::Card(card)) => {
                let ports = card.ports.iter();
                let ports =
                    ports.filter(|socket| socket.is_input == is_input && socket.places.contains(&place));
                let port =
                    |socket: &Socket| Port { chosen: socket.used_by.contains(&place), ..socket.port.clone() };
                Some(ports.map(port).collect())
            }
            _ => None,
        });
        Way {
            number,
            serial: node.serial,
            name: node.title.clone(),
            chosen: node.name == chosen,
            muted: node.muted,
            volumes: node.volumes.clone(),
            channels: node.channels.clone(),
            ports: ports.unwrap_or_default(),
            card: node.card,
        }
    }

    /// Who uses the microphone or the camera. What only hears what the computer plays does not count, nor
    /// who records the screen.
    fn ears(&self) -> Vec<Ear> {
        let mut ears: Vec<Ear> = Vec::new();
        for (number, node) in self.nodes().filter(|(_, node)| node.is_running && !node.is_inner) {
            let (camera, uses) = match node.class.as_str() {
                "Stream/Input/Audio" => {
                    (false, self.sources_of(number).any(|source| source.class.starts_with("Audio/Source")))
                }
                "Stream/Input/Video" => (true, self.sources_of(number).any(|source| source.is_camera)),
                _ => continue,
            };
            let ear = Ear { name: node.program.clone(), file: node.file.clone(), camera };
            if uses && !ears.contains(&ear) {
                ears.push(ear);
            }
        }
        ears
    }
}

fn dump(words: &[&str]) -> Option<Value> {
    let output = Command::new("pw-dump").arg("--no-colors").args(words).output().ok()?;
    serde_json::from_slice(&output.stdout).ok()
}

/// One line without signs that would disturb it. Every program can say what it likes here.
fn clean(text: &str) -> String {
    let turns = |c: &char| matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let text = text.chars().filter(|c| !turns(c)).map(|c| if c.is_control() { ' ' } else { c });
    text.take(LONGEST).collect::<String>().trim().to_string()
}

/// What a part of PipeWire says about itself, or nothing if it is gone or of no interest.
fn read(object: &Value) -> Option<Thing> {
    let info = &object["info"];
    match object["type"].as_str()?.rsplit(':').next()? {
        "Node" => read_node(info).map(|node| Thing::Node(Box::new(node))),
        "Device" => read_card(info).map(|card| Thing::Card(Box::new(card))),
        "Link" => {
            let end = |name: &str| info[name].as_u64().and_then(|number| u32::try_from(number).ok());
            Some(Thing::Link(end("output-node-id")?, end("input-node-id")?))
        }
        "Metadata" if object["props"]["metadata.name"] == "default" => Some(read_chosen(&object["metadata"])),
        _ => None,
    }
}

/// The first of these that says something.
fn first<'a>(props: &'a Value, names: &[&str]) -> &'a str {
    let said = |name: &&str| props[*name].as_str().filter(|text| !text.trim().is_empty());
    names.iter().find_map(said).unwrap_or_default()
}

/// A number of PipeWire, which some programs write as a text.
fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

fn is_yes(value: &Value) -> bool {
    value == true || value == "true" || value == "1"
}

fn read_node(info: &Value) -> Option<Node> {
    let props = info["props"].as_object().map(|_| &info["props"])?;
    let class = props["media.class"].as_str()?;
    if !["Audio/", "Video/", "Stream/"].iter().any(|start| class.starts_with(start)) {
        return None;
    }
    let sound = &info["params"]["Props"];
    let sound = sound.as_array().into_iter().flatten().find(|part| part["channelVolumes"].is_array());
    let sound = sound.unwrap_or(&Value::Null);
    let numbers = sound["channelVolumes"].as_array().into_iter().flatten().filter_map(Value::as_f64);
    let volumes: Vec<f32> =
        numbers.map(|volume| (volume.max(0.0).cbrt() as f32).min(10.0)).take(MOST_CHANNELS).collect();
    let names = sound["channelMap"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let mut channels: Vec<String> = names.map(clean).take(MOST_CHANNELS).collect();
    channels.resize(volumes.len(), String::new());
    let text = |names: &[&str]| clean(first(props, names));
    let role = first(props, &["media.role"]).to_lowercase();
    let is_from = |start: &str| props["node.name"].as_str().is_some_and(|name| name.starts_with(start));
    let is_ours = is_from("plumora-");
    let is_portal = is_from("xdg-desktop-portal") || is_from("xdpw");
    let slot = number(&props["device.id"]).zip(number(&props["card.profile.device"]));
    Some(Node {
        serial: number(&props["object.serial"]).unwrap_or_default(),
        class: class.to_string(),
        name: first(props, &["node.name"]).to_string(),
        title: text(&["node.description", "node.nick", "node.name"]),
        program: text(&["application.name", "node.description", "application.process.binary", "node.name"]),
        file: text(&["pipewire.access.portal.app_id", "application.id", "application.process.binary"]),
        plays: text(&["media.title", "media.name"]),
        volumes,
        channels,
        muted: sound["mute"] == true,
        is_running: info["state"] == "running",
        is_camera: role == "camera" || ["v4l2", "libcamera"].contains(&first(props, &["device.api"])),
        is_screen: class == "Video/Source" && (role == "screen" || is_portal),
        is_inner: is_ours
            || is_yes(&props["stream.monitor"])
            || !props["node.link-group"].is_null()
            || role == "notification"
            || role == "event",
        card: slot.and_then(|(card, place)| Some((u32::try_from(card).ok()?, u32::try_from(place).ok()?))),
    })
}

/// More than any device has.
const MOST_CHANNELS: usize = 64;
/// More ways to work than any card has.
const MOST_PORTS: usize = 64;

fn read_card(info: &Value) -> Option<Sockets> {
    let (props, params) = (&info["props"], &info["params"]);
    if props["media.class"] != "Audio/Device" {
        return None;
    }
    let list = |name: &str| params[name].as_array().into_iter().flatten().take(MOST_PORTS);
    let index = |value: &Value| u32::try_from(value["index"].as_u64()?).ok();
    let port = |value: &Value, chosen: bool| {
        let name = clean(first(value, &["description", "name"]));
        Some(Port { number: index(value)?, name, chosen })
    };
    let now = list("Profile").find_map(index);
    // One that cannot work now is only shown if it is in use.
    let is_there = |value: &&Value, used: bool| used || value["available"] != "no";
    let profiles = list("EnumProfile").filter(|value| is_there(value, index(value) == now));
    let profiles = profiles.filter_map(|value| port(value, index(value) == now)).collect();
    let used: Vec<(u32, u32)> = list("Route")
        .filter_map(|value| Some((index(value)?, u32::try_from(value["device"].as_u64()?).ok()?)))
        .collect();
    let ports = list("EnumRoute").filter_map(|value| {
        let number = index(value)?;
        let used_by: Vec<u32> =
            used.iter().filter(|(route, _)| *route == number).map(|(_, place)| *place).collect();
        let places = value["devices"].as_array().into_iter().flatten();
        let places = places.filter_map(|place| u32::try_from(place.as_u64()?).ok()).collect();
        let is_input = value["direction"] == "Input";
        is_there(&value, !used_by.is_empty()).then_some(Socket {
            port: port(value, false)?,
            is_input,
            places,
            used_by,
        })
    });
    let name = clean(first(props, &["device.description", "device.nick", "device.name"]));
    Some(Sockets { name, profiles, ports: ports.collect() })
}

fn read_chosen(metadata: &Value) -> Thing {
    let (mut output, mut input, mut ways) = (String::new(), String::new(), BTreeMap::new());
    for entry in metadata.as_array().into_iter().flatten() {
        let name = || entry["value"]["name"].as_str().unwrap_or_default().to_string();
        match entry["key"].as_str().unwrap_or_default() {
            "default.audio.sink" => output = name(),
            "default.audio.source" => input = name(),
            "target.object" => {
                let value = &entry["value"];
                let value = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
                if let (Some(program), true) = (entry["subject"].as_u64(), value != "-1") {
                    ways.insert(program as u32, value);
                }
            }
            _ => {}
        }
    }
    Thing::Chosen { output, input, ways }
}

// ---- Hearing of every change

/// Tells what there is, and again after every change of it, for as long as somebody listens. This blocks,
/// and belongs into a thread of its own.
pub fn follow(tell: impl Fn(Sounds) -> bool) {
    /// PipeWire can end and come again, but one that ends at once does not come faster by being asked.
    const FIRST: Duration = Duration::from_secs(1);
    const LAST: Duration = Duration::from_secs(60);
    let Some(door) = door() else { return };
    let mut pause = FIRST;
    loop {
        if UnixStream::connect(&door).is_err() {
            if let Err(error) = wait_for(&door) {
                eprintln!("nobody sees when PipeWire comes: {error}");
                return;
            }
            continue;
        }
        let began = Instant::now();
        match listen(&tell) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                eprintln!("changes of the sound are not seen: pw-dump: {error}");
                _ = tell(without_changes());
                return;
            }
        }
        if !tell(Sounds::default()) {
            return;
        }
        pause = if began.elapsed() > LAST { FIRST } else { (pause * 2).min(LAST) };
        std::thread::sleep(pause);
    }
}

/// What `wpctl` alone knows. Some distributions have `pw-dump` in a package that is not always there.
fn without_changes() -> Sounds {
    let [outputs, inputs] = super::sound_devices();
    let ways = |devices: Vec<super::sound::Device>, now: Option<(f32, bool)>| {
        let way = |device: super::sound::Device| {
            let (volume, muted) = now.filter(|_| device.chosen).unwrap_or_default();
            let (number, volumes) = (device.number.parse().ok()?, vec![volume]);
            Some(Way {
                number,
                name: clean(&device.name),
                chosen: device.chosen,
                muted,
                volumes,
                ..Default::default()
            })
        };
        devices.into_iter().filter_map(way).collect::<Vec<_>>()
    };
    let (outputs, inputs) = (ways(outputs, super::playing()), ways(inputs, super::hearing()));
    Sounds { there: !outputs.is_empty() || !inputs.is_empty(), outputs, inputs, ..Default::default() }
}

/// Where PipeWire listens.
fn door() -> Option<PathBuf> {
    let folder = ["PIPEWIRE_RUNTIME_DIR", "XDG_RUNTIME_DIR"].iter().find_map(std::env::var_os)?;
    Some(PathBuf::from(folder).join("pipewire-0"))
}

/// Waits until something new has this name.
fn wait_for(file: &std::path::Path) -> std::io::Result<()> {
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else { return Ok(()) };
    let changes = inotify::init(inotify::CreateFlags::CLOEXEC)?;
    inotify::add_watch(&changes, folder, inotify::WatchFlags::CREATE | inotify::WatchFlags::MOVED_TO)?;
    // It can have come while nobody looked.
    if UnixStream::connect(file).is_ok() {
        return Ok(());
    }
    let mut place = [std::mem::MaybeUninit::uninit(); 4096];
    let mut news = inotify::Reader::new(&changes, &mut place);
    loop {
        let event = news.next()?;
        if event.file_name().is_some_and(|new| new.to_bytes() == name.as_encoded_bytes()) {
            // It is there before it answers.
            std::thread::sleep(Duration::from_millis(300));
            return Ok(());
        }
    }
}

/// Whether somebody still wants to hear it when PipeWire ends.
fn listen(tell: &impl Fn(Sounds) -> bool) -> std::io::Result<bool> {
    let mut child = Command::new("pw-dump")
        .args(["--monitor", "--no-colors"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let goes_on = child.stdout.take().is_none_or(|stream| read_changes(stream, tell));
    _ = child.kill();
    child.wait()?;
    Ok(goes_on)
}

fn read_changes(stream: impl Read, tell: &impl Fn(Sounds) -> bool) -> bool {
    let mut table = Table::default();
    let mut last = Sounds::default();
    for changes in serde_json::Deserializer::from_reader(BufReader::new(stream)).into_iter::<Value>() {
        // What cannot be read any more begins anew.
        let Ok(changes) = changes else { return true };
        if let Some(number) = table.take(changes)
            && let Some(whole) = dump(&[&number.to_string()])
        {
            table.renew(number, whole);
        }
        let now = table.sounds();
        if now != last {
            last = now.clone();
            if !tell(now) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const PART: &str = "PipeWire:Interface";

    fn node(id: u32, class: &str, props: &str, volumes: &str, state: &str) -> String {
        format!(
            r#"{{"id":{id},"type":"{PART}:Node","info":{{"state":"{state}","props":{{"media.class":"{class}","object.serial":{serial}{props}}},"params":{{"Props":[{{"mute":false,{volumes}}},{{}}]}}}}}}"#,
            serial = id + 1000,
        )
    }

    fn link(id: u32, from: u32, to: u32) -> String {
        format!(
            r#"{{"id":{id},"type":"{PART}:Link","info":{{"output-node-id":{from},"input-node-id":{to}}}}}"#
        )
    }

    fn table(parts: &[String]) -> Table {
        let mut table = Table::default();
        table.take(serde_json::from_str(&format!("[{}]", parts.join(","))).unwrap());
        table
    }

    fn chosen(output: &str, target: &str) -> String {
        format!(
            r#"{{"id":9,"type":"{PART}:Metadata","props":{{"metadata.name":"default"}},"metadata":[{{"subject":0,"key":"default.audio.sink","value":{{"name":"{output}"}}}},{{"subject":70,"key":"target.object","type":"Spa:Id","value":{target}}}]}}"#
        )
    }

    const STEREO: &str = r#""channelVolumes":[0.125,0.064],"channelMap":["FL","FR"]"#;

    #[test]
    fn what_is_chosen_is_read_again_as_a_whole() {
        let mut table = table(&some());
        let parts = |text: &str| serde_json::from_str::<Value>(&format!("[{text}]")).unwrap();
        // Only the microphone is new. This does not mean that nothing plays any more.
        let news = chosen("speakers", "1050").replace("default.audio.sink", "default.audio.source");
        assert_eq!(table.take(parts(&news)), Some(9));
        assert!(table.sounds().outputs.iter().any(|way| way.chosen));
        table.renew(9, parts(&chosen("hdmi", "1040")));
        let sounds = table.sounds();
        assert_eq!(sounds.outputs.iter().find(|way| way.chosen).map(|way| way.name.as_str()), Some("HDMI"));
        // An answer that is no answer changes nothing.
        table.renew(9, parts(""));
        table.renew(9, Value::Null);
        assert_eq!(table.sounds(), sounds);
    }

    fn some() -> Vec<String> {
        vec![
            chosen("speakers", "1050"),
            node(
                40,
                "Audio/Sink",
                r#","node.name":"speakers","node.description":"Speakers""#,
                STEREO,
                "idle",
            ),
            node(
                50,
                "Audio/Sink",
                r#","node.name":"hdmi","node.description":"HDMI","device.id":60,"card.profile.device":3"#,
                STEREO,
                "idle",
            ),
            node(
                41,
                "Audio/Source",
                r#","node.name":"mic""#,
                r#""channelVolumes":[1],"channelMap":["MONO"]"#,
                "idle",
            ),
            node(
                70,
                "Stream/Output/Audio",
                r#","application.name":"Firefox","media.name":"A song","application.process.binary":"firefox-esr""#,
                STEREO,
                "running",
            ),
            node(
                71,
                "Stream/Output/Audio",
                r#","application.name":"pw-play","media.role":"Notification""#,
                STEREO,
                "running",
            ),
            format!(
                r#"{{"id":60,"type":"{PART}:Device","info":{{"props":{{"media.class":"Audio/Device","device.description":"Card"}},"params":{{"EnumProfile":[{{"index":0,"description":"Off","available":"yes"}},{{"index":1,"description":"Analog","available":"yes"}},{{"index":2,"description":"HDMI","available":"no"}}],"Profile":[{{"index":1}}],"EnumRoute":[{{"index":4,"direction":"Output","description":"Headphones","available":"no","devices":[3]}},{{"index":5,"direction":"Output","description":"Speaker","available":"unknown","devices":[3,4]}},{{"index":6,"direction":"Input","description":"Mic","devices":[3]}}],"Route":[{{"index":5,"direction":"Output","device":3}}]}}}}}}"#
            ),
        ]
    }

    #[test]
    fn what_there_is_for_sound_is_read() {
        let sounds = table(&some()).sounds();
        assert!(sounds.there);
        let names = |ways: &[Way]| ways.iter().map(|way| (way.name.clone(), way.chosen)).collect::<Vec<_>>();
        assert_eq!(names(&sounds.outputs), [("Speakers".to_string(), true), ("HDMI".to_string(), false)]);
        // One without a name for people has only the other.
        assert_eq!(names(&sounds.inputs), [("mic".to_string(), false)]);
        let ports: Vec<_> = sounds.outputs[1].ports.iter().map(|port| (port.number, port.chosen)).collect();
        assert_eq!(ports, [(5, true)], "nothing is in the socket for headphones");
        assert_eq!(sounds.outputs[0].ports, []);
        let profiles: Vec<_> = sounds.cards[0].profiles.iter().map(|port| port.name.as_str()).collect();
        assert_eq!((sounds.cards.len(), profiles), (1, vec!["Off", "Analog"]));
        // The sounds of the desktop itself are no program.
        assert_eq!(sounds.programs.len(), 1);
        let firefox = &sounds.programs[0];
        assert_eq!(
            (firefox.name.as_str(), firefox.title.as_str(), firefox.way),
            ("Firefox", "A song", Some(50))
        );
        assert!((firefox.volume() - 0.5).abs() < 0.001);
    }

    #[test]
    fn a_change_replaces_what_was_known_and_nothing_takes_it_away() {
        let mut table = table(&some());
        table.take(
            serde_json::from_str(r#"[{"id":70,"info":null},{"id":71,"type":"x","info":null}]"#).unwrap(),
        );
        assert!(table.sounds().programs.is_empty());
        table.renew(9, serde_json::from_str(&format!("[{}]", chosen("hdmi", "-1"))).unwrap());
        assert_eq!(table.sounds().outputs.iter().map(|way| way.chosen).collect::<Vec<_>>(), [false, true]);
        for strange in ["{}", "[7]", r#"[{"id":-1}]"#, r#"[{"id":99999999999}]"#, r#"[{"id":1,"type":7}]"#] {
            table.take(serde_json::from_str(strange).unwrap());
        }
        assert_eq!(table.sounds().outputs.len(), 2);
    }

    #[test]
    fn a_shared_screen_is_known_from_a_camera() {
        let is_shared = |class: &str, props: &str| {
            table(&[node(7, class, props, r#""a":1"#, "suspended")]).sounds().screen
        };
        assert!(is_shared("Video/Source", r#","node.name":"xdpw-screencast""#));
        assert!(is_shared("Video/Source", r#","media.role":"Screen""#));
        assert!(!is_shared("Video/Source", r#","media.role":"Camera","node.name":"v4l2""#));
        assert!(!is_shared("Audio/Sink", ""));
    }

    #[test]
    fn who_uses_the_microphone_or_the_camera_is_known() {
        let recorder = |id, name: &str, state| {
            node(id, "Stream/Input/Audio", &format!(r#","application.name":"{name}""#), STEREO, state)
        };
        let video = |id, more: &str| node(id, "Stream/Input/Video", more, r#""a":1"#, "running");
        let mut parts = some();
        parts.extend([
            recorder(80, "Call", "running"),
            recorder(81, "Call", "running"),
            recorder(82, "Waits", "idle"),
            recorder(83, "Desktop sound", "running"),
            node(
                84,
                "Stream/Input/Audio",
                r#","application.name":"Meter","stream.monitor":"true""#,
                STEREO,
                "running",
            ),
            node(90, "Video/Source", r#","media.role":"Camera""#, r#""a":1"#, "running"),
            node(91, "Video/Source", r#","node.name":"xdg-desktop-portal-wlr""#, r#""a":1"#, "running"),
            video(92, r#","application.name":"Snapshot""#),
            video(93, r#","application.name":"Screen recorder""#),
        ]);
        let links = [(41, 80), (41, 81), (41, 82), (40, 83), (41, 84), (90, 92), (91, 93)];
        parts
            .extend(links.iter().enumerate().map(|(index, (from, to))| link(200 + index as u32, *from, *to)));
        let ears = table(&parts).sounds().ears;
        let ears: Vec<_> = ears.iter().map(|ear| (ear.name.as_str(), ear.camera)).collect();
        assert_eq!(ears, [("Call", false), ("Snapshot", true)]);
    }

    #[test]
    fn the_sides_keep_their_part_when_it_becomes_louder() {
        let way = |volumes: &[f32]| Way {
            volumes: volumes.to_vec(),
            channels: ["FL", "FR", "LFE"].map(str::to_string)[..volumes.len()].to_vec(),
            ..Default::default()
        };
        let near = |a: &[f32], b: &[f32]| {
            assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.001), "{a:?} {b:?}");
        };
        near(&as_loud(&[0.5, 0.25], 1.0), &[1.0, 0.5]);
        near(&as_loud(&[0.0, 0.0], 0.4), &[0.4, 0.4]);
        near(&as_loud(&[0.5], 9.0), &[LOUDEST]);
        // Also after silence.
        let silent = as_loud(&[0.5, 0.25], 0.0);
        assert_eq!(loudness(&silent), 0.0);
        near(&as_loud(&silent, 1.0), &[1.0, 0.5]);
        // The way over PipeWire, with its six digits.
        let told: Vec<f32> =
            silent.iter().map(|volume| ((volume.powi(3) * 1e6).round() / 1e6).cbrt()).collect();
        assert!(loudness(&told) == 0.0 && (as_loud(&told, 1.0)[1] - 0.5).abs() < 0.02, "{told:?}");
        assert_eq!(as_loud(&[0.5, 0.5], 0.0), [0.0, 0.0]);
        assert_eq!(way(&[0.5, 0.5]).balance(), Some(0.0));
        assert_eq!(way(&[0.5]).balance(), None);
        near(&way(&[0.8, 0.8, 0.3]).balanced(0.5), &[0.4, 0.8, 0.3]);
        near(&way(&[0.4, 0.8]).balanced(-1.0), &[0.8, 0.0]);
        let moved = way(&[0.8, 0.8]).balanced(-0.25);
        assert!((way(&moved).balance().unwrap() + 0.25).abs() < 0.001);
    }

    #[test]
    fn only_what_is_new_is_told() {
        let told = RefCell::new(0);
        let tell = |_| {
            *told.borrow_mut() += 1;
            true
        };
        let all = format!("[{}]", some().join(","));
        let other = r#"[{"id":5,"type":"PipeWire:Interface:Client","info":{}}]"#;
        // The last one ends in the middle, as when PipeWire is stopped.
        assert!(read_changes(format!("{all}\n{other}\n{all}\n[{{\"id\"").as_bytes(), &tell));
        assert_eq!(*told.borrow(), 1);
        assert!(!read_changes(all.as_bytes(), &|_| false));
    }

    #[test]
    fn a_name_cannot_disturb_a_line() {
        assert_eq!(clean(" a\nb\u{202E}c "), "a bc");
        assert_eq!(clean(&"ก".repeat(1000)).chars().count(), LONGEST);
    }
}
