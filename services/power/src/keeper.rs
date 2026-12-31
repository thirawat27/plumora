//! Asks for everything again whenever something has changed.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_bus::BUS;
use plumora_link::{Light, Power, PowerAct, State};
use zbus::{Connection, Message, connection};

use crate::battery::{self, UPOWER};
use crate::plans::{self, Plans};
use crate::{battery::Batteries, keys};

/// One change comes as several signals.
const TOGETHER: Duration = Duration::from_millis(200);

pub enum Event {
    Heard(Message),
    /// The bus has ended.
    Ended,
    Does(PowerAct),
}

struct Keeper {
    connection: Connection,
    /// Of UPower and of those who know the plans: whether one may ask it. Asking one that has just ended would start it
    /// again, and if it always ends, for ever.
    is_there: [bool; NAMES.len()],
    /// Where the light of the keys is.
    keys: Option<(String, Light)>,
    plans: Option<Plans>,
}

const NAMES: [&str; 3] = [UPOWER, plans::NAMES[0].name, plans::NAMES[1].name];

pub fn run(address: Option<&str>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    let mut rules = Vec::new();
    for name in NAMES {
        rules.push(format!("type='signal',sender='{name}'"));
        rules.push(format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{name}'"));
    }
    plumora_base::always("the bus of the system", heard, || {
        tell(State::Power(Power::default()));
        let builder = address.map_or_else(connection::Builder::system, connection::Builder::address);
        let event = |message: Option<_>| message.map_or(Event::Ended, Event::Heard);
        let connection = plumora_bus::begin(builder, &rules, events, event)?;
        Keeper { connection, is_there: [true; NAMES.len()], keys: None, plans: None }.follow(heard, tell);
        zbus::Result::Ok(())
    });
}

impl Keeper {
    /// Until the bus ends.
    fn follow(&mut self, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
        let mut due = Some(Instant::now());
        loop {
            let event = match due {
                Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Event::Heard(message)) => {
                    self.hear(&message);
                    due.get_or_insert_with(|| Instant::now() + TOGETHER);
                }
                Ok(Event::Does(does)) => self.act(does),
                Err(RecvTimeoutError::Timeout) => {
                    due = None;
                    tell(State::Power(self.look()));
                }
            }
        }
    }

    fn hear(&mut self, message: &Message) {
        let header = message.header();
        if header.sender().is_none_or(|sender| sender.as_str() != BUS) {
            return;
        }
        let Ok((name, _, owner)) = message.body().deserialize::<(String, String, String)>() else { return };
        for (known, is_there) in NAMES.iter().zip(&mut self.is_there) {
            if *known == name {
                *is_there = !owner.is_empty();
            }
        }
    }

    fn look(&mut self) -> Power {
        let connection = &self.connection;
        let batteries = if self.is_there[0] { battery::ask(connection).ok() } else { None };
        // One that does not answer to the first question would let the others wait as long.
        self.keys = batteries.as_ref().and_then(|_| keys::ask(connection));
        self.plans = plans::NAMES
            .into_iter()
            .zip(&self.is_there[1..])
            .find_map(|(names, is_there)| if *is_there { plans::ask(connection, names) } else { None });
        let Batteries { battery, things } = batteries.unwrap_or_default();
        Power {
            battery,
            things,
            keys: self.keys.as_ref().map(|(_, light)| *light),
            plan: self.plans.as_ref().and_then(|plans| plans.now),
            plans: self.plans.as_ref().map(|plans| plans.all.clone()).unwrap_or_default(),
        }
    }

    fn act(&self, does: PowerAct) {
        let done = match does {
            PowerAct::Keys(now) => {
                self.keys.as_ref().map(|(path, light)| keys::set(&self.connection, path, now.min(light.most)))
            }
            PowerAct::Plan(plan) => self.plans.as_ref().map(|plans| plans::set(&self.connection, plans, plan)),
        };
        // Whoever does not have it does not show it either.
        if let Some(Err(error)) = done {
            complain!("plumora-daemon: {does:?} is not possible: {error}");
        }
    }
}
