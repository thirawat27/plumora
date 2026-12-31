//! Follows the programs that play something, and asks again for everything about one that says that something is new.

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};

use plumora_base::complain;
use plumora_bus::{BUS, ask, begin, refusal};
use plumora_link::{Music, MusicAct};
use zbus::{Connection, Message, ObjectPath, connection};

use crate::choice::Players;
use crate::read::{self, Said, Values};

/// The names of all begin like this.
const NAMES: &str = "org.mpris.MediaPlayer2";
const PLACE: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// This one only repeats what the others say.
const ECHO: &str = "org.mpris.MediaPlayer2.playerctld";
/// Nobody has so many. The rest is not followed.
const MOST: usize = 32;

/// One change comes as several signals.
const TOGETHER: Duration = Duration::from_millis(100);
/// Some say first that there is something new, and only then how far it is.
const AFTER: Duration = Duration::from_secs(1);

pub enum Event {
    Heard(Message),
    /// The bus has ended.
    Ended,
    Does(MusicAct),
}

struct Keeper {
    connection: Connection,
    /// The names, each with its connection.
    names: Vec<(String, String)>,
    players: Players,
    /// Who has said something since the last look.
    new: BTreeSet<String>,
    /// The same, for the look after that.
    later: BTreeSet<String>,
}

pub fn run(address: Option<&str>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(Option<Music>)) {
    let rules = [
        format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0namespace='{NAMES}'"),
        format!("type='signal',path='{PLACE}',interface='{PROPERTIES}',member='PropertiesChanged'"),
        format!("type='signal',path='{PLACE}',interface='{PLAYER}',member='Seeked'"),
    ];
    plumora_base::always("the players", heard, || {
        tell(None);
        let builder = address.map_or_else(connection::Builder::session, connection::Builder::address);
        let event = |message: Option<_>| message.map_or(Event::Ended, Event::Heard);
        let connection = begin(builder, &rules, events, event)?;
        let (names, players) = (Vec::new(), Players::default());
        let mut keeper = Keeper { connection, names, players, new: BTreeSet::new(), later: BTreeSet::new() };
        keeper.look_around()?;
        keeper.follow(heard, tell);
        zbus::Result::Ok(())
    });
}

impl Keeper {
    /// Those that were there before.
    fn look_around(&mut self) -> zbus::Result<()> {
        let names: Vec<String> = ask(&self.connection, "ListNames", &())?.body().deserialize()?;
        for name in names {
            // One that has gone meanwhile has no owner.
            if let Ok(answer) = is_player(&name).then(|| ask(&self.connection, "GetNameOwner", &(&name,))).transpose()
                && let Some(owner) = answer.and_then(|answer| answer.body().deserialize::<String>().ok())
            {
                self.name(&name, &owner);
            }
        }
        Ok(())
    }

    /// Until the bus ends.
    fn follow(&mut self, heard: &Receiver<Event>, tell: &dyn Fn(Option<Music>)) {
        let mut due = Some(Instant::now());
        loop {
            let event = match due {
                Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Event::Heard(message)) => {
                    if self.hear(&message) {
                        due = soon(due);
                    }
                }
                Ok(Event::Does(does)) => {
                    self.act(does);
                    due = soon(due);
                }
                Err(RecvTimeoutError::Timeout) => {
                    due = self.look();
                    tell(self.players.chosen().map(|(_, said)| said.music.clone()));
                }
            }
        }
    }

    /// Whether there is something new.
    fn hear(&mut self, message: &Message) -> bool {
        let header = message.header();
        let Some(sender) = header.sender().map(|sender| sender.as_str()) else { return false };
        if sender != BUS {
            // The settings of others are not those of a player.
            return self.names.iter().any(|(_, owner)| owner == sender) && {
                self.new.insert(sender.to_string());
                true
            };
        }
        let Ok((name, _, owner)) = message.body().deserialize::<(String, String, String)>() else { return false };
        is_player(&name) && {
            self.name(&name, &owner);
            true
        }
    }

    /// The name belongs to this connection now, or to none.
    fn name(&mut self, name: &str, owner: &str) {
        if let Some(at) = self.names.iter().position(|(known, _)| known == name) {
            let (_, before) = self.names.remove(at);
            if !self.names.iter().any(|(_, owner)| *owner == before) {
                self.forget(&before);
            }
        }
        if !owner.is_empty() && self.names.len() < MOST {
            self.names.push((name.to_string(), owner.to_string()));
            self.new.insert(owner.to_string());
        }
    }

    fn forget(&mut self, owner: &str) {
        self.players.remove(owner);
        self.new.remove(owner);
        self.later.remove(owner);
    }

    /// Asks those who have said something, and says when to come again.
    fn look(&mut self) -> Option<Instant> {
        let new = std::mem::take(&mut self.new);
        let asked = if new.is_empty() { std::mem::take(&mut self.later) } else { new.clone() };
        self.later.extend(new);
        for owner in asked {
            match self.ask(&owner) {
                Some(said) => self.players.set(&owner, said),
                // It comes back when it says something again. Until then nobody waits for it.
                None => self.forget(&owner),
            }
        }
        (!self.later.is_empty()).then(|| Instant::now() + AFTER)
    }

    fn ask(&self, owner: &str) -> Option<Said> {
        let all = |about: &str| {
            let about = (about,);
            zbus::block_on(self.connection.call_method(Some(owner), PLACE, Some(PROPERTIES), "GetAll", &about)).ok()
        };
        // The one with what is played comes first: without it the other one does not matter.
        let (player, own) = (all(PLAYER)?, all(NAMES));
        let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64);
        let (player, own) = (player.body(), own.as_ref().map(Message::body));
        let own = own.as_ref().and_then(|own| own.deserialize::<Values<'_>>().ok()).unwrap_or_default();
        Some(read::read(&own, &player.deserialize::<Values<'_>>().ok()?, time))
    }

    fn act(&mut self, does: MusicAct) {
        let Some((owner, said)) = self.players.chosen() else { return };
        // Not all of them say what has come of it.
        self.new.insert(owner.to_string());
        let done = match does {
            MusicAct::Play => self.say(owner, "PlayPause", &()),
            MusicAct::Pause => self.say(owner, "Pause", &()),
            MusicAct::Back => self.say(owner, "Previous", &()),
            MusicAct::Next => self.say(owner, "Next", &()),
            MusicAct::Seek(at) => {
                let Ok(track) = ObjectPath::try_from(said.track.as_str()) else { return };
                let at = said.music.place.map_or(0, |place| at.min(place.long));
                self.say(owner, "SetPosition", &(track, at as i64 * 1000))
            }
        };
        if let Err(error) = done {
            let (name, _) = refusal(&error).unwrap_or_else(|| ("no answer".into(), String::new()));
            complain!("plumora-daemon: {does:?} was not possible: {name}");
        }
    }

    fn say<B: serde::Serialize + zbus::DynamicType>(&self, owner: &str, what: &str, about: &B) -> zbus::Result<()> {
        zbus::block_on(self.connection.call_method(Some(owner), PLACE, Some(PLAYER), what, about)).map(|_| ())
    }
}

fn soon(due: Option<Instant>) -> Option<Instant> {
    let soon = Instant::now() + TOGETHER;
    Some(due.map_or(soon, |due| due.min(soon)))
}

fn is_player(name: &str) -> bool {
    name != ECHO && name.strip_prefix(NAMES).is_some_and(|rest| rest.len() > 1 && rest.starts_with('.'))
}
