//! With a real bus, and a program on it that sends notices.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use plumora_bus::Trial;
use plumora_link::{Button, Notice, NoticeAct, NoticeStand, State};
use plumora_notices::{Notices, Own, Way, Ways};
use zbus::message::Type;
use zbus::{Connection, Message, MessageStream, Variant, connection};

const NAME: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";

type Hints<'a> = HashMap<&'a str, Variant<'a>>;

fn start(bus: &Trial) -> (Notices, Receiver<State>) {
    let (teller, told) = channel();
    let clock = Box::new(|| 12);
    (Notices::start(Some(bus.address.clone()), clock, move |state| teller.send(state).unwrap()), told)
}

fn go(bus: &Trial) -> Connection {
    zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap()
}

fn ask<B: serde::Serialize + zbus::DynamicType>(program: &Connection, what: &str, about: &B) -> Message {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        match zbus::block_on(program.call_method(Some(NAME), PLACE, Some(NAME), what, about)) {
            Ok(answer) => return answer,
            Err(error) => assert!(Instant::now() < until, "{error}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn send(program: &Connection, replaces: u32, title: &str, buttons: &[&str], hints: Hints<'_>, stays: i32) -> u32 {
    let body = ("Mail", replaces, "mail-unread", title, "<b>Come</b> at 5", buttons, hints, stays);
    ask(program, "Notify", &body).body().deserialize().unwrap()
}

fn wait<T>(told: &Receiver<State>, wanted: impl Fn(State) -> Option<T>) -> T {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = told.recv_timeout(until.saturating_duration_since(Instant::now())).expect("it is not told");
        if let Some(found) = wanted(state) {
            return found;
        }
    }
}

fn popups(state: State) -> Option<Vec<Notice>> {
    if let State::Popups(popups) = state { Some(popups) } else { None }
}

fn stand(state: State) -> Option<NoticeStand> {
    if let State::NoticeStand(stand) = state { Some(stand) } else { None }
}

/// What the program hears of its notices, as the name and all that comes with it.
fn hear(program: &Connection) -> Receiver<String> {
    let (teller, heard) = channel();
    let mut stream = MessageStream::from(program);
    std::thread::spawn(move || {
        while let Some(Ok(message)) = zbus::block_on(futures_util::StreamExt::next(&mut stream)) {
            let header = message.header();
            if message.message_type() != Type::Signal || header.interface().is_none_or(|name| name.as_str() != NAME) {
                continue;
            }
            let (name, body) = (header.member().unwrap().to_string(), message.body());
            let about = body.deserialize::<(u32, String)>().map(|(number, text)| format!("{number} {text}"));
            let about =
                about.or_else(|_| body.deserialize::<(u32, u32)>().map(|(number, why)| format!("{number} {why}")));
            if teller.send(format!("{name} {}", about.unwrap())).is_err() {
                return;
            }
        }
    });
    heard
}

fn next(heard: &Receiver<String>) -> String {
    heard.recv_timeout(Duration::from_secs(5)).expect("the program hears nothing")
}

#[test]
fn a_program_learns_what_there_is() {
    let bus = Trial::new();
    let (_notices, told) = start(&bus);
    let program = go(&bus);
    let able: Vec<String> = ask(&program, "GetCapabilities", &()).body().deserialize().unwrap();
    assert!(["actions", "body", "inline-reply"].iter().all(|name| able.iter().any(|it| it == name)));
    assert!(!able.iter().any(|name| name == "body-markup"));
    let about: (String, String, String, String) =
        ask(&program, "GetServerInformation", &()).body().deserialize().unwrap();
    assert_eq!((about.0.as_str(), about.3.as_str()), ("Plumora", "1.3"));
    assert!(wait(&told, |state| stand(state).filter(|stand| stand.is_ours)).senders.is_empty());
}

#[test]
fn a_button_and_an_answer_reach_their_program_and_nobody_else() {
    let bus = Trial::new();
    let (notices, told) = start(&bus);
    let (program, other) = (go(&bus), go(&bus));
    let (heard, others) = (hear(&program), hear(&other));
    let hints = || HashMap::from([("desktop-entry", Variant::new("org.a.Mail")), ("image-data", picture())]);
    let buttons = ["default", "", "read", "Mark as read", "inline-reply", "Answer"];
    let first = send(&program, 0, "Ann", &buttons, hints(), -1);
    let shown = wait(&told, |state| popups(state)?.pop());
    assert_eq!((shown.number, shown.title.as_str(), shown.text.as_str()), (first, "Ann", "Come at 5"));
    assert_eq!((shown.from.program.as_str(), shown.buttons.len(), shown.opens), ("org.a.Mail", 1, true));
    assert_eq!(shown.picture.unwrap().pixels.unwrap().size, (2, 1));

    notices.act(NoticeAct::Choose { number: first, button: "read".into(), token: Some("abc".into()) }).unwrap();
    assert_eq!(next(&heard), format!("ActivationToken {first} abc"));
    assert_eq!(next(&heard), format!("ActionInvoked {first} read"));
    assert_eq!(next(&heard), format!("NotificationClosed {first} 2"));
    wait(&told, |state| popups(state)?.is_empty().then_some(()));

    let second = send(&program, 0, "Ben", &buttons, hints(), -1);
    assert_ne!(first, second);
    notices.act(NoticeAct::Reply { number: second, text: "yes, at 5".into() }).unwrap();
    assert_eq!(next(&heard), format!("NotificationReplied {second} yes, at 5"));
    assert_eq!(next(&heard), format!("NotificationClosed {second} 2"));
    assert!(others.try_recv().is_err());
}

fn picture() -> Variant<'static> {
    Variant::new((2, 1, 8, true, 8, 4, vec![1_u8, 2, 3, 255, 4, 5, 6, 255]))
}

#[test]
fn a_notice_is_changed_and_taken_back_by_its_program() {
    let bus = Trial::new();
    let (_notices, told) = start(&bus);
    let program = go(&bus);
    let heard = hear(&program);
    let number = send(&program, 0, "one", &[], HashMap::new(), -1);
    assert_eq!(send(&program, number, "two", &[], HashMap::new(), -1), number);
    wait(&told, |state| (popups(state)?.first()?.title == "two").then_some(()));
    ask(&program, "CloseNotification", &(number,));
    assert_eq!(next(&heard), format!("NotificationClosed {number} 3"));
    // One that has gone already is no trouble.
    ask(&program, "CloseNotification", &(number,));
    wait(&told, |state| popups(state)?.is_empty().then_some(()));
}

#[test]
fn one_that_is_only_for_the_screen_goes_with_its_time() {
    let bus = Trial::new();
    let (notices, told) = start(&bus);
    notices.set_ways(Ways { seconds: 1, ..Ways::default() });
    let program = go(&bus);
    let heard = hear(&program);
    let number = send(&program, 0, "one", &[], HashMap::from([("transient", Variant::new(true))]), 500);
    wait(&told, |state| popups(state)?.pop());
    assert_eq!(next(&heard), format!("NotificationClosed {number} 1"));
    let kept = |state| if let State::Notices(all) = state { Some(all.len()) } else { None };
    wait(&told, |state| popups(state)?.is_empty().then_some(()));
    assert_eq!(wait(&told, kept), 0);
}

#[test]
fn what_somebody_has_chosen_counts_at_once() {
    let bus = Trial::new();
    let (notices, told) = start(&bus);
    let ways = Ways { hours: Some((11, 13)), programs: vec![("loud".into(), Way::Always)], ..Ways::default() };
    notices.set_ways(ways);
    wait(&told, |state| stand(state).filter(|stand| stand.is_quiet));
    let program = go(&bus);
    send(&program, 0, "nobody sees it", &[], HashMap::new(), -1);
    send(&program, 0, "loud", &[], HashMap::from([("desktop-entry", Variant::new("loud"))]), -1);
    let shown = wait(&told, |state| popups(state).filter(|all| !all.is_empty()));
    assert_eq!(shown.iter().map(|notice| notice.title.as_str()).collect::<Vec<_>>(), ["loud"]);
    let senders = wait(&told, |state| stand(state).filter(|stand| stand.senders.len() == 2)).senders;
    assert_eq!((senders[0].program.as_str(), senders[1].name.as_str()), ("Mail", "Mail"));
}

#[test]
fn another_program_can_have_them_until_it_ends() {
    let bus = Trial::new();
    let other = go(&bus);
    zbus::block_on(other.request_name(NAME)).unwrap();
    let (notices, told) = start(&bus);
    assert!(!wait(&told, stand).is_ours);
    // Those of the desktop itself are shown all the same.
    let own = NoticeAct::Show {
        title: "Hello".into(),
        text: String::new(),
        is_urgent: false,
        icon: String::new(),
        file: Some("/a/picture.png".into()),
    };
    let until = Instant::now() + Duration::from_secs(10);
    while notices.act(own.clone()).is_err() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(wait(&told, |state| popups(state)?.pop()).from.program, "plumora");
    zbus::block_on(other.close()).unwrap();
    wait(&told, |state| stand(state).filter(|stand| stand.is_ours));
    let program = go(&bus);
    assert!(send(&program, 0, "one", &[], HashMap::new(), -1) > 0);
}

#[test]
fn without_a_bus_nothing_is_promised() {
    let (teller, told) = channel();
    let nowhere = "unix:path=/nowhere/bus".to_string();
    let notices = Notices::start(Some(nowhere), Box::new(|| 0), move |state| teller.send(state).unwrap());
    assert_eq!(wait(&told, stand), NoticeStand::default());
    assert!(notices.act(NoticeAct::CloseAll).is_err());
}

#[test]
fn the_desktop_hears_what_somebody_does_with_its_own() {
    let bus = Trial::new();
    // Whatever it has to say in its first moments is not lost.
    let (notices, told) = start(&bus);
    let (answer, heard) = channel();
    notices.on_answer(move |tag, button| answer.send((tag, button)).unwrap());
    let ring = |tag: &str| {
        let button = Button { name: "later".into(), text: "Later".into() };
        let (tag, title) = (tag.to_string(), "Up".to_string());
        notices.ring(Own { tag, title, is_urgent: true, buttons: vec![button], ..Own::default() });
    };
    ring("a");
    let first = wait(&told, |state| popups(state)?.pop());
    assert_eq!((first.title.as_str(), first.buttons.len()), ("Up", 1));
    // The same once more takes its place, and nobody has done anything with the first one.
    ring("a");
    let second = wait(&told, |state| popups(state)?.pop().filter(|it| it.number != first.number));
    notices.act(NoticeAct::Choose { number: second.number, button: "later".into(), token: None }).unwrap();
    let next = || heard.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(next(), ("a".to_string(), Some("later".to_string())));
    wait(&told, |state| popups(state)?.is_empty().then_some(()));
    ring("b");
    let third = wait(&told, |state| popups(state)?.pop());
    notices.act(NoticeAct::Close(third.number)).unwrap();
    assert_eq!(next(), ("b".to_string(), None));
    ring("c");
    wait(&told, |state| popups(state)?.pop());
    notices.take_back("c");
    wait(&told, |state| popups(state)?.is_empty().then_some(()));
    assert!(heard.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn an_urgent_one_of_the_desktop_stays() {
    let bus = Trial::new();
    let (notices, told) = start(&bus);
    notices.set_ways(Ways { seconds: 1, ..Ways::default() });
    wait(&told, |state| stand(state).filter(|stand| stand.is_ours));
    let show = |title: &str, is_urgent| {
        let show =
            NoticeAct::Show { title: title.into(), text: String::new(), is_urgent, icon: String::new(), file: None };
        while notices.act(show.clone()).is_err() {
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    show("tea", true);
    wait(&told, |state| (popups(state)?.len() == 1).then_some(()));
    show("mail", false);
    wait(&told, |state| (popups(state)?.len() == 2).then_some(()));
    let left = wait(&told, |state| popups(state).filter(|popups| popups.len() == 1));
    assert_eq!(left[0].title, "tea");
}
