use std::collections::HashMap;
use std::thread;

use plumora_link::{Asker, SessionAct, ShotDone, ShotTo, ShotWanted, ShotWhat};
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::bus::NAME;
use crate::common::{Answer, FAILED, GIVEN, LEFT, PLACE, PORTAL};
use crate::trying::Trying;

const HANDLE: &str = "/org/freedesktop/portal/desktop/request/1_1/a";

fn hear(trying: &Trying) -> (ShotWanted, Asker) {
    match trying.hear() {
        (SessionAct::Shot(wanted), asker) => (wanted, asker),
        (other, _) => panic!("{other:?}"),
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
        let (heard, asker) = hear(&trying);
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
    let (_, asker) = hear(&trying);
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
