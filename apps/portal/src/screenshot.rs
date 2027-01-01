//! Pictures of the screen and colors for programs. `plumora-shot` says who asks, and gives nothing without a yes.

use std::collections::HashMap;
use std::sync::mpsc::channel;

use plumora_base::{address_of, clean, complain};
use plumora_bus::BUS;
use plumora_link::{ShotDone, ShotTo, ShotWanted, ShotWhat};
use zbus::message::Header;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, connection, fdo};

use crate::request::{Place, ask};

const NAME: &str = "org.freedesktop.impl.portal.desktop.plumora";
const PLACE: &str = "/org/freedesktop/portal/desktop";
/// The only one that may ask. It knows which program it is, and anybody else could say a wrong one.
const PORTAL: &str = "org.freedesktop.portal.Desktop";

type Values = HashMap<String, OwnedVariant>;
/// A number, and what comes with it.
type Answer = (u32, Values);

const GIVEN: u32 = 0;
const LEFT: u32 = 1;
const FAILED: u32 = 2;

struct Screenshot(Place);

#[zbus::interface(name = "org.freedesktop.impl.portal.Screenshot")]
impl Screenshot {
    async fn screenshot(
        &self,
        handle: OwnedObjectPath,
        program: &str,
        _window: &str,
        options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        let chooses = options.get("interactive").and_then(|is| bool::try_from(&**is).ok()).unwrap_or(false);
        let what = if chooses { ShotWhat::Choose } else { ShotWhat::Screen };
        Ok(answer(ask(connection, &handle, &self.0, wanted(program, what)).await))
    }

    async fn pick_color(
        &self,
        handle: OwnedObjectPath,
        program: &str,
        _window: &str,
        _options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        Ok(answer(ask(connection, &handle, &self.0, wanted(program, ShotWhat::Color)).await))
    }

    /// From 2 on the portal would ask by itself, and only once for each program.
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

async fn is_from_portal(header: &Header<'_>, connection: &Connection) -> fdo::Result<()> {
    let refused = || fdo::Error::AccessDenied("only the portal may ask".into());
    let place = "/org/freedesktop/DBus";
    let owner = connection.call_method(Some(BUS), place, Some(BUS), "GetNameOwner", &(PORTAL,)).await;
    let owner: String = owner.map_err(|_| refused())?.body().deserialize()?;
    let is = header.sender().is_some_and(|sender| sender.as_str() == owner);
    if is { Ok(()) } else { Err(refused()) }
}

/// The portal does not know the names of all programs that are not in a container. Then the name is empty.
fn wanted(program: &str, what: ShotWhat) -> ShotWanted {
    ShotWanted { what, to: ShotTo::Asker, who: Some(clean(program)), ..ShotWanted::default() }
}

fn answer(done: Result<ShotDone, String>) -> Answer {
    let given = |name: &str, value: OwnedVariant| (GIVEN, HashMap::from([(name.to_string(), value)]));
    match done {
        Ok(ShotDone::Saved(file)) => given("uri", zbus::Str::from(address_of(&file)).into()),
        Ok(ShotDone::Color([red, green, blue])) => {
            let part = |part: u8| f64::from(part) / 255.0;
            let color = Variant::from((part(red), part(green), part(blue)));
            // Numbers have nothing that could go wrong.
            color.try_into().map_or_else(|_| (FAILED, Values::new()), |color| given("color", color))
        }
        Ok(ShotDone::Left | ShotDone::Copied) => (LEFT, Values::new()),
        Err(error) => {
            complain!("plumora-portal: no picture for a program: {error}");
            (FAILED, Values::new())
        }
    }
}

/// Until the bus has gone. `address` is another bus, for tests.
pub fn live(address: Option<&str>, place: Place) -> zbus::Result<()> {
    let builder = match address {
        Some(address) => connection::Builder::address(address),
        None => connection::Builder::session(),
    };
    let (sender, signals) = channel();
    let builder = builder.name(NAME).serve_at(PLACE, Screenshot(place));
    let connection = plumora_bus::begin(builder, &[], &sender, |signal| signal)?;
    // Nothing comes but the end.
    while let Ok(Some(_)) = signals.recv() {}
    plumora_bus::end(connection);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    use plumora_bus::Trial;
    use plumora_link::{Asker, SessionAct, ShotDone, ShotTo, ShotWanted, ShotWhat, hear_session};
    use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, connection};

    use super::{Answer, FAILED, GIVEN, LEFT, NAME, PLACE, PORTAL, live};

    const HANDLE: &str = "/org/freedesktop/portal/desktop/request/1_1/a";

    struct Trying {
        bus: Trial,
        session: UnixListener,
        place: PathBuf,
    }

    impl Trying {
        fn new(name: &str) -> Self {
            let place = std::env::temp_dir().join(format!("plumora-portal-{}-{name}", std::process::id()));
            let (bus, session) = (Trial::new(), UnixListener::bind(&place).unwrap());
            let (address, there) = (bus.address.clone(), place.clone());
            thread::spawn(move || live(Some(&address), Arc::new(move || Ok(there.clone()))));
            Self { bus, session, place }
        }

        fn connect(&self, name: Option<&str>) -> Connection {
            let builder = connection::Builder::address(self.bus.address.as_str());
            let builder = name.into_iter().fold(builder, connection::Builder::name);
            let connection = zbus::block_on(builder.build()).unwrap();
            for _ in 0..200 {
                let is_there = plumora_bus::ask(&connection, "NameHasOwner", &(NAME,)).unwrap();
                if is_there.body().deserialize::<bool>().unwrap() {
                    return connection;
                }
                thread::sleep(Duration::from_millis(20));
            }
            panic!("the portal does not come");
        }

        fn hear(&self) -> (ShotWanted, Asker) {
            match hear_session(self.session.accept().unwrap().0).unwrap() {
                (SessionAct::Shot(wanted), asker) => (wanted, asker),
                (other, _) => panic!("{other:?}"),
            }
        }
    }

    impl Drop for Trying {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.place);
        }
    }

    fn ask(connection: &Connection, what: &str, program: &str, interactive: bool) -> zbus::Result<Answer> {
        let handle = OwnedObjectPath::try_from(HANDLE).unwrap();
        let options = HashMap::from([("interactive", Variant::from(interactive))]);
        let interface = Some("org.freedesktop.impl.portal.Screenshot");
        let about = (handle, program, "", options);
        zbus::block_on(connection.call_method(Some(NAME), PLACE, interface, what, &about))?.body().deserialize()
    }

    #[test]
    fn a_program_gets_what_somebody_gives() {
        let trying = Trying::new("gives");
        let portal = trying.connect(Some(PORTAL));
        let asks = |what: &'static str, interactive: bool| {
            let portal = portal.clone();
            thread::spawn(move || ask(&portal, what, "org.example.Paint", interactive).unwrap())
        };
        let wanted = |what: ShotWhat| ShotWanted {
            what,
            to: ShotTo::Asker,
            who: Some("org.example.Paint".into()),
            ..ShotWanted::default()
        };
        let all = [
            ("Screenshot", false, ShotWhat::Screen, Ok(ShotDone::Saved("/run/a b.png".into())), GIVEN),
            ("Screenshot", true, ShotWhat::Choose, Ok(ShotDone::Left), LEFT),
            ("PickColor", false, ShotWhat::Color, Ok(ShotDone::Color([255, 0, 51])), GIVEN),
            ("PickColor", false, ShotWhat::Color, Err("the screens are locked".to_string()), FAILED),
        ];
        let mut given = Vec::new();
        for (what, interactive, means, done, number) in all {
            let answer = asks(what, interactive);
            let (heard, asker) = trying.hear();
            assert_eq!(heard, wanted(means));
            asker.answer(done).unwrap();
            let (said, values) = answer.join().unwrap();
            assert_eq!(said, number);
            given.push(values);
        }
        let mut take = |at: usize, name: &str| -> OwnedVariant { given[at].remove(name).unwrap() };
        assert_eq!(String::try_from(take(0, "uri")).unwrap(), "file:///run/a%20b.png");
        assert_eq!(<(f64, f64, f64)>::try_from(take(2, "color")).unwrap(), (1.0, 0.0, 0.2));
        assert!(given.iter().all(HashMap::is_empty));
    }

    #[test]
    fn the_portal_can_take_its_question_back() {
        let trying = Trying::new("back");
        let portal = trying.connect(Some(PORTAL));
        let asks = {
            let portal = portal.clone();
            thread::spawn(move || ask(&portal, "Screenshot", "", false).unwrap())
        };
        let (_, asker) = trying.hear();
        let close = || {
            let interface = Some("org.freedesktop.impl.portal.Request");
            zbus::block_on(portal.call_method(Some(NAME), HANDLE, interface, "Close", &())).map(drop)
        };
        close().unwrap();
        asker.leaving().unwrap()();
        assert_ne!(asks.join().unwrap().0, GIVEN);
        assert!(close().is_err());
    }

    #[test]
    fn nobody_else_may_ask() {
        let trying = Trying::new("else");
        let other = trying.connect(None);
        assert!(ask(&other, "Screenshot", "org.example.Paint", false).is_err());
        let _portal = trying.connect(Some(PORTAL));
        assert!(ask(&other, "PickColor", "org.example.Paint", false).is_err());
        trying.session.set_nonblocking(true).unwrap();
        assert!(trying.session.accept().is_err(), "the session was asked");
    }
}
