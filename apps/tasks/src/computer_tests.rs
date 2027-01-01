use std::time::{Duration, Instant};

use plumora_busy::{
    Card as Graphics, Chip, Disk, Filled, Heat, Link, LinkKind, Look, Machine, Place, Reading, Sensed, Store, Whole,
};
use plumora_look::words::{Language, Words};

use super::{cards, speed};
use crate::before::Before;
use crate::card::{Card, Part};
use crate::gauges::Gauges;

fn look(cores: usize, machine: Machine) -> Look {
    let whole = Whole { processor: 0.25, cores: vec![0.5; cores], ..Whole::default() };
    let at = Instant::now();
    let reading = Reading { whole, all: Vec::new() };
    Look { reading, works: Vec::new(), sensed: None, machine: Some(machine), at, next: at }
}

fn shown(look: &Look) -> Vec<Card> {
    let (mut gauges, mut before) = (Gauges::default(), Before::default());
    gauges.add(look.at, &look.reading.whole);
    before.add(look);
    cards(look, (&gauges, &before), &Words::of(Language::from_locale("C")))
}

/// The names of the lines and what stands there.
fn facts(card: &Card) -> Vec<(String, String)> {
    let of = |part: &Part| match part {
        Part::Fact { name, value, .. } => vec![(name.clone(), value.clone())],
        Part::Names(all) | Part::Shares(all) => {
            all.iter().map(|share| (share.name.clone(), share.value.clone())).collect()
        }
        _ => Vec::new(),
    };
    card.parts.iter().flat_map(of).collect()
}

fn has(card: &Card, name: &str) -> bool {
    facts(card).iter().any(|(known, _)| known == name)
}

#[test]
fn what_nobody_knows_is_left_out() {
    let all = shown(&look(1, Machine::default()));
    assert_eq!(all.len(), 1);
    assert_eq!(facts(&all[0]), [("Processes".to_string(), "0".to_string())]);
    // One core alone is what stands above already.
    assert!(!all[0].parts.iter().any(|part| matches!(part, Part::Cores { .. })));
    assert!(shown(&Look { machine: None, ..look(1, Machine::default()) }).is_empty());
}

#[test]
fn each_part_has_its_card() {
    let chip = Chip {
        model: Some("Fast 9".into()),
        clocks: vec![800, 4300],
        load: Some([0.2, 1.18, 12.5]),
        uptime: Some(Duration::from_secs(3900)),
        threads: Some(813),
    };
    let store =
        Store { all: 1000, used: 400, cache: 500, free: 100, swap: Some((95, 100)), pressed: Some((4_000_000, 1)) };
    let disk = |model: Option<&str>, moved| Disk {
        name: "sda".into(),
        model: model.map(str::to_string),
        size: Some(2_000_000_000),
        moved,
        busy: moved.map(|_| 0.4),
    };
    let link = |name: &str, is_up| Link {
        name: name.into(),
        kind: LinkKind::Cable,
        is_up,
        moved: Some((1_000_000, 0)),
        all: if is_up { (5, 6) } else { (0, 0) },
        speed: Some(1000),
    };
    let card = Graphics { name: "card0".into(), maker: Some("AMD"), busy: None, memory: Some((95, 100)), clock: None };
    let machine = Machine {
        chip,
        store: Some(store),
        disks: vec![disk(Some("Fast Disk"), Some((3_000_000, 0))), disk(None, None)],
        filled: vec![Filled { place: "/".into(), kind: "ext4".into(), used: 95, all: 100 }],
        links: vec![link("eth0", true), link("eth1", false)],
        cards: vec![card],
    };
    let heat = Heat { place: Place::Processor, name: "a".into(), degrees: 95.0, most: Some(100.0) };
    let sensed = Sensed { heats: vec![heat], ..Sensed::default() };
    let all = shown(&Look { sensed: Some(sensed), ..look(128, machine) });
    let titles: Vec<&str> = all.iter().map(|card| card.title.as_str()).collect();
    let disks = ["Fast Disk", "Disk sda", "How full the disks are"];
    assert_eq!(titles, [&["Processor", "Memory", "Graphics"][..], &disks, &["Cable", "Cable"]].concat());
    assert_eq!(all[0].note, "Fast 9");
    let is_hot = |part: &Part| matches!(part, Part::Fact { name, is_much: true, .. } if name == "Temperature");
    assert!(all[0].parts.iter().any(is_hot));
    assert!(all[0].parts.iter().any(|part| matches!(part, Part::Cores { all, .. } if all.len() == 128)));
    assert!(facts(&all[0]).contains(&("Load in 1, 5 and 15 minutes".into(), "0.20 · 1.18 · 12.50".into())));
    assert!(has(&all[1], "Moved out of the memory") && has(&all[1], "Pressed together"));
    assert!(has(&all[2], "Own memory") && !has(&all[2], "Speed"));
    assert!(facts(&all[3]).contains(&("Reads".into(), "3 MB/s".into())));
    // It was looked at only once.
    assert_eq!(facts(&all[4]), [("Size".to_string(), "2.0 GB".to_string())]);
    assert!(has(&all[6], "Can carry") && facts(&all[7]).is_empty());
}

#[test]
fn clocks_are_said_together() {
    assert_eq!(speed(&[3400, 3420]).as_deref(), Some("3.4 GHz"));
    assert_eq!((speed(&[800, 4300]).as_deref(), speed(&[])), (Some("0.8 – 4.3 GHz"), None));
}
