//! With a real bus, and a program on it that has an icon, a menu and a number.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use plumora_bus::Trial;
use plumora_link::{SignAct, SignMenu, State};
use plumora_signs::Signs;
use zbus::{Connection, ObjectPath, Variant, connection};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/Menu";

struct Item {
    icon: String,
    /// Where others find its menu. Without one it shows that by itself.
    menu: &'static str,
    done: Sender<String>,
}

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn id(&self) -> &str {
        "mail"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn icon_name(&self) -> &str {
        &self.icon
    }

    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'_> {
        self.menu.try_into().unwrap()
    }

    fn context_menu(&self, _across: i32, _down: i32) {
        self.done.send("menu".to_string()).unwrap();
    }

    fn secondary_activate(&self, _across: i32, _down: i32) {
        self.done.send("second".to_string()).unwrap();
    }

    fn scroll(&self, far: i32, way: &str) {
        self.done.send(format!("scroll {far} {way}")).unwrap();
    }
}

struct Menu {
    is_filled: bool,
    done: Sender<String>,
}

type Line = (i32, HashMap<String, Variant<'static>>, Vec<Variant<'static>>);

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn about_to_show(&mut self, _line: i32) -> bool {
        !std::mem::replace(&mut self.is_filled, true)
    }

    fn get_layout(&self, _parent: i32, _deep: i32, _names: Vec<String>) -> (u32, Line) {
        let line = |number: i32, text: &'static str| {
            Variant::new((
                number,
                HashMap::from([("label".to_string(), Variant::new(text))]),
                Vec::<Variant<'_>>::new(),
            ))
        };
        let lines = if self.is_filled { vec![line(1, "_Open"), line(2, "_Quit")] } else { Vec::new() };
        (1, (0, HashMap::new(), lines))
    }

    fn event(&self, line: i32, what: &str, _value: Variant<'_>, _time: u32) {
        self.done.send(format!("{what} {line}")).unwrap();
    }
}

fn program(bus: &Trial, done: &Sender<String>) -> Connection {
    let item = Item { icon: "mail-read".into(), menu: MENU, done: done.clone() };
    let menu = Menu { is_filled: false, done: done.clone() };
    let builder = connection::Builder::address(bus.address.as_str()).serve_at(ITEM, item).serve_at(MENU, menu);
    zbus::block_on(builder.build()).unwrap()
}

/// Waits until the watcher is there, as programs do.
fn show(program: &Connection) {
    show_at(program, ITEM);
}

fn show_at(program: &Connection, path: &str) {
    let until = Instant::now() + Duration::from_secs(10);
    let call = || {
        zbus::block_on(program.call_method(
            Some(WATCHER),
            "/StatusNotifierWatcher",
            Some(WATCHER),
            "RegisterStatusNotifierItem",
            &(path,),
        ))
    };
    while let Err(error) = call() {
        assert!(Instant::now() < until, "{error}");
        std::thread::sleep(Duration::from_millis(20));
    }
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

fn start(address: &str) -> (Signs, Receiver<State>) {
    let (teller, told) = channel();
    (Signs::start(Some(address.to_string()), move |state| teller.send(state).unwrap()), told)
}

fn icons(state: State) -> Option<Vec<(u32, String)>> {
    let State::Signs(signs) = state else { return None };
    Some(signs.into_iter().map(|sign| (sign.number, sign.icon.name)).collect())
}

#[test]
fn a_sign_comes_changes_and_goes_with_its_program() {
    let bus = Trial::new();
    let (signs, told) = start(&bus.address);
    let (sender, done) = channel();
    let program = program(&bus, &sender);
    show(&program);
    let number = wait(&told, |state| icons(state)?.first().filter(|(_, icon)| icon == "mail-read").map(|it| it.0));

    signs.act(number, SignAct::Scroll(-120, 0)).unwrap();
    assert_eq!(done.recv_timeout(Duration::from_secs(5)).unwrap(), "scroll -120 vertical");
    signs.act(number, SignAct::Second).unwrap();
    assert_eq!(done.recv_timeout(Duration::from_secs(5)).unwrap(), "second");

    zbus::block_on(async {
        let item = program.object_server().interface::<_, Item>(ITEM).await.unwrap();
        item.get_mut().await.icon = "mail-unread".into();
        program.emit_signal(None::<&str>, ITEM, "org.kde.StatusNotifierItem", "NewIcon", &()).await.unwrap();
    });
    let same = wait(&told, |state| icons(state)?.first().filter(|(_, icon)| icon == "mail-unread").map(|it| it.0));
    assert_eq!(same, number);

    zbus::block_on(program.close()).unwrap();
    wait(&told, |state| icons(state)?.is_empty().then_some(()));
}

#[test]
fn a_click_opens_the_menu_of_a_program_that_knows_no_click() {
    let bus = Trial::new();
    let (signs, told) = start(&bus.address);
    let (sender, done) = channel();
    let program = program(&bus, &sender);
    show(&program);
    let number = wait(&told, |state| icons(state)?.first().map(|it| it.0));
    let open = || {
        signs.act(number, SignAct::Use).unwrap();
        let is_menu = |state| if let State::SignMenu(Some(menu)) = state { Some(menu) } else { None };
        wait(&told, is_menu)
    };
    let menu = open();
    let texts = |menu: &SignMenu| menu.lines.iter().map(|line| line.text.clone()).collect::<Vec<_>>();
    assert_eq!((menu.sign, texts(&menu)), (number, vec!["Open".to_string(), "Quit".to_string()]));
    signs.act(number, SignAct::Choose(2)).unwrap();
    let heard: Vec<String> = (0..3).map(|_| done.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
    assert_eq!(heard, ["opened 0", "clicked 2", "closed 0"]);
    wait(&told, |state| (state == State::SignMenu(None)).then_some(()));
    // The same lines again are another menu.
    assert_ne!(open().turn, menu.turn);
}

#[test]
fn a_program_with_a_menu_of_its_own_is_asked_for_it() {
    const ALONE: &str = "/Alone";
    let bus = Trial::new();
    let (signs, told) = start(&bus.address);
    let (sender, done) = channel();
    let program = program(&bus, &sender);
    let item = Item { icon: "mail-read".into(), menu: "/", done: sender.clone() };
    zbus::block_on(program.object_server().at(ALONE, item)).unwrap();
    show_at(&program, ALONE);
    let number = wait(&told, |state| Some(icons(state)?.first()?.0));
    signs.act(number, SignAct::Menu).unwrap();
    assert_eq!(done.recv_timeout(Duration::from_secs(5)).unwrap(), "menu");
}

#[test]
fn a_number_stays_until_its_program_goes() {
    let bus = Trial::new();
    let (_signs, told) = start(&bus.address);
    let (sender, _done) = channel();
    let program = program(&bus, &sender);
    show(&program);
    let values = HashMap::from([("count", Variant::new(7_i64)), ("count-visible", Variant::new(true))]);
    let body = ("application://org.example.Mail.desktop", values);
    let call = program.emit_signal(None::<&str>, "/", "com.canonical.Unity.LauncherEntry", "Update", &body);
    zbus::block_on(call).unwrap();
    let badges = |state| if let State::Badges(badges) = state { Some(badges) } else { None };
    let badge = wait(&told, |state| badges(state)?.pop());
    assert_eq!((badge.program.as_str(), badge.count), ("org.example.Mail", Some(7)));
    zbus::block_on(program.close()).unwrap();
    wait(&told, |state| badges(state)?.is_empty().then_some(()));
}

#[test]
fn the_wheel_goes_the_way_that_a_program_counts() {
    const AYATANA: &str = "/org/ayatana/NotificationItem/mail";
    let bus = Trial::new();
    let (signs, told) = start(&bus.address);
    let (sender, done) = channel();
    let program = program(&bus, &sender);
    let item = Item { icon: "mail-read".into(), menu: MENU, done: sender.clone() };
    zbus::block_on(program.object_server().at(AYATANA, item)).unwrap();
    show_at(&program, AYATANA);
    let number = wait(&told, |state| Some(icons(state)?.first()?.0));

    signs.act(number, SignAct::Scroll(120, 0)).unwrap();
    assert_eq!(done.recv_timeout(Duration::from_secs(5)).unwrap(), "scroll -120 vertical");
    signs.act(number, SignAct::Scroll(0, 120)).unwrap();
    assert_eq!(done.recv_timeout(Duration::from_secs(5)).unwrap(), "scroll -120 horizontal");
}

#[test]
fn a_bus_can_end_and_come_again() {
    let bus = Trial::new();
    // Without the number that only this one has.
    let place = bus.address.split(',').next().unwrap().to_string();
    let (_signs, told) = start(&place);
    let (sender, _done) = channel();
    let program = program(&bus, &sender);
    show(&program);
    wait(&told, |state| icons(state).filter(|all| all.len() == 1));
    drop(bus);
    wait(&told, |state| icons(state)?.is_empty().then_some(()));
    let bus = Trial::at(Some(&place));
    let program = self::program(&bus, &sender);
    show(&program);
    wait(&told, |state| icons(state).filter(|all| all.len() == 1));
}

#[test]
fn a_program_that_never_answers_holds_nobody_up() {
    let bus = Trial::new();
    let (_signs, told) = start(&bus.address);
    let (sender, _done) = channel();
    let other = zbus::block_on(connection::Builder::address(bus.address.as_str()).build()).unwrap();
    // There is no such sign.
    show(&other);
    let program = program(&bus, &sender);
    show(&program);
    let all = wait(&told, |state| icons(state).filter(|all| !all.is_empty()));
    assert_eq!(all.len(), 1);
}
