use std::collections::HashMap;
use std::io::ErrorKind;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use plumora_link::{Began, CastDoes, CastSays, CastSource, CastTold, CastWanted, Remembered, SessionAct, Stream, Uses};
use zbus::wire::OwnedFd;
use zbus::{Connection, DynamicType, MessageStream, OwnedObjectPath, Variant};

use crate::bus::NAME;
use crate::common::{Answer, FAILED, GIVEN, LEFT, PLACE, PORTAL, Values, option};
use crate::hands::tests::Distant;
use crate::trying::Trying;

const REQUEST: &str = "/org/freedesktop/portal/desktop/request/1_1/a";
const SESSION: &str = "/org/freedesktop/portal/desktop/session/1_1/b";
const CAST: &str = "org.freedesktop.impl.portal.ScreenCast";
const REMOTE: &str = "org.freedesktop.impl.portal.RemoteDesktop";
const WHO: &str = "org.example.Calls";

type Options<'a> = HashMap<&'a str, Variant<'a>>;

fn path(path: &str) -> OwnedObjectPath {
    path.try_into().unwrap()
}

fn call<B: serde::Serialize + DynamicType>(
    bus: &Connection,
    (at, on, what): (&str, &str, &str),
    about: &B,
) -> zbus::Result<zbus::Message> {
    zbus::block_on(bus.call_method(Some(NAME), at, Some(on), what, about))
}

fn create(bus: &Connection, on: &str) -> zbus::Result<Answer> {
    let about = (path(REQUEST), path(SESSION), WHO, Options::new());
    call(bus, (PLACE, on, "CreateSession"), &about)?.body().deserialize()
}

fn select(bus: &Connection, on: &str, what: &str, options: Options<'_>) -> u32 {
    let about = (path(REQUEST), path(SESSION), WHO, options);
    call(bus, (PLACE, on, what), &about).unwrap().body().deserialize::<Answer>().unwrap().0
}

fn start(bus: &Connection, on: &'static str) -> JoinHandle<Answer> {
    let bus = bus.clone();
    thread::spawn(move || {
        let about = (path(REQUEST), path(SESSION), WHO, "", Options::new());
        call(&bus, (PLACE, on, "Start"), &about).unwrap().body().deserialize().unwrap()
    })
}

/// What the session is asked for, and the other side of it.
fn hear(trying: &Trying) -> (CastWanted, CastSays) {
    match trying.hear() {
        (SessionAct::Cast(wanted), asker) => (wanted, CastSays::new(asker.give().unwrap()).unwrap()),
        (other, _) => panic!("{other:?}"),
    }
}

fn began(uses: Uses, remembers: Option<Remembered>) -> CastTold {
    let streams = vec![Stream { number: 42, size: (1366, 768), place: Some((-1366, 0)) }];
    CastTold::Began(Began { streams, uses, remembers, keys: "xkb_keymap {};".into() })
}

/// Waits for what somebody has done, and for its end, which is nothing.
fn does(says: &mut CastSays, count: usize) -> Option<Vec<CastDoes>> {
    let (mut all, end) = (Vec::new(), Instant::now() + Duration::from_secs(10));
    while all.len() < count {
        assert!(Instant::now() < end, "only {all:?}");
        match says.done() {
            Ok(done) => all.extend(done),
            Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(5)),
            Err(_) => return None,
        }
    }
    Some(all)
}

#[test]
fn a_program_shows_what_somebody_allows() {
    let trying = Trying::new("shows");
    let portal = trying.connect(Some(PORTAL));
    assert_eq!(create(&portal, CAST).unwrap().0, GIVEN);
    let options = HashMap::from([
        ("types", Variant::from(3_u32)),
        ("multiple", Variant::from(true)),
        ("cursor_mode", Variant::from(2_u32)),
        ("persist_mode", Variant::from(2_u32)),
    ]);
    assert_eq!(select(&portal, CAST, "SelectSources", options), GIVEN);
    let answer = start(&portal, CAST);
    let (wanted, says) = hear(&trying);
    let all = CastWanted {
        who: Some(WHO.into()),
        screens: true,
        windows: true,
        many: true,
        pointer: true,
        can_remember: true,
        ..CastWanted::default()
    };
    assert_eq!(wanted, all);
    let remembers = Remembered { all: vec![CastSource::Screen("DP-1".into())], uses: Uses::default() };
    says.say(&began(Uses::default(), Some(remembers.clone()))).unwrap();
    let (given, values) = answer.join().unwrap();
    assert_eq!((given, option(&values, "persist_mode")), (GIVEN, Some(2_u32)));
    let streams: Vec<(u32, Values)> = values["streams"].try_clone().unwrap().try_into().unwrap();
    assert_eq!(streams[0].0, 42);
    let pair = |name: &str| <(i32, i32)>::try_from(streams[0].1[name].try_clone().unwrap()).unwrap();
    assert_eq!((pair("size"), pair("position")), ((1366, 768), (-1366, 0)));

    // It ends on the bar, and the portal hears it.
    plumora_bus::ask(&portal, "AddMatch", &("type='signal',member='Closed'",)).unwrap();
    let mut signals = MessageStream::from(&portal);
    says.say(&CastTold::Left).unwrap();
    drop(says);
    let is_closed = async {
        while let Some(Ok(message)) = signals.next().await {
            if message.header().member().is_some_and(|name| name.as_str() == "Closed") {
                return message.header().path().is_some_and(|at| at.as_str() == SESSION);
            }
        }
        false
    };
    assert!(zbus::block_on(is_closed));

    // What was allowed comes back the next time.
    for _ in 0..200 {
        if create(&portal, CAST).unwrap().0 == GIVEN {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let options = HashMap::from([("restore_data", Variant::from(values["restore_data"].try_clone().unwrap()))]);
    assert_eq!(select(&portal, CAST, "SelectSources", options), GIVEN);
    let answer = start(&portal, CAST);
    let (wanted, says) = hear(&trying);
    assert_eq!((wanted.remembered, wanted.windows), (Some(remembers), false));
    says.say(&CastTold::Left).unwrap();
    assert_eq!(answer.join().unwrap().0, LEFT);
}

#[test]
fn somebody_far_away_uses_it_until_the_portal_ends_it() {
    let trying = Trying::new("uses");
    let portal = trying.connect(Some(PORTAL));
    create(&portal, REMOTE).unwrap();
    assert_eq!(select(&portal, REMOTE, "SelectDevices", HashMap::from([("types", Variant::from(7_u32))])), GIVEN);
    assert_eq!(select(&portal, CAST, "SelectSources", HashMap::from([("types", Variant::from(1_u32))])), GIVEN);
    let answer = start(&portal, REMOTE);
    let (wanted, mut says) = hear(&trying);
    let all = Uses { keys: true, pointer: true, clipboard: false };
    assert_eq!((wanted.uses, wanted.screens, wanted.windows), (all, true, false));
    // Before somebody has allowed it, nothing comes through that could do it.
    says.say(&began(all, None)).unwrap();
    let (_, values) = answer.join().unwrap();
    assert_eq!((option(&values, "devices"), option(&values, "persist_mode")), (Some(3_u32), Some(0_u32)));

    let notify = |what: &str, state: u32| {
        call(&portal, (PLACE, REMOTE, what), &(path(SESSION), Options::new(), 30_i32, state)).map(drop)
    };
    let mut expected = vec![CastDoes::MoveTo { stream: 42, x: 10.5, y: 20.0 }];
    let about = (path(SESSION), Options::new(), 42_u32, 10.5, 20.0);
    call(&portal, (PLACE, REMOTE, "NotifyPointerMotionAbsolute"), &about).unwrap();
    for _ in 0..50 {
        for is_down in [true, false] {
            notify("NotifyKeyboardKeycode", u32::from(is_down)).unwrap();
            expected.push(CastDoes::Key { key: 30, is_down });
        }
    }
    notify("NotifyKeyboardKeysym", 1).unwrap();
    notify("NotifyPointerButton", 0).unwrap();
    expected.extend([CastDoes::Sign { sign: 30, is_down: true }, CastDoes::Button { button: 30, is_down: false }]);
    assert_eq!(does(&mut says, expected.len()).unwrap(), expected);

    call(&portal, (SESSION, "org.freedesktop.impl.portal.Session", "Close"), &()).unwrap();
    assert_eq!(does(&mut says, 1), None);
    assert!(notify("NotifyKeyboardKeycode", 1).is_err());
}

#[test]
fn a_program_far_away_needs_no_bus() {
    let trying = Trying::new("hands");
    let portal = trying.connect(Some(PORTAL));
    create(&portal, REMOTE).unwrap();
    select(&portal, CAST, "SelectSources", HashMap::from([("types", Variant::from(1_u32))]));
    let hands = |bus: &Connection| -> zbus::Result<OwnedFd> {
        let about = (path(SESSION), WHO, Options::new());
        call(bus, (PLACE, REMOTE, "ConnectToEIS"), &about)?.body().deserialize()
    };
    assert!(hands(&portal).is_err(), "nobody has allowed it");
    let answer = start(&portal, REMOTE);
    let (_, mut says) = hear(&trying);
    says.say(&began(Uses { keys: true, pointer: true, clipboard: false }, None)).unwrap();
    answer.join().unwrap();
    assert!(hands(&trying.connect(None)).is_err(), "it is not the portal");
    let mut distant = Distant::new(hands(&portal).unwrap().into());
    assert!(hands(&portal).is_err(), "one is enough");
    let devices = distant.devices(3);
    let map = devices.iter().find_map(|device| device.keymap()).unwrap();
    assert_eq!(map.size, 15);
    let expected = distant.work(&devices);
    assert_eq!(does(&mut says, expected.len()).unwrap(), expected);

    // Somebody ends it on the bar.
    says.say(&CastTold::Left).unwrap();
    drop(says);
    assert!(distant.has_ended());
}

#[test]
fn the_clipboard_is_asked_for_with_the_rest() {
    let trying = Trying::new("board");
    let portal = trying.connect(Some(PORTAL));
    create(&portal, REMOTE).unwrap();
    let board = "org.freedesktop.impl.portal.Clipboard";
    call(&portal, (PLACE, board, "RequestClipboard"), &(path(SESSION), Options::new())).unwrap();
    select(&portal, REMOTE, "SelectDevices", HashMap::from([("types", Variant::from(2_u32))]));
    let answer = start(&portal, REMOTE);
    let (wanted, says) = hear(&trying);
    assert_eq!(wanted.uses, Uses { keys: false, pointer: true, clipboard: true });
    // Somebody has allowed all but this.
    says.say(&began(Uses { keys: false, pointer: true, clipboard: false }, None)).unwrap();
    let (_, values) = answer.join().unwrap();
    assert_eq!(option(&values, "clipboard_enabled"), Some(false));
    let read = call(&portal, (PLACE, board, "SelectionRead"), &(path(SESSION), "text/plain"));
    assert!(read.unwrap_err().to_string().contains("may not use the clipboard"));
}

#[test]
fn nobody_else_gets_in() {
    let trying = Trying::new("in");
    let other = trying.connect(None);
    assert!(create(&other, REMOTE).is_err());
    let portal = trying.connect(Some(PORTAL));
    create(&portal, REMOTE).unwrap();
    let answer = start(&portal, REMOTE);
    let (_, mut says) = hear(&trying);
    says.say(&began(Uses { keys: true, pointer: true, clipboard: false }, None)).unwrap();
    answer.join().unwrap();
    let about = (path(SESSION), Options::new(), 30_i32, 1_u32);
    assert!(call(&other, (PLACE, REMOTE, "NotifyKeyboardKeycode"), &about).is_err());
    // The portal dies, and so does all that it has begun.
    zbus::block_on(portal.close()).unwrap();
    assert_eq!(does(&mut says, 1), None);
}

#[test]
fn a_session_that_does_not_answer_fails() {
    let trying = Trying::new("fails");
    let portal = trying.connect(Some(PORTAL));
    create(&portal, CAST).unwrap();
    let answer = start(&portal, CAST);
    drop(hear(&trying));
    assert_eq!(answer.join().unwrap().0, FAILED);
}
