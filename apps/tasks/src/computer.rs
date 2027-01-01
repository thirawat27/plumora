//! Everything about the whole computer, in cards. What nobody knows is left out.

use alovira::{Ui, rect, vec2};
use plumora_busy::{Card as Graphics, Chip, Disk, Filled, Flow, Link, LinkKind, Look, Place, Sensed, Store, percent};
use plumora_files::shown;
use plumora_look::words::{Words, to_say};
use plumora_look::{Desktop, rolls};

use crate::before::Before;
use crate::card::{Card, Core, Part, Share, show};
use crate::gauges::{COLORS, Gauges};
use crate::history::LONG;
use crate::lay::Lay;
use crate::list::BESIDE;
use crate::rows::long;

const PROCESSOR: u32 = COLORS[0];
const MEMORY: u32 = COLORS[1];
const DISK: u32 = COLORS[2];
const NETWORK: u32 = COLORS[3];
const GRAPHICS: u32 = 0xC4_37_7A;
/// From here on there are two columns.
const WIDE: f32 = 700.0;
const BETWEEN: f32 = 14.0;
/// More than that is nearly full, or too warm soon.
const FULL: f32 = 0.9;
const NEARLY: f32 = 8.0;
/// The least that a graph of bytes shows, or nothing at all would look like much.
const LITTLE: f32 = 200_000.0;

/// `by` is how far the keys want to move it.
pub fn draw(ui: &mut Ui, look: &Look, (gauges, before): (&Gauges, &Before), by: f32, desktop: &Desktop) {
    let all = cards(look, (gauges, before), &desktop.words);
    let (area, scroll) = rolls(ui.area(), BESIDE);
    let name = ui.name("cards");
    ui.at(name, area, |ui| {
        if by != 0.0 {
            let now = scroll.offset(ui);
            scroll.scroll_to(ui, now + vec2(0.0, by));
        }
        scroll.show(ui, |ui| {
            let (top, room) = (ui.cursor(), ui.available_width());
            let whole = Lay::new(rect(top.x, top.y, room, 0.0), desktop.words.is_from_right());
            let is_wide = room >= WIDE;
            let half = 0.5 * (room - BETWEEN);
            let columns = if is_wide { [whole.part(0.0, half), whole.at_end(0.0, half)] } else { [whole; 2] };
            let mut ends = [top.y; 2];
            // In one column what counts the most comes first as well.
            for card in &all {
                let column = usize::from(card.is_second && is_wide);
                ends[column] = show(ui, card, columns[column], ends[column]) + BETWEEN;
            }
            ui.allocate(vec2(room, ends[0].max(ends[1]) - top.y));
        });
    });
}

pub fn cards(look: &Look, (gauges, before): (&Gauges, &Before), words: &Words) -> Vec<Card> {
    let Some(machine) = &look.machine else { return Vec::new() };
    let sensed = look.sensed.as_ref();
    let mut all = vec![processor(look, &machine.chip, (gauges, before), words)];
    all.extend(machine.store.as_ref().map(|store| memory(store, gauges, words)));
    all.extend(graphics(&machine.cards, sensed, before, words));
    all.extend(machine.disks.iter().map(|disk| of_disk(disk, sensed, before, words)));
    if !machine.filled.is_empty() {
        all.push(room(&machine.filled, words));
    }
    all.extend(machine.links.iter().map(|link| of_link(link, before, words)));
    all
}

fn fact(name: &str, value: String, words: &Words) -> Part {
    Part::Fact { name: words.say(name).into(), value, is_much: false }
}

fn of(used: u64, all: u64, words: &Words) -> String {
    words.fill("{used} of {all}", &[("used", &shown(used)), ("all", &shown(all))])
}

fn part(used: u64, all: u64) -> f32 {
    if all == 0 { 0.0 } else { (used as f64 / all as f64) as f32 }
}

fn processor(look: &Look, chip: &Chip, (gauges, before): (&Gauges, &Before), words: &Words) -> Card {
    let whole = &look.reading.whole;
    let mut parts = vec![
        Part::Big(percent(whole.processor), String::new()),
        Part::Graph { rows: vec![gauges.before[0].bars(LONG)], most: 1.0, color: PROCESSOR },
    ];
    let core = |(number, part): (usize, &f32)| Core {
        name: words.fill("Processor {number}", &[("number", &(number + 1).to_string())]),
        part: *part,
        before: before.cores.get(number).map(|kept| kept.bars(LONG)).unwrap_or_default(),
    };
    let cores: Vec<Core> = whole.cores.iter().enumerate().map(core).collect();
    if cores.len() > 1 {
        parts.push(Part::Cores { all: cores, color: PROCESSOR });
    }
    parts.extend(speed(&chip.clocks).map(|speed| fact(to_say("Speed"), speed, words)));
    parts.extend(look.sensed.as_ref().and_then(|sensed| heat(sensed, Place::Processor, None, words)));
    parts.extend(watts(look.sensed.as_ref(), Place::Processor, words));
    if let Some(load) = chip.load {
        let load = load.map(|one| format!("{one:.2}")).join(" · ");
        parts.push(fact(to_say("Load in 1, 5 and 15 minutes"), load, words));
    }
    let (count, threads) = (look.reading.all.len().to_string(), chip.threads.map(|threads| threads.to_string()));
    parts.push(fact(to_say("Processes"), count, words));
    parts.extend(threads.map(|threads| fact(to_say("Threads"), threads, words)));
    parts.extend(chip.uptime.map(|time| fact(to_say("Switched on for"), long(time, words), words)));
    let note = chip.model.clone().unwrap_or_default();
    Card { title: words.say("Processor").into(), note, parts, is_second: false }
}

/// `3.4 GHz`, or `0.8 – 4.3 GHz` when the cores are not equally fast.
fn speed(clocks: &[u32]) -> Option<String> {
    let (least, most) = (clocks.iter().min()?, clocks.iter().max()?);
    let giga = |clock: u32| format!("{:.1}", f64::from(clock) / 1000.0);
    let (least, most) = (giga(*least), giga(*most));
    Some(if least == most { format!("{most} GHz") } else { format!("{least} – {most} GHz") })
}

/// The warmest of these parts, or the only one with this name.
fn heat(sensed: &Sensed, place: Place, name: Option<&str>, words: &Words) -> Option<Part> {
    let all = sensed.heats.iter().filter(|heat| heat.place == place);
    let all = all.filter(|heat| name.is_none_or(|name| heat.name == name));
    let heat = all.max_by(|one, other| one.degrees.total_cmp(&other.degrees))?;
    let is_much = heat.most.is_some_and(|most| heat.degrees >= most - NEARLY);
    let name = words.say("Temperature").into();
    Some(Part::Fact { name, value: format!("{:.0} °C", heat.degrees), is_much })
}

fn watts(sensed: Option<&Sensed>, place: Place, words: &Words) -> Option<Part> {
    let all = sensed?.watts.iter().filter(|watts| watts.flow == Flow::Of(place)).map(|watts| watts.watts);
    let sum: f32 = all.sum();
    (sum > 0.0).then(|| fact(to_say("Watts"), format!("{sum:.1} W"), words))
}

fn memory(store: &Store, gauges: &Gauges, words: &Words) -> Card {
    let share = |name: &str, size: u64, shade: f32| Share {
        part: part(size, store.all),
        shade,
        color: MEMORY,
        name: words.say(name).into(),
        value: shown(size),
    };
    let mut parts = vec![
        Part::Big(of(store.used, store.all, words), percent(part(store.used, store.all))),
        Part::Graph { rows: vec![gauges.before[1].bars(LONG)], most: 1.0, color: MEMORY },
        Part::Shares(vec![
            share(to_say("Used by programs"), store.used, 1.0),
            share(to_say("Kept for files, free at once"), store.cache, 0.45),
            share(to_say("Free"), store.free, 0.0),
        ]),
    ];
    if let Some((used, all)) = store.swap {
        let part = part(used, all);
        parts.push(Part::Line);
        parts.push(fact(to_say("Moved out of the memory"), of(used, all, words), words));
        parts.push(Part::Meter { part, color: MEMORY, is_much: part > FULL });
    }
    if let Some((whole, takes)) = store.pressed {
        let values = [("size", shown(whole)), ("room", shown(takes))];
        let value = words.fill("{size} in {room}", &values.each_ref().map(|(name, value)| (*name, value.as_str())));
        parts.push(fact(to_say("Pressed together"), value, words));
    }
    Card { title: words.say("Memory").into(), note: String::new(), parts, is_second: true }
}

/// Two rows of bytes, and what each of them is now.
fn flows(rows: Vec<Vec<Option<f32>>>, moved: (u64, u64), names: [&str; 2], color: u32, words: &Words) -> [Part; 2] {
    let most = rows.iter().flatten().flatten().fold(LITTLE, |one, other| one.max(*other));
    let share = |name: &str, size: u64, shade: f32| Share {
        part: 0.0,
        shade,
        color,
        name: words.say(name).into(),
        value: words.fill("{size}/s", &[("size", &shown(size))]),
    };
    let shares = vec![share(names[0], moved.0, 0.9), share(names[1], moved.1, 0.5)];
    [Part::Graph { rows, most, color }, Part::Names(shares)]
}

fn of_disk(disk: &Disk, sensed: Option<&Sensed>, before: &Before, words: &Words) -> Card {
    let mut parts = Vec::new();
    if let Some(moved) = disk.moved {
        let names = [to_say("Reads"), to_say("Writes")];
        parts.extend(flows(before.disk(&disk.name), moved, names, DISK, words));
    }
    if let Some(busy) = disk.busy {
        parts.push(fact(to_say("Busy"), percent(busy), words));
        parts.push(Part::Meter { part: busy, color: DISK, is_much: false });
    }
    parts.extend(disk.size.map(|size| fact(to_say("Size"), shown(size), words)));
    let name = disk.model.as_deref();
    parts.extend(sensed.filter(|_| name.is_some()).and_then(|sensed| heat(sensed, Place::Disk, name, words)));
    let (title, note) = match &disk.model {
        Some(model) => (model.clone(), disk.name.clone()),
        None => (words.fill("Disk {name}", &[("name", &disk.name)]), String::new()),
    };
    Card { title, note, parts, is_second: true }
}

fn room(all: &[Filled], words: &Words) -> Card {
    let of = |one: &Filled| {
        let part = part(one.used, one.all);
        let is_much = part > FULL;
        let value = of(one.used, one.all, words);
        [Part::Fact { name: one.place.clone(), value, is_much }, Part::Meter { part, color: DISK, is_much }]
    };
    let parts = all.iter().flat_map(of).collect();
    Card { title: words.say("How full the disks are").into(), note: String::new(), parts, is_second: true }
}

fn of_link(link: &Link, before: &Before, words: &Words) -> Card {
    let mut parts = Vec::new();
    if !link.is_up {
        parts.push(Part::Big(words.say("Not connected").into(), String::new()));
    } else if let Some(moved) = link.moved {
        let names = [to_say("Receives"), to_say("Sends")];
        parts.extend(flows(before.link(&link.name), moved, names, NETWORK, words));
    }
    if link.is_up || link.all != (0, 0) {
        parts.push(fact(to_say("Received in all"), shown(link.all.0), words));
        parts.push(fact(to_say("Sent in all"), shown(link.all.1), words));
    }
    if let Some(speed) = link.speed.filter(|_| link.is_up) {
        parts.push(fact(to_say("Can carry"), format!("{speed} Mbit/s"), words));
    }
    let title = match link.kind {
        LinkKind::Cable => to_say("Cable"),
        LinkKind::Wireless => to_say("Wi-Fi"),
        LinkKind::Mobile => to_say("Mobile network"),
        LinkKind::Tunnel => to_say("VPN"),
    };
    Card { title: words.say(title).into(), note: link.name.clone(), parts, is_second: false }
}

fn graphics(all: &[Graphics], sensed: Option<&Sensed>, before: &Before, words: &Words) -> Vec<Card> {
    let is_only = all.len() == 1;
    let of = |card: &Graphics| {
        let mut parts = Vec::new();
        if let Some(busy) = card.busy {
            parts.push(Part::Big(percent(busy), String::new()));
            parts.push(Part::Graph { rows: vec![before.card(&card.name)], most: 1.0, color: GRAPHICS });
        }
        if let Some((used, all)) = card.memory {
            let part = part(used, all);
            parts.push(fact(to_say("Own memory"), of(used, all, words), words));
            parts.push(Part::Meter { part, color: GRAPHICS, is_much: part > FULL });
        }
        if let Some((now, most)) = card.clock {
            let clock = match (now, most) {
                (0, _) => words.say("sleeps").to_string(),
                (now, Some(most)) => {
                    let values = [("used", &*format!("{now} MHz")), ("all", &*format!("{most} MHz"))];
                    words.fill("{used} of {all}", &values)
                }
                (now, None) => format!("{now} MHz"),
            };
            parts.push(fact(to_say("Speed"), clock, words));
        }
        // With several nobody knows which one is meant.
        if let Some(sensed) = sensed.filter(|_| is_only) {
            parts.extend(heat(sensed, Place::Graphics, None, words));
            parts.extend(watts(Some(sensed), Place::Graphics, words));
        }
        let note = card.maker.unwrap_or(&card.name).to_string();
        Card { title: words.say("Graphics").into(), note, parts, is_second: false }
    };
    all.iter().map(of).collect()
}

#[cfg(test)]
#[path = "computer_tests.rs"]
mod tests;
