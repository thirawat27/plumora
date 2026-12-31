//! Keeps what BlueZ tells, and begins what somebody wants.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_bus::{BUS, Later};
use plumora_link::{BlueWhy, Bluetooth, BluetoothAct, Question, State};
use zbus::{Connection, Message, OwnedObjectPath};

use crate::event::Event;
use crate::work::{Job, builder, work};
use crate::world::{ADAPTER, BATTERY, BLUEZ, DEVICE, Interfaces, Values, World};

/// One change comes as several signals.
const TOGETHER: Duration = Duration::from_millis(100);
/// To listen needs energy, and disturbs what is connected.
const SEARCH: Duration = Duration::from_secs(60);
const OBJECTS: &str = "org.freedesktop.DBus.ObjectManager";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

struct Keeper<'a> {
    address: Option<&'a str>,
    events: &'a Sender<Event>,
    connection: Connection,
    world: World,
    /// It counts only for this connection, and ends with it.
    searches_until: Option<Instant>,
    /// The address of the device that is about to be connected.
    begins: Option<String>,
    answer: Later<Option<String>>,
    asks: Option<Question>,
    failed: Option<BlueWhy>,
}

pub fn run(address: Option<&str>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    let signal = |more: &str| format!("type='signal',sender='{BLUEZ}',{more}");
    let mut rules = vec![
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{BLUEZ}'"),
        signal(&format!("interface='{OBJECTS}'")),
    ];
    // Others change all the time while music plays.
    for interface in [ADAPTER, DEVICE, BATTERY] {
        rules.push(signal(&format!("interface='{PROPERTIES}',arg0='{interface}'")));
    }
    plumora_base::always("the bus of the system, for Bluetooth", heard, || {
        tell(State::Bluetooth(Bluetooth::default()));
        let event = |message: Option<_>| message.map_or(Event::Ended, Event::Heard);
        let connection = plumora_bus::begin(builder(address), &rules, events, event)?;
        let (world, answer) = Default::default();
        let (searches_until, begins, asks, failed) = Default::default();
        Keeper { address, events, connection, world, searches_until, begins, answer, asks, failed }.follow(heard, tell);
        zbus::Result::Ok(())
    });
}

impl Keeper<'_> {
    /// Until the bus ends.
    fn follow(&mut self, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
        let mut before = Bluetooth::default();
        self.meet();
        let mut due = Some(Instant::now());
        loop {
            let next = due.into_iter().chain(self.searches_until).min();
            let event = match next {
                Some(next) => heard.recv_timeout(next.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Event::Heard(message)) => {
                    // What is no signal of this kind changes nothing.
                    let _ = self.hear(&message);
                }
                Ok(Event::Does(does)) => self.act(does),
                Ok(Event::Asks(question)) => self.asks = question.filter(|_| self.begins.is_some()),
                Ok(Event::Done(done)) => {
                    self.failed = done.err();
                    (self.begins, self.asks) = (None, None);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.searches_until.is_some_and(|until| until <= Instant::now()) {
                        self.search(false);
                    }
                    if due.is_some_and(|due| due > Instant::now()) {
                        continue;
                    }
                    due = None;
                    let now = self.told();
                    if now != before {
                        tell(State::Bluetooth(now.clone()));
                        before = now;
                    }
                    continue;
                }
            }
            due.get_or_insert_with(|| Instant::now() + TOGETHER);
        }
    }

    fn told(&self) -> Bluetooth {
        let (begins, asks, failed) = (self.begins.clone(), self.asks.clone(), self.failed);
        Bluetooth { searches: self.searches_until.is_some(), begins, asks, failed, ..self.world.told() }
    }

    /// BlueZ may be there. It is not started for this: who does not have it running wants it so.
    fn meet(&mut self) {
        (self.world, self.searches_until) = Default::default();
        let is_there = plumora_bus::ask(&self.connection, "NameHasOwner", &(BLUEZ,))
            .and_then(|answer| answer.body().deserialize::<bool>());
        if !is_there.unwrap_or(false) {
            return;
        }
        self.world.is_there = true;
        let all = self
            .call("/", OBJECTS, "GetManagedObjects")
            .and_then(|answer| answer.body().deserialize::<HashMap<OwnedObjectPath, Interfaces>>());
        match all {
            Ok(all) => all.into_iter().for_each(|(path, it)| self.world.come(path.as_str(), it)),
            Err(error) => complain!("plumora-daemon: BlueZ does not say what it has: {error}"),
        }
    }

    fn call(&self, path: &str, interface: &str, what: &str) -> zbus::Result<Message> {
        zbus::block_on(self.connection.call_method(Some(BLUEZ), path, Some(interface), what, &()))
    }

    fn hear(&mut self, message: &Message) -> Option<()> {
        let header = message.header();
        let body = message.body();
        match (header.interface()?.as_str(), header.member()?.as_str()) {
            (BUS, _) => self.meet(),
            (PROPERTIES, "PropertiesChanged") => {
                let (interface, values, gone) = body.deserialize::<(String, Values, Vec<String>)>().ok()?;
                self.world.change(header.path()?.as_str(), &interface, values, &gone);
                // Then BlueZ has ended the search as well.
                if self.world.told().is_on != Some(true) {
                    self.searches_until = None;
                }
            }
            (OBJECTS, "InterfacesAdded") => {
                let (path, interfaces) = body.deserialize::<(OwnedObjectPath, Interfaces)>().ok()?;
                self.world.come(path.as_str(), interfaces);
            }
            (OBJECTS, "InterfacesRemoved") => {
                let (path, interfaces) = body.deserialize::<(OwnedObjectPath, Vec<String>)>().ok()?;
                self.world.go(path.as_str(), &interfaces);
            }
            _ => {}
        }
        Some(())
    }

    fn act(&mut self, does: BluetoothAct) {
        if let BluetoothAct::Answer(answer) = does {
            // A number that is only shown has no answer, so that nothing but this ends it.
            if answer.is_none()
                && let Some((device, false)) = self.begins.as_ref().and_then(|id| self.world.device(id))
            {
                let _ = self.call(device, DEVICE, "CancelPairing");
            }
            self.asks = None;
            return self.answer.give(answer);
        }
        self.failed = None;
        let Some(adapter) = self.world.adapter().map(str::to_string) else { return };
        let device = |id: &str| self.world.device(id).map(|(path, is_known)| (path.to_string(), is_known));
        match does {
            BluetoothAct::Search(on) => self.search(on),
            BluetoothAct::Radio(on) => self.begin(Job::Radio(adapter, on)),
            BluetoothAct::Join(id) if self.begins.is_none() => {
                if let Some((device, is_known)) = device(&id) {
                    // Both at once go wrong with many radios.
                    self.search(false);
                    self.begins = Some(id);
                    self.answer = Later::default();
                    self.begin(Job::Join { device, is_known });
                }
            }
            BluetoothAct::Leave(id) => {
                if let Some((device, _)) = device(&id) {
                    self.begin(Job::Leave(device));
                }
            }
            BluetoothAct::Forget(id) => {
                if let Some((device, _)) = device(&id) {
                    self.begin(Job::Forget { adapter, device });
                }
            }
            BluetoothAct::Join(_) | BluetoothAct::Answer(_) => {}
        }
    }

    fn search(&mut self, on: bool) {
        if on == self.searches_until.is_some() {
            return;
        }
        let Some(adapter) = self.world.adapter() else { return };
        let done = self.call(adapter, ADAPTER, if on { "StartDiscovery" } else { "StopDiscovery" });
        self.searches_until = (on && done.is_ok()).then(|| Instant::now() + SEARCH);
        if let (true, Err(error)) = (on, done) {
            complain!("plumora-daemon: BlueZ does not search: {error}");
            self.failed = Some(BlueWhy::Other);
        }
    }

    fn begin(&self, job: Job) {
        let (address, events, answer) = (self.address.map(str::to_string), self.events.clone(), self.answer.clone());
        thread::spawn(move || {
            let done = work(address.as_deref(), &job, &events, &answer);
            // Another job may still be under way, and only that one says that it has ended.
            if matches!(job, Job::Join { .. }) || done.is_err() {
                // Without anybody there it does not matter any more.
                let _ = events.send(Event::Done(done));
            }
        });
    }
}
