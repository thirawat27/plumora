//! The screens: how bright, how large, and where they stand.

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_look::link::Act;
use plumora_look::settings::{Kind, NIGHT, NIGHT_FROM, NIGHT_UNTIL, NIGHT_WARMTH, Night, SCREENS};
use plumora_look::surface::{Lines, Mode, Monitor, fastest, line_of, lines, monitors, side_by_side, whole};
use plumora_look::words::to_say;

use crate::here::{Here, Screens};
use crate::pages::{colors, usage};
use crate::rows::{amount, card, choice, fact, missing, number, one_of, one_of_said, percent, row, slider, toggle};
use crate::tint;

const LIGHT: &str = to_say("Brightness");
const SCREENS_NAME: &str = to_say("Screens");
const SIZE: &str = to_say("Size of the picture");
const RATE: &str = to_say("Pictures in a second");
const SCALE: &str = to_say("How large everything is");
const TURN: &str = to_say("Turned");
const WAITS: &str = to_say("Wait for the pictures of games");
const USED: &str = to_say("Use this screen");
const ORDER: &str = to_say("Its place among the others");
const NIGHT_NAME: &str = to_say("Warmer light for the night");
const WARMTH: &str = to_say("How warm");

pub const FINDS: &[&str] = &[
    LIGHT,
    SCREENS_NAME,
    SIZE,
    RATE,
    SCALE,
    TURN,
    WAITS,
    USED,
    ORDER,
    colors::HDR,
    colors::PROFILE,
    NIGHT_NAME,
    WARMTH,
    usage::TITLE,
    usage::BREAK,
];

/// How long somebody has to say that they still see something.
const TRIAL: u32 = 15;
/// In percent.
const SCALES: [u32; 9] = [100, 125, 150, 175, 200, 225, 250, 300, 400];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let now = ui.ctx.time();
    let mut known = std::mem::take(&mut here.computer.monitors);
    // Another program can change them too, and one that is plugged in takes a moment.
    if known.read.is_none_or(|read| now - read > 1.0) {
        known.all = monitors().unwrap_or_default();
        known.read = Some(now);
    }
    ui.ctx.request_repaint_after(std::time::Duration::from_secs(1));
    trial(ui, here, &mut known, now);
    light(ui, here);
    if known.all.is_empty() {
        plain(ui, here);
    }
    night(ui, here);
    let names = || known.all.iter().map(|monitor| monitor.name.as_str());
    let colors = known.colors.take().filter(|it| it.is_of(names())).unwrap_or_else(|| tint::Known::read(names()));
    let old = here.desktop.settings.get(&SCREENS);
    let mut wanted = None;
    for place in 0..known.all.len() {
        ui.keyed(place, |ui| wanted = screen(ui, here, (&known.all, &colors, &old), place).or(wanted.take()));
    }
    known.colors = Some(colors);
    usage::draw(ui, here);
    if let Some((wanted, old)) = wanted {
        let word = SCREENS.kind.write(&lines(old, &wanted)).to_string();
        here.act(Act::Try { name: SCREENS.name.into(), word, seconds: TRIAL });
        known.until = Some(now + f64::from(TRIAL));
        known.all = wanted;
        // The window manager needs a moment.
        known.read = Some(now);
    }
    here.computer.monitors = known;
}

fn night(ui: &mut Ui, here: &mut Here) {
    card(ui, here, |ui, here| {
        choice(ui, here, NIGHT_NAME, &NIGHT, &[to_say("Never"), to_say("At night"), to_say("Always")]);
        let when = here.desktop.settings.get(&NIGHT);
        if when == Night::Hours {
            number(ui, here, to_say("From"), "", &NIGHT_FROM, ":00");
            number(ui, here, to_say("Until"), "", &NIGHT_UNTIL, ":00");
        }
        if when != Night::Never {
            number(ui, here, WARMTH, to_say("Less is warmer. Some screens cannot do this"), &NIGHT_WARMTH, " K");
        }
    });
}

/// Asks whether somebody can see what they have chosen.
fn trial(ui: &mut Ui, here: &mut Here, known: &mut Screens, now: f64) {
    let Some(until) = known.until else { return };
    if now >= until {
        known.until = None;
        return;
    }
    let name = here.say("Can you see everything?");
    let left = format!("{}", (until - now).ceil());
    let note = here.fill("Otherwise it goes back in {seconds} seconds", &[("seconds", &left)]);
    card(ui, here, |ui, here| {
        row(ui, here, &name, &note, |ui, here| {
            let (keep, back) = (here.say("Keep it"), here.say("Go back"));
            if ui.prominent_button(&*keep).clicked {
                here.act(Act::Keep);
                known.until = None;
            }
            if ui.button(&*back).clicked {
                here.act(Act::GoBack);
                known.until = None;
            }
        });
    });
}

fn light(ui: &mut Ui, here: &mut Here) {
    let Some(light) = here.computer.screen else {
        let text = here.say("The brightness of this screen cannot be changed from here.");
        return missing(ui, here, &text);
    };
    card(ui, here, |ui, here| {
        let name = here.say(LIGHT);
        row(ui, here, &name, "", |ui, here| {
            // Nobody finds the way back from a screen that is black.
            let least = (light.most / 100).max(1);
            if let Some(now) = slider(ui, &name, light.now, least, light.most.max(least + 1)) {
                if let Some(screen) = &mut here.computer.screen {
                    screen.now = now;
                }
                here.act(Act::Screen(now));
            }
            amount(ui, &percent(light.now, light.most));
        });
    });
}

/// Where the window manager lets nobody change them.
fn plain(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(SCREENS_NAME);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let screens: Vec<_> = here.desktop.screens.iter().map(|screen| (screen.name.clone(), screen.size)).collect();
        for (name, size) in &screens {
            let size = size.map(|(wide, high)| format!("{wide} × {high}")).unwrap_or_default();
            fact(ui, here, name, &size);
        }
    });
}

/// Says how all of them shall be, if somebody has chosen something.
fn screen(
    ui: &mut Ui,
    here: &mut Here,
    (all, colors, old): (&[Monitor], &tint::Known, &Lines),
    place: usize,
) -> Option<(Vec<Monitor>, Lines)> {
    let monitor = &all[place];
    let was = line_of(old, &monitor.name);
    let mut line = was.clone();
    let mut new = all.to_vec();
    let about = if monitor.about.is_empty() { &monitor.name } else { &monitor.about };
    let heading = here.fill("Screen {number}", &[("number", &(place + 1).to_string())]);
    here.heading(ui, &format!("{heading} · {about}"));
    card(ui, here, |ui, here| {
        let used = all.iter().filter(|monitor| monitor.is_on).count();
        if all.len() > 1 {
            let name = here.say(USED);
            row(ui, here, &name, "", |ui, _| {
                // The last one stays on.
                if let Some(is) = toggle(ui, &name, monitor.is_on)
                    && (is || used > 1)
                {
                    new[place].is_on = is;
                }
            });
        }
        if !monitor.is_on {
            return;
        }
        modes(ui, here, monitor, &mut new[place]);
        let name = here.say(SCALE);
        let now = (monitor.scale * 100.0).round() as u32;
        let mut scales = SCALES.to_vec();
        if !scales.contains(&now) {
            scales.push(now);
            scales.sort_unstable();
        }
        let names: Vec<String> = scales.iter().map(|scale| format!("{scale} %")).collect();
        let mut chosen = scales.iter().position(|scale| *scale == now).unwrap_or_default();
        row(ui, here, &name, "", |ui, _| {
            if one_of_said(ui, &name, &mut chosen, &names) {
                new[place].scale = f64::from(scales[chosen]) / 100.0;
            }
        });
        let name = here.say(TURN);
        let mut turns = usize::from(monitor.turns);
        row(ui, here, &name, "", |ui, here| {
            let ways = [to_say("Not at all"), to_say("To the left"), to_say("Upside down"), to_say("To the right")];
            if one_of(ui, here, &name, &mut turns, &ways) {
                new[place].turns = turns as u8;
            }
        });
        if let Some(waits) = monitor.waits {
            let (name, note) = (here.say(WAITS), here.say("Smoother, if the screen can do it"));
            row(ui, here, &name, &note, |ui, _| {
                if let Some(is) = toggle(ui, &name, waits) {
                    new[place].waits = Some(is);
                }
            });
        }
        colors::draw(ui, here, colors, &monitor.name, &mut line);
        if used > 1 {
            order(ui, here, &mut new, place, used);
        }
    });
    if new == all && line == was {
        return None;
    }
    side_by_side(&mut new);
    let others = old.iter().filter(|(name, _)| *name != monitor.name).cloned();
    Some((new, others.chain([(monitor.name.clone(), line)]).collect()))
}

fn modes(ui: &mut Ui, here: &mut Here, monitor: &Monitor, new: &mut Monitor) {
    let Some(now) = monitor.mode.map(|mode| monitor.modes[mode]) else { return };
    let mut sizes: Vec<(u32, u32)> = monitor.modes.iter().map(|mode| mode.size).collect();
    sizes.sort_unstable_by(|one, other| other.cmp(one));
    sizes.dedup();
    let best = monitor.modes.iter().find(|mode| mode.is_best).map(|mode| mode.size);
    let names: Vec<String> = sizes
        .iter()
        .map(|size| {
            let text = format!("{} × {}", size.0, size.1);
            if best == Some(*size) && sizes.len() > 1 { format!("{text} ({})", here.say("best")) } else { text }
        })
        .collect();
    let name = here.say(SIZE);
    let mut chosen = sizes.iter().position(|size| *size == now.size).unwrap_or_default();
    row(ui, here, &name, "", |ui, _| {
        if one_of_said(ui, &name, &mut chosen, &names) {
            new.mode = fastest(&monitor.modes, sizes[chosen]);
        }
    });
    let mut rates: Vec<u32> =
        monitor.modes.iter().filter(|mode| mode.size == now.size).map(|mode| whole(mode.rate)).collect();
    rates.sort_unstable_by(|one, other| other.cmp(one));
    rates.dedup();
    let name = here.say(RATE);
    let names: Vec<String> = rates.iter().map(|rate| format!("{rate} Hz")).collect();
    let mut chosen = rates.iter().position(|rate| *rate == whole(now.rate)).unwrap_or_default();
    row(ui, here, &name, "", |ui, _| {
        if one_of_said(ui, &name, &mut chosen, &names) {
            let is_it = |mode: &Mode| mode.size == now.size && whole(mode.rate) == rates[chosen];
            new.mode = monitor.modes.iter().position(is_it);
        }
    });
}

/// Those that are on stand beside each other, and come first in the list.
fn order(ui: &mut Ui, here: &mut Here, new: &mut [Monitor], place: usize, used: usize) {
    let name = here.say(ORDER);
    row(ui, here, &name, "", |ui, here| {
        let (left, right) = (here.say("Further to the left"), here.say("Further to the right"));
        if place > 0 && ui.icon_button(Icon::ChevronLeft).tooltip(ui, &left).clicked {
            new.swap(place, place - 1);
        }
        if place + 1 < used && ui.icon_button(Icon::ChevronRight).tooltip(ui, &right).clicked {
            new.swap(place, place + 1);
        }
    });
}
