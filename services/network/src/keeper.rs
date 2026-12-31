//! Keeps what NetworkManager tells, and begins what somebody wants.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_bus::{BUS, is_refused};
use plumora_link::{Failed, Network, NetworkAct, State, Target, Why};
use zbus::{Connection, Message, OwnedObjectPath};

use crate::know::{Interfaces, Known, Values};
use crate::plan::{Job, NONE, plan};
use crate::work::{Begun, SAVED, builder, work};
use crate::world::{ACTIVE, DEVICE, MANAGER, POINT, WIRELESS, World};

/// One change comes as several signals.
const TOGETHER: Duration = Duration::from_millis(100);
const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

pub enum Event {
    Heard(Message),
    /// The bus has ended.
    Ended,
    Does(NetworkAct),
    /// What has come of joining something.
    Tried(Target, Result<Begun, Why>),
}

struct Keeper<'a> {
    address: Option<&'a str>,
    events: &'a Sender<Event>,
    connection: Connection,
    world: World,
    /// What somebody wanted last, until it works or has failed.
    tried: Option<(Target, Begun)>,
    failed: Option<Failed>,
}

pub fn run(address: Option<&str>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    let signal = |more: &str| format!("type='signal',sender='{MANAGER}',{more}");
    let mut rules = vec![
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{MANAGER}'"),
        signal(&format!("interface='{OBJECTS}'")),
        signal(&format!("interface='{SAVED}',member='Updated'")),
        signal(&format!("interface='{DEVICE}',member='StateChanged'")),
        signal(&format!("interface='{ACTIVE}',member='StateChanged'")),
    ];
    // Others change all the time, such as how much was sent.
    for interface in [MANAGER, DEVICE, WIRELESS, POINT, ACTIVE] {
        rules.push(signal(&format!("interface='{PROPERTIES}',arg0='{interface}'")));
    }
    plumora_base::always("the bus of the system, for the networks", heard, || {
        tell(State::Network(Network::default()));
        let event = |message: Option<_>| message.map_or(Event::Ended, Event::Heard);
        let connection = plumora_bus::begin(builder(address), &rules, events, event)?;
        let (world, tried, failed) = Default::default();
        Keeper { address, events, connection, world, tried, failed }.follow(heard, tell);
        zbus::Result::Ok(())
    });
}

impl Keeper<'_> {
    /// Until the bus ends.
    fn follow(&mut self, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
        let mut before = Network::default();
        self.meet();
        let mut due = Some(Instant::now());
        loop {
            let event = match due {
                Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Event::Heard(message)) => {
                    // What is no signal of this kind changes nothing.
                    let _ = self.hear(&message);
                }
                Ok(Event::Does(does)) => self.act(does),
                Ok(Event::Tried(what, Ok(begun))) => self.tried = Some((what, begun)),
                Ok(Event::Tried(what, Err(why))) => self.failed = Some(Failed { what, why }),
                Err(RecvTimeoutError::Timeout) => {
                    due = None;
                    self.settle();
                    let now = Network { failed: self.failed.clone(), ..self.world.told() };
                    if now != before {
                        tell(State::Network(now.clone()));
                        before = now;
                    }
                    continue;
                }
            }
            due.get_or_insert_with(|| Instant::now() + TOGETHER);
        }
    }

    /// NetworkManager may be there. It is not started for this: who does not have it running wants it so.
    fn meet(&mut self) {
        (self.world, self.tried, self.failed) = Default::default();
        let is_there = plumora_bus::ask(&self.connection, "NameHasOwner", &(MANAGER,))
            .and_then(|answer| answer.body().deserialize::<bool>());
        if !is_there.unwrap_or(false) {
            return;
        }
        let all = self
            .ask("/org/freedesktop", OBJECTS, "GetManagedObjects")
            .and_then(|answer| answer.body().deserialize::<HashMap<OwnedObjectPath, Interfaces>>());
        match all {
            Ok(all) => {
                let all: HashMap<_, _> = all.into_iter().map(|(path, it)| (path.as_str().to_string(), it)).collect();
                let saved: Vec<_> =
                    all.iter().filter(|(_, it)| it.contains_key(SAVED)).map(|(path, _)| path.clone()).collect();
                self.world = World::new(all);
                for path in saved {
                    if !self.learn(&path) {
                        break;
                    }
                }
            }
            Err(error) => complain!("plumora-daemon: NetworkManager does not say what it has: {error}"),
        }
    }

    fn ask(&self, path: &str, interface: &str, what: &str) -> zbus::Result<Message> {
        zbus::block_on(self.connection.call_method(Some(MANAGER), path, Some(interface), what, &()))
    }

    /// Not if it does not answer at all: then every other one would wait as long.
    fn learn(&mut self, path: &str) -> bool {
        let settings =
            self.ask(path, SAVED, "GetSettings").and_then(|answer| answer.body().deserialize::<Interfaces>());
        match settings {
            Ok(settings) => self.world.learn(path, Known::read(&settings)),
            // It is somebody else's, or has gone.
            Err(error) => return is_refused(&error),
        }
        true
    }

    fn hear(&mut self, message: &Message) -> Option<()> {
        let header = message.header();
        let path = header.path()?.as_str();
        let body = message.body();
        match (header.interface()?.as_str(), header.member()?.as_str()) {
            (BUS, _) => self.meet(),
            (PROPERTIES, "PropertiesChanged") => {
                let (interface, values, _) = body.deserialize::<(String, Values, Vec<String>)>().ok()?;
                self.world.change(path, &interface, values);
            }
            (OBJECTS, "InterfacesAdded") => {
                let (path, interfaces) = body.deserialize::<(OwnedObjectPath, Interfaces)>().ok()?;
                if interfaces.contains_key(SAVED) {
                    self.learn(path.as_str());
                }
                self.world.come(path.as_str(), interfaces);
            }
            (OBJECTS, "InterfacesRemoved") => {
                let (path, _) = body.deserialize::<(OwnedObjectPath, Vec<String>)>().ok()?;
                self.world.go(path.as_str());
            }
            (SAVED, "Updated") => {
                self.learn(path);
            }
            // The state itself comes with the values, but only here is the reason.
            (DEVICE, "StateChanged") => {
                let (state, _, reason) = body.deserialize::<(u32, u32, u32)>().ok()?;
                self.world.device_is(path, state, reason);
            }
            (ACTIVE, "StateChanged") => {
                let (state, reason) = body.deserialize::<(u32, u32)>().ok()?;
                self.world.active_is(path, state, reason);
            }
            _ => {}
        }
        Some(())
    }

    fn act(&mut self, does: NetworkAct) {
        let what = match &does {
            NetworkAct::Join { net, .. } => Some(Target::Net(net.clone())),
            NetworkAct::Tunnel(id) => Some(Target::Tunnel(id.clone())),
            NetworkAct::Share(_) => Some(Target::Hotspot),
            _ => None,
        };
        // To look for networks changes nothing about what was wanted before.
        if !matches!(does, NetworkAct::Search) {
            (self.tried, self.failed) = (None, None);
            self.world.forget_failures();
        }
        match plan(&self.world, does) {
            Ok(Some(job)) => self.begin(job, what),
            Ok(None) => {}
            Err(failed) => self.failed = Some(failed),
        }
    }

    fn begin(&self, job: Job, what: Option<Target>) {
        let (address, events) = (self.address.map(str::to_string), self.events.clone());
        thread::spawn(move || {
            let done = work(address.as_deref(), &job);
            if let (Some(what), Some(done)) = (what, done.transpose()) {
                // Without anybody there it does not matter any more.
                let _ = events.send(Event::Tried(what, done));
            }
        });
    }

    /// Whether what was wanted works now, or never will.
    fn settle(&mut self) {
        let Some((what, begun)) = self.tried.take() else { return };
        let device = if begun.device == NONE { "" } else { &begun.device };
        if let Some(why) = self.world.failure(&begun.active, device) {
            // As if nobody had wanted it: a connection with a wrong password would be tried again and again.
            if let Some(made) = begun.made {
                self.begin(Job::Delete(vec![made]), None);
            }
            self.failed = Some(Failed { what, why });
        } else if !self.world.is_on(&begun.active) {
            self.tried = Some((what, begun));
        }
    }
}
