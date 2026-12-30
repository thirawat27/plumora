use super::*;
use crate::shell::tests::{frame, listener};
use crate::shell::told::tests::go_through;
use alovira::context::FrameOutput;
use alovira::input::Event;

/// A shell on one screen, which writes nothing: only what the tests look at is in it.
fn shell(all: Vec<Thing>) -> Shell {
    let mut shell = Shell { language: Language::new(0), screen: (1280, 800), ..Shell::default() };
    let rooms = HashMap::from([(7, vec2(1280.0, 740.0))]);
    shell.things.screens = all.iter().map(|thing| (thing.id, 7)).collect();
    shell.things.rooms = rooms;
    shell.things.all = all;
    shell.here = 7;
    shell
}

fn thing(id: u32, kind: Kind) -> Thing {
    let place = Place { right: false, bottom: false, across: 100.0, down: 40.0 };
    Thing { id, kind, screen: String::new(), place, size: 1, locked: false }
}

fn words(output: &FrameOutput) -> String {
    format!("{:?}", output.access)
}

/// One of each kind.
fn all() -> Vec<Thing> {
    let kinds = [
        Kind::Clock { zone: "Asia/Tokyo".to_string(), name: String::new(), hands: true },
        Kind::Clock { zone: "Nowhere/At all".to_string(), name: "x".repeat(200), hands: false },
        Kind::Photo(PathBuf::from("/nowhere")),
        Kind::Note("no such note".to_string()),
        Kind::Launcher("no.such.program".to_string()),
        Kind::Month,
        Kind::Media,
        Kind::Resources,
        Kind::Extension("org.example.gone".to_string()),
    ];
    kinds.into_iter().zip(1..).map(|(kind, id)| thing(id, kind)).collect()
}

#[test]
fn everything_on_the_desktop_can_be_heard_and_reached() {
    let mut shell = shell(all());
    for size in 0..3 {
        for id in 1..=9 {
            shell.things.all[id as usize - 1].size = size;
            go_through(&mut shell, View::Thing(id));
            assert!(!shell.name_of_view(View::Thing(id)).is_empty());
        }
    }
    for id in 0..=9 {
        shell.open_popup(Popup::Thing(id), vec2(100.0, 100.0));
        go_through(&mut shell, View::Extra);
        shell.show_settings(Page::Things);
        shell.things.page = Some(Open::One(id));
        go_through(&mut shell, View::Settings);
    }
    // Of all the zones only a few: nobody goes through hundreds of them.
    shell.things.filter = "tok".to_string();
    for page in [None, Some(Open::Zones(1)), Some(Open::Apps)] {
        shell.things.page = page;
        go_through(&mut shell, View::Settings);
    }
}

#[test]
fn each_thing_draws_itself() {
    let mut shell = shell(all());
    let mut ctx = listener();
    for id in 1..=9 {
        for size in 0..3 {
            shell.things.all.iter_mut().for_each(|thing| thing.size = size);
            let output = frame(&mut shell, &mut ctx, View::Thing(id), Vec::new());
            // Whoever does not see it hears what it is.
            assert!(words(&output).len() > 60, "{id}: {}", words(&output));
        }
    }
}

#[test]
fn a_thing_goes_where_the_hand_lets_it_go() {
    let mut shell = shell(vec![thing(3, Kind::Month)]);
    let mut ctx = listener();
    let before = shell.thing_corner(3, 7);
    let middle = vec2(60.0, 60.0);
    let mut show = |shell: &mut Shell, events| _ = frame(shell, &mut ctx, View::Thing(3), events);
    show(&mut shell, vec![Event::PointerMoved(middle)]);
    show(&mut shell, vec![Event::PointerDown]);
    // A hand that shakes moves nothing.
    show(&mut shell, vec![Event::PointerMoved(middle + vec2(2.0, 1.0))]);
    assert_eq!(shell.moved_thing(), None);
    show(&mut shell, vec![Event::PointerMoved(middle + vec2(200.0, 90.0))]);
    assert_eq!(shell.moved_thing(), Some((3, 7)));
    // The thing itself waits; its second picture is below the hand.
    assert_eq!(shell.thing_corner(3, 7), before);
    assert_eq!(shell.thing_corner(3 | GHOST, 7), before + vec2(200.0, 90.0));
    show(&mut shell, vec![Event::PointerUp]);
    assert_eq!(shell.moved_thing(), None);
    // It lines up with the others, a few points away at most.
    let away = shell.thing_corner(3, 7) - before - vec2(200.0, 90.0);
    assert!(away.length() < 8.0, "{away:?}");
}

#[test]
fn the_large_clock_can_be_moved_too() {
    let mut shell = shell(vec![Thing { locked: false, ..things::usual_clock() }]);
    let (mut ctx, mut of_ghost, mut of_other) = (listener(), listener(), listener());
    shell.style.clock = true;
    let before = shell.thing_corner(CLOCK, 7);
    let from = vec2(300.0, 60.0);
    for event in
        [Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(from - vec2(300.0, 160.0))]
    {
        _ = frame(&mut shell, &mut ctx, View::Clock, vec![event]);
    }
    // Its second picture and the clock of another screen are drawn meanwhile.
    _ = frame(&mut shell, &mut of_ghost, View::Thing(CLOCK | GHOST), Vec::new());
    assert_eq!(shell.moved_thing(), Some((CLOCK, 7)));
    shell.here = 8;
    _ = frame(&mut shell, &mut of_other, View::Clock, Vec::new());
    shell.here = 7;
    assert_eq!(shell.moved_thing(), Some((CLOCK, 7)));
    _ = frame(&mut shell, &mut ctx, View::Clock, vec![Event::PointerUp]);
    assert_eq!(shell.moved_thing(), None);
    let away = shell.thing_corner(CLOCK, 7) - before + vec2(300.0, 160.0);
    assert!(away.length() < 8.0, "{away:?}");
}

#[test]
fn a_locked_thing_stays() {
    let mut shell = shell(vec![Thing { locked: true, ..thing(3, Kind::Month) }]);
    let mut ctx = listener();
    for event in
        [Event::PointerMoved(vec2(60.0, 60.0)), Event::PointerDown, Event::PointerMoved(vec2(260.0, 160.0))]
    {
        _ = frame(&mut shell, &mut ctx, View::Thing(3), vec![event]);
    }
    assert_eq!(shell.moved_thing(), None);
    // And a click goes to what is below it.
    assert!(shell.is_thing_let_through(3));
}

#[test]
fn every_thing_stays_on_its_screen() {
    let mut shell = shell(vec![thing(1, Kind::Month)]);
    for (right, bottom, across, down) in [
        (false, false, 9999.0, 9999.0),
        (true, true, 9999.0, 9999.0),
        (true, false, 0.0, 0.0),
        (false, true, 5.0, 5.0),
    ] {
        shell.things.all[0].place = Place { right, bottom, across, down };
        for room in [vec2(1280.0, 740.0), vec2(1024.0, 700.0), vec2(100.0, 100.0)] {
            shell.things.rooms.insert(7, room);
            let (corner, size) = (shell.thing_corner(1, 7), shell.thing_size(1));
            assert!(corner.x >= 0.0 && corner.y >= 0.0);
            assert!(corner.x + size.0 as f32 <= room.x.max(size.0 as f32));
            assert!(corner.y + size.1 as f32 <= room.y.max(size.1 as f32));
        }
    }
}

#[test]
fn icons_keep_away_from_things() {
    let shell = shell(vec![thing(1, Kind::Month)]);
    let grid = (10, 6);
    let cell = |(column, row): (u32, u32)| rect(column as f32 * 100.0, row as f32 * 110.0, 96.0, 106.0);
    let [covered, _] = shell.covered_cells(7, grid, cell);
    assert!(covered.contains(&(1, 1)) && !covered.contains(&(9, 5)), "{covered:?}");
    // Those of another screen do not matter.
    assert!(shell.covered_cells(8, grid, cell)[0].is_empty());
}

#[test]
fn a_screen_that_goes_does_not_take_its_things_with_it() {
    let mut shell = shell(vec![Thing { screen: "HDMI-A-1".to_string(), ..thing(1, Kind::Month) }]);
    let names =
        |all: &[(u32, &str)]| all.iter().map(|(id, name)| (*id, name.to_string())).collect::<HashMap<_, _>>();
    let room = vec2(1280.0, 740.0);
    let both = names(&[(7, "eDP-1"), (8, "HDMI-A-1")]);
    shell.give_rooms(HashMap::from([(7, room), (8, room)]), both.clone(), Some(7));
    assert_eq!(shell.things.screens[&1], 8);
    shell.give_rooms(HashMap::from([(7, room)]), names(&[(7, "eDP-1")]), Some(7));
    assert_eq!(shell.things.screens[&1], 7);
    shell.give_rooms(HashMap::from([(7, room), (8, room)]), both, Some(7));
    assert_eq!(shell.things.screens[&1], 8);
}

#[test]
fn a_new_clock_does_not_get_the_name_of_one_that_has_gone() {
    let clock = || Kind::Clock { zone: String::new(), name: String::new(), hands: false };
    let mut shell = shell(vec![thing(1, clock())]);
    shell.things.named = (1, "Home".to_string());
    shell.remove_thing(1);
    let new = shell.add_thing(clock()).unwrap();
    assert_ne!(shell.things.named.0, new);
}
