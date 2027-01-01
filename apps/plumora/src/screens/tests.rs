use plumora_surface::{Mode, Monitor};

use super::{as_json, changed, told};
use crate::failure::Failure;

fn screen(name: &str, place: (i32, i32)) -> Monitor {
    let mode = |size, rate, is_best| Mode { size, rate, is_best };
    Monitor {
        name: name.into(),
        about: "Maker 24".into(),
        is_on: true,
        modes: vec![
            mode((1920, 1080), 59_940, true),
            mode((1920, 1080), 143_981, false),
            mode((1280, 720), 60_000, false),
        ],
        mode: Some(0),
        place,
        scale: 1.0,
        ..Monitor::default()
    }
}

fn three() -> Vec<Monitor> {
    vec![screen("A", (0, 0)), screen("B", (1920, 0)), Monitor { is_on: false, mode: None, ..screen("C", (0, 0)) }]
}

fn change(all: &[Monitor], words: &str) -> Result<Vec<Monitor>, String> {
    let words: Vec<&str> = words.split(' ').collect();
    changed(all, words[0], &words[1..]).map_err(|why| match why {
        Failure::Asked(why) => why,
        Failure::Failed(why) => panic!("{why}"),
        Failure::Unheard => String::new(),
    })
}

fn places(all: &[Monitor]) -> Vec<(i32, i32)> {
    all.iter().filter(|monitor| monitor.is_on).map(|monitor| monitor.place).collect()
}

#[test]
fn a_screen_changes_and_its_neighbour_follows() {
    let all = three();
    let new = change(&all, "a size 1280x720").unwrap();
    assert_eq!((new[0].mode, places(&new)), (Some(2), vec![(0, 0), (1280, 0)]));
    assert_eq!(change(&all, "A size 1920x1080").unwrap()[0].mode, Some(1));
    assert_eq!(change(&all, "A size 1920x1080@60").unwrap(), all);
    assert_eq!(change(&change(&all, "A size 1280x720").unwrap(), "A size best").unwrap(), all);
    let new = change(&all, "A scale 1.5").unwrap();
    assert_eq!((new[0].scale, places(&new)), (1.5, vec![(0, 0), (1280, 0)]));
    let new = change(&all, "A turn left").unwrap();
    assert_eq!((new[0].turns, places(&new)), (1, vec![(0, 0), (1080, 0)]));
    assert_eq!(change(&new, "A turn usual").unwrap(), all);
}

#[test]
fn screens_go_and_come() {
    let all = three();
    let new = change(&all, "A off").unwrap();
    assert_eq!((new[0].is_on, places(&new)), (false, vec![(0, 0)]));
    assert!(change(&new, "B off").unwrap_err().contains("only screen"));
    assert_eq!(change(&new, "A off").unwrap(), new);
    let new = change(&all, "C on").unwrap();
    assert_eq!((new[2].mode, places(&new)), (Some(0), vec![(0, 0), (1920, 0), (3840, 0)]));
}

#[test]
fn a_screen_finds_its_place_beside_another_one() {
    let all = three();
    for (words, is) in [
        ("A place right-of B", [(1920, 0), (0, 0)]),
        ("A place left-of B", [(0, 0), (1920, 0)]),
        ("B place left-of A", [(1920, 0), (0, 0)]),
        ("B place above A", [(0, 1080), (0, 0)]),
        ("B place below A", [(0, 0), (0, 1080)]),
    ] {
        assert_eq!(places(&change(&all, words).unwrap()), is, "{words}");
    }
    // The one below follows when the upper one becomes lower.
    let new = change(&change(&all, "B place below A").unwrap(), "A size 1280x720").unwrap();
    assert_eq!(places(&new), [(0, 0), (0, 720)]);
    // Between two others.
    let new = change(&change(&all, "C on").unwrap(), "C place right-of A").unwrap();
    assert_eq!(places(&new), [(0, 0), (3840, 0), (1920, 0)]);
}

#[test]
fn two_screens_never_stand_on_each_other() {
    let mut all = three();
    all[2] = screen("C", (960, 1080));
    for words in
        ["A off", "B off", "A scale 2", "B turn left", "A place below C", "C place right-of A", "C place above B"]
    {
        let new = change(&all, words).unwrap();
        let on: Vec<&Monitor> = new.iter().filter(|monitor| monitor.is_on).collect();
        for (number, one) in on.iter().enumerate() {
            let size = |it: &Monitor| {
                let (wide, high) = it.modes[it.mode.unwrap()].size;
                let (wide, high) = if it.turns == 1 { (high, wide) } else { (wide, high) };
                ((f64::from(wide) / it.scale) as i32, (f64::from(high) / it.scale) as i32)
            };
            for other in &on[..number] {
                let apart = |one: i32, long: i32, other: i32, far: i32| one + long <= other || other + far <= one;
                let is_apart = apart(one.place.0, size(one).0, other.place.0, size(other).0)
                    || apart(one.place.1, size(one).1, other.place.1, size(other).1);
                assert!(is_apart, "{words}: {:?}", places(&new));
            }
        }
    }
}

#[test]
fn mistakes_change_nothing() {
    for words in [
        "D off",
        "A size 800x600",
        "A size 1920x1080@75",
        "A size big",
        "A scale 9",
        "A scale x",
        "A turn around",
        "A place beside B",
        "A place left-of A",
        "A place left-of C",
        "A place left-of D",
        "C scale 2",
        "A dance",
        "A size",
    ] {
        assert!(change(&three(), words).is_err(), "{words}");
    }
}

#[test]
fn a_screen_is_told_to_people_and_programs() {
    let all = three();
    assert_eq!(told(&all[1]), "B  on  1920x1080@60  scale 1  turn usual  place 1920,0  Maker 24");
    assert_eq!(told(&all[2]), "C  off  Maker 24");
    let told = as_json(&all[1]);
    assert_eq!((&told["size"][0], &told["rate"]), (&1920.into(), &59.94.into()));
    assert_eq!((&told["sizes"][1], &told["place"][0]), (&"1920x1080@144".into(), &1920.into()));
    assert!(as_json(&all[2])["size"].is_null());
}
