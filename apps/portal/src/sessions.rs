//! What goes on for programs until they or somebody else end it: showing something to others, and letting them use the
//! computer. Both come as one, if a program wants both.

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use plumora_base::{clean, complain};
use plumora_bus::Later;
use plumora_link::{Began, CastAsked, CastDoes, CastTold, CastWanted, Remembered};
use zbus::message::Header;
use zbus::{Connection, OwnedObjectPath, Structure, Variant, fdo};

use crate::clipboard::Board;
use crate::common::{Answer, FAILED, GIVEN, LEFT, Values, option, put};
use crate::hands::Hands;
use crate::request::{Place, until};

/// Of what the portal keeps for the next time.
const VENDOR: &str = "Plumora";
const KIND: u32 = 1;
const SESSION: &str = "org.freedesktop.impl.portal.Session";

/// All clones are the same ones.
#[derive(Clone)]
pub struct Sessions {
    place: Place,
    all: Arc<Mutex<HashMap<OwnedObjectPath, One>>>,
}

struct One {
    /// The name that the portal had on the bus when it began this.
    portal: String,
    wanted: CastWanted,
    /// Until when somebody may allow it, in the numbers of the portal.
    lasts: u32,
    asked: Option<Arc<CastAsked>>,
    /// What was allowed, once it goes on.
    began: Option<Began>,
    /// Goes with it.
    hands: Option<Hands>,
    board: Option<Board>,
}

/// So that the portal can end it.
struct Session {
    all: Sessions,
    handle: OwnedObjectPath,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Session")]
impl Session {
    async fn close(&self, #[zbus(connection)] connection: &Connection) {
        self.all.end(&self.handle);
        // It is being used just now, and goes when this is over.
        let (connection, handle) = (connection.clone(), self.handle.clone());
        thread::spawn(move || zbus::block_on(connection.object_server().remove::<Self, _>(handle)));
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

impl Sessions {
    pub fn new(place: Place) -> Self {
        Self { place, all: Arc::default() }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<OwnedObjectPath, One>> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end(&self, handle: &OwnedObjectPath) {
        if let Some(asked) = self.lock().remove(handle).and_then(|one| one.asked) {
            asked.leave();
        }
    }

    /// When the portal itself has gone, nobody could end them any more.
    pub fn end_all(&self) {
        for asked in self.lock().drain().filter_map(|(_, one)| one.asked) {
            asked.leave();
        }
    }

    pub async fn create(
        &self,
        connection: &Connection,
        (handle, program): (OwnedObjectPath, &str),
        portal: String,
    ) -> Answer {
        let session = Session { all: self.clone(), handle: handle.clone() };
        if !connection.object_server().at(&handle, session).await.is_ok_and(|taken| taken.is_none()) {
            return (FAILED, Values::new());
        }
        let wanted = CastWanted { who: Some(clean(program)), ..CastWanted::default() };
        let id = handle.as_str().rsplit('/').next().unwrap_or_default().to_string();
        self.lock()
            .insert(handle, One { portal, wanted, lasts: 0, asked: None, began: None, hands: None, board: None });
        let mut values = Values::new();
        put(&mut values, "session_id", id);
        (GIVEN, values)
    }

    /// Before it begins, the portal says bit by bit what its program wants.
    pub fn want(&self, handle: &OwnedObjectPath, options: &Values, change: impl FnOnce(&mut CastWanted)) -> Answer {
        let mut all = self.lock();
        let Some(one) = all.get_mut(handle).filter(|one| one.asked.is_none()) else {
            return (FAILED, Values::new());
        };
        change(&mut one.wanted);
        if let Some(lasts) = option::<u32>(options, "persist_mode") {
            one.lasts = lasts;
            one.wanted.can_remember = lasts > 0;
        }
        if let Some(data) = options.get("restore_data") {
            one.wanted.remembered = remembered(data);
        }
        (GIVEN, Values::new())
    }

    /// Waits until somebody has allowed it. Then it goes on until it is ended.
    pub async fn start(
        &self,
        connection: &Connection,
        (handle, session): (&OwnedObjectPath, &OwnedObjectPath),
        more: impl FnOnce(&Began, &mut Values),
    ) -> Answer {
        let begin = || {
            let mut all = self.lock();
            let one = all.get_mut(session).filter(|one| one.asked.is_none()).ok_or("there is no such session")?;
            let asked = CastAsked::new(&(self.place)()?, one.wanted.clone()).map_err(|error| error.to_string())?;
            let hears = asked.hears().map_err(|error| error.to_string())?;
            let asked = Arc::new(asked);
            one.asked = Some(Arc::clone(&asked));
            Ok::<_, String>((asked, hears, one.lasts))
        };
        let (asked, mut hears, lasts) = match begin() {
            Ok(begun) => begun,
            Err(error) => {
                complain!("plumora-portal: a program cannot show anything: {error}");
                return (FAILED, Values::new());
            }
        };
        let answer = Later::default();
        let (says, all, bus, at) = (answer.clone(), self.clone(), connection.clone(), session.clone());
        thread::spawn(move || {
            let mut has_begun = false;
            loop {
                match hears.hear() {
                    Ok(CastTold::Began(began)) => {
                        has_begun = true;
                        says.give(Ok(began));
                    }
                    Ok(CastTold::Size { .. }) => {}
                    last => {
                        if !has_begun {
                            says.give(Err(last));
                        } else {
                            all.closed(&bus, &at);
                        }
                        return;
                    }
                }
            }
        });
        match until(connection, handle, &answer, move || asked.leave()).await {
            Ok(mut began) => {
                let mut all = self.lock();
                let mut one = all.get_mut(session);
                if let Some(one) = one.as_mut().filter(|_| began.uses.clipboard) {
                    let board = Board::new(connection, session, &one.portal);
                    one.board =
                        board.map_err(|why| complain!("plumora-portal: a program gets no clipboard: {why}")).ok();
                }
                began.uses.clipboard = one.as_ref().is_some_and(|one| one.board.is_some());
                let values = given(&began, lasts, more);
                if let Some(one) = one {
                    one.began = Some(began);
                }
                (GIVEN, values)
            }
            Err(last) => {
                // The program may ask once more in the same session.
                if let Some(one) = self.lock().get_mut(session) {
                    one.asked = None;
                }
                match last {
                    Ok(CastTold::Failed(why)) => {
                        complain!("plumora-portal: a program cannot show anything: {why}");
                        (FAILED, Values::new())
                    }
                    Ok(_) => (LEFT, Values::new()),
                    Err(error) => {
                        complain!("plumora-portal: a program cannot show anything: {error}");
                        (FAILED, Values::new())
                    }
                }
            }
        }
    }

    /// Somebody has ended it on the bar, or what was shown has gone.
    fn closed(&self, connection: &Connection, handle: &OwnedObjectPath) {
        if self.lock().remove(handle).is_none() {
            // The portal has ended it, and knows that.
            return;
        }
        zbus::block_on(async {
            let _ = connection.emit_signal(None::<&str>, handle, SESSION, "Closed", &()).await;
            let _ = connection.object_server().remove::<Session, _>(handle).await;
        });
    }

    /// What somebody does from far away. It is asked for often, so only the name from the beginning is looked at.
    pub fn does(&self, header: &Header<'_>, session: &OwnedObjectPath, does: &CastDoes) -> fdo::Result<()> {
        let asked = self.used(header, session)?;
        asked.does(does).map_err(|error| fdo::Error::Failed(error.to_string()))
    }

    /// A way for the program to do that without the bus.
    pub fn hands(&self, header: &Header<'_>, session: &OwnedObjectPath) -> fdo::Result<OwnedFd> {
        let failed = |why: &str| fdo::Error::Failed(why.into());
        let asked = self.used(header, session)?;
        let mut all = self.lock();
        let one = all.get_mut(session).ok_or_else(|| failed("it has ended"))?;
        let began = one.began.clone().filter(|began| began.uses.any());
        let began = began.ok_or_else(|| failed("it may not use the computer"))?;
        if one.hands.is_some() {
            return Err(failed("it has that already"));
        }
        let (hands, other) = Hands::new(asked, began).map_err(|error| failed(&error.to_string()))?;
        one.hands = Some(hands);
        Ok(other)
    }

    /// Does something with what is copied, if that was allowed.
    pub fn board<T>(
        &self,
        header: &Header<'_>,
        session: &OwnedObjectPath,
        does: impl FnOnce(&Board) -> T,
    ) -> fdo::Result<T> {
        self.used(header, session)?;
        let all = self.lock();
        let board = all.get(session).and_then(|one| one.board.as_ref());
        Ok(does(board.ok_or_else(|| fdo::Error::AccessDenied("it may not use the clipboard".into()))?))
    }

    /// The one that goes on, for the portal that has begun it.
    fn used(&self, header: &Header<'_>, session: &OwnedObjectPath) -> fdo::Result<Arc<CastAsked>> {
        let all = self.lock();
        let is = |one: &&One| header.sender().is_some_and(|sender| sender.as_str() == one.portal);
        let one = all.get(session).filter(is);
        let one = one.ok_or_else(|| fdo::Error::AccessDenied("there is no such session".into()))?;
        one.asked.clone().ok_or_else(|| fdo::Error::Failed("it has not begun".into()))
    }
}

fn given(began: &Began, lasts: u32, more: impl FnOnce(&Began, &mut Values)) -> Values {
    let mut values = Values::new();
    let streams = began.streams.iter().map(|stream| {
        let size = |size: u32| i32::try_from(size).unwrap_or(i32::MAX);
        let mut about: HashMap<&str, Variant> = HashMap::from([
            ("size", Variant::from((size(stream.size.0), size(stream.size.1)))),
            ("source_type", Variant::from(if stream.place.is_some() { 1_u32 } else { 2 })),
            ("id", Variant::from(stream.number.to_string())),
            ("mapping_id", Variant::from(stream.number.to_string())),
        ]);
        if let Some(place) = stream.place {
            about.insert("position", Variant::from(place));
        }
        (stream.number, about)
    });
    put(&mut values, "streams", streams.collect::<Vec<_>>());
    let data = began.remembers.as_ref().and_then(|all| serde_json::to_string(all).ok());
    put(&mut values, "persist_mode", if data.is_some() { lasts } else { 0 });
    if let Some(data) = data {
        put(&mut values, "restore_data", (VENDOR, KIND, Variant::from(data)));
    }
    more(began, &mut values);
    values
}

/// What this has given before. Anything else is of another desktop, and says nothing here.
fn remembered(data: &Variant<'_>) -> Option<Remembered> {
    let data = <&Structure>::try_from(data).ok()?;
    let [vendor, kind, data] = data.fields() else { return None };
    let is_own = <&str>::try_from(vendor).ok()? == VENDOR && u32::try_from(kind).ok()? == KIND;
    // It can be within another one, as the type says it.
    let data = match data {
        Variant::Variant(inner) => &**inner,
        other => other,
    };
    serde_json::from_str(<&str>::try_from(data).ok().filter(|_| is_own)?).ok()
}

#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
