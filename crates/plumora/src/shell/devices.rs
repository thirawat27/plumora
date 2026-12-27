//! What the computer has beside a screen, a mouse and a keyboard, and what the desktop does with it.

use super::*;
use crate::bus::Notice;
use crate::system::cards::{self, SWITCH};
use crate::system::prints::{self, Need, Prints};
use crate::system::sensors::{self, SENSORS, Senses};
use crate::system::thunder::{self, BOLT, Thunder};
use crate::system::wires::{self, Facts};
use crate::system::{Hands, Pointers, asking};
use crate::worker::Teller;
use std::collections::HashSet;
use zbus::blocking::MessageIterator;

/// How long the light of a room stays as it is before the screen follows: a hand above the sensor is no night.
const PATIENCE: Duration = Duration::from_millis(1500);
/// How many jobs of the printers the panel shows, and how high each of them is.
const MOST_JOBS: usize = 3;
const JOB: f32 = 46.0;

#[derive(Default)]
pub struct Devices {
    /// What there is to point with. Nothing is known about it before somebody looks for a setting.
    pub(super) pointers: Option<Pointers>,
    /// The same with the sensors, Thunderbolt and the graphics cards, before the session has asked.
    senses: Option<Senses>,
    pub(super) thunder: Option<Vec<Thunder>>,
    has_thunder: Option<bool>,
    pub(super) cards: Option<Vec<cards::Card>>,
    /// The devices about which a message asks now.
    asked: HashSet<String>,
    teller: Option<Teller>,
    prints: Prints,
    /// Whether CUPS has promised to tell what changes.
    is_told: bool,
    pub(super) dim: Dim,
}

/// How much of the light that the person has set the room leaves.
#[derive(Default)]
pub(super) struct Dim {
    /// `None` while the screen has all of it.
    part: Option<f32>,
    lux: Option<f64>,
}

impl Dim {
    /// What the screen gets when the person wants `level`.
    pub(super) fn dimmed(&self, level: f32) -> f32 {
        (level * self.part.unwrap_or(1.0)).max(DARKEST.min(level))
    }

    /// What the person wants when the screen has `level`.
    pub(super) fn wanted(&self, level: f32) -> f32 {
        (level / self.part.unwrap_or(1.0)).min(1.0)
    }
}

/// What was wanted and what was written, for the next session: without it the screen would become darker
/// with each of them.
const DIMMED: &str = "dimmed";

/// How bright the screen is as the person has set it, whatever the room has made of it.
fn kept_level(text: &str, now: f32) -> Option<(f32, f32)> {
    let mut words = text.split_whitespace().map(|word| word.parse::<f32>().ok().filter(|part| *part <= 1.0));
    let (wanted, written) = (words.next()??, words.next()??);
    // Somebody else has changed it since.
    let is_ours = (written - now).abs() < 0.02 && written > 0.0 && written < wanted;
    is_ours.then_some((wanted, written / wanted))
}

impl Devices {
    /// Whether the session has found a sensor for that.
    pub(super) fn is_turning(&self) -> bool {
        self.senses.is_some_and(|senses| senses.turn.is_some())
    }

    /// Tells the shell something later, once the session has begun.
    pub(super) fn teller(&self) -> Option<Teller> {
        self.teller.clone()
    }
}

impl Shell {
    /// Reads what may have been plugged in since the last time, before its settings are shown or searched.
    pub(super) fn look_at_devices(&mut self) {
        self.devices.pointers = Some(Pointers::read());
    }

    /// Asks once what there is, and then hears what comes, goes and changes.
    pub fn start_devices(&mut self) {
        self.look_at_devices();
        self.worker.tell("pointers", Hands::follow_screens);
        if let Some(now) = self.brightness
            && let Some((wanted, part)) = kept(DIMMED).and_then(|text| kept_level(&text, now))
        {
            (self.brightness, self.devices.dim.part) = (Some(wanted), Some(part));
        }
        let teller = self.worker.teller();
        self.devices.teller = Some(teller.clone());
        std::thread::spawn(move || hear(&teller));
        self.follow_senses();
        self.look_at_cards();
        self.look_at_thunder();
        self.look_at_prints();
    }

    // ---- How the computer is held, and the light of the room

    /// Whether the screen can turn with the computer. Nobody turns one that has no glass to touch.
    pub(super) fn can_turn(&self) -> bool {
        let has_glass = self.devices.pointers.as_ref().is_none_or(|all| !all.glasses.is_empty());
        has_glass && self.devices.senses.is_none_or(|senses| senses.turn.is_some())
    }

    pub(super) fn can_dim(&self) -> bool {
        let is_known = self.devices.senses.is_some();
        !is_known || (self.brightness.is_some() && self.devices.senses.is_some_and(|all| all.light.is_some()))
    }

    /// Wakes the sensors for which there is use now, and lets the others sleep.
    pub(super) fn follow_senses(&mut self) {
        // A test has no computer around it.
        if self.devices.teller.is_none() {
            return;
        }
        // Without a glass to touch nobody holds the computer in another way.
        let has_glass = self.devices.pointers.as_ref().is_some_and(|all| !all.glasses.is_empty());
        let (turns, dims) = (self.style.turns && has_glass, self.style.dims);
        let ask = move || {
            sensors::want(turns, dims);
            let facts = wires::system_bus().and_then(|bus| wires::facts(bus, SENSORS));
            facts.map(|facts| sensors::senses(&facts)).unwrap_or_default()
        };
        self.worker.ask("sensors", ask, |shell, senses| {
            shell.devices.senses = Some(senses);
            shell.turn_screen();
            shell.devices.dim.lux = senses.light.flatten();
            shell.follow_light();
        });
    }

    /// Turns the picture as the computer is held now.
    pub(super) fn turn_screen(&mut self) {
        let turn = self.devices.senses.and_then(|senses| senses.turn.flatten());
        // While somebody tries something with the screens, only that counts.
        let Some(turn) = turn.filter(|_| self.style.turns && self.can_turn() && !self.tries_screens()) else {
            return;
        };
        self.worker.ask(
            "turn",
            move || sensors::turn_screen(turn),
            |shell, screens| {
                if let Some(screens) = screens {
                    shell.take_screens(screens);
                }
            },
        );
    }

    pub fn toggle_turning(&mut self) {
        if !self.can_turn() {
            return;
        }
        self.style.turns = !self.style.turns;
        self.style.keep();
        self.follow_senses();
        self.show_on_or_off(icons::ROTATE_LEFT, self.say(Word::TurnsItself).to_string(), self.style.turns);
    }

    /// The button in the panel that holds the picture as it is.
    pub(super) fn show_turning(&mut self, ui: &mut Ui, place: Rect) {
        let r = spot(ui, "turning", place, !self.style.turns);
        popups::named(ui, &r, self.say(Word::TurnsItself));
        let color = ui.surface.text();
        ui.painter().icon(place.center(), 19.0, icons::ROTATE_LEFT, color);
        if !self.style.turns {
            let mark = Rect::from_center_size(place.center() + vec2(8.0, 8.0), Vec2::splat(15.0));
            let (accent, white) = (ui.ctx.theme.accent, ui.ctx.theme.accent.contrasting());
            ui.painter().fill(mark, Corners::Capsule, accent);
            ui.painter().icon(mark.center(), 9.0, icons::LOCK_SOLID, white);
        }
        if r.clicked {
            self.style.turns = !self.style.turns;
            self.style.keep();
            self.follow_senses();
        }
    }

    /// The light has changed: waits whether it stays so, and then makes the screen fit.
    fn feel_light(&mut self, lux: f64) {
        self.devices.dim.lux = Some(lux);
        if !self.worker.is_busy("room") {
            self.worker.ask("room", || std::thread::sleep(PATIENCE), |shell, ()| shell.follow_light());
        }
    }

    pub(super) fn follow_light(&mut self) {
        let Some(level) = self.brightness else { return };
        let dim = &self.devices.dim;
        let part = dim.lux.filter(|_| self.style.dims).map(sensors::share_of_light);
        let (before, now) = (dim.part.unwrap_or(1.0), part.unwrap_or(1.0));
        if part.is_some() && !sensors::is_other_light(before, now) || part.is_none() && dim.part.is_none() {
            return;
        }
        let from = dim.dimmed(level);
        self.devices.dim.part = part;
        let to = self.devices.dim.dimmed(level);
        self.keep_dimmed(level, to);
        self.worker.tell("brightness", move || {
            const STEPS: usize = 8;
            for step in 1..=STEPS {
                give_light(from + (to - from) * step as f32 / STEPS as f32);
                std::thread::sleep(Duration::from_millis(40));
            }
        });
    }

    fn keep_dimmed(&self, wanted: f32, written: f32) {
        // Without a room that says something the file is empty.
        let text = self.devices.dim.part.map(|_| format!("{wanted:.3} {written:.3}\n")).unwrap_or_default();
        self.worker.tell("dimmed", move || keep(DIMMED, &text));
    }

    /// The person has set the light, and the room takes its part of that.
    pub(super) fn light_for(&self, level: f32) -> f32 {
        let written = self.devices.dim.dimmed(level);
        if self.devices.dim.part.is_some() {
            self.keep_dimmed(level, written);
        }
        written
    }

    /// The screen has this light now. What the room has made of it is no wish of the person.
    pub(super) fn see_light(&mut self, now: Option<f32>) {
        let expected = self.brightness.map(|level| self.devices.dim.dimmed(level));
        let is_ours = expected.zip(now).is_some_and(|(expected, now)| (expected - now).abs() < 0.02);
        if !is_ours {
            self.brightness = now.map(|now| self.devices.dim.wanted(now));
        }
    }

    // ---- Graphics cards

    pub(super) fn look_at_cards(&mut self) {
        let ask = || wires::system_bus().map(cards::cards).unwrap_or_default();
        self.worker.ask("cards", ask, |shell, cards| shell.devices.cards = Some(cards));
    }

    /// The faster card than the one that draws the desktop, if there is one.
    pub(super) fn fast_card(&self) -> Option<&cards::Card> {
        cards::fast_card(self.devices.cards.as_deref().unwrap_or_default())
    }

    // ---- Thunderbolt

    pub(super) fn has_thunder(&self) -> bool {
        self.devices.has_thunder.unwrap_or(true)
    }

    pub(super) fn look_at_thunder(&mut self) {
        self.worker.ask(
            "thunder",
            || (wires::system_bus().and_then(thunder::devices), thunder::is_there()),
            |shell, (devices, is_there)| {
                let has_some = devices.as_ref().is_some_and(|all| is_there || !all.is_empty());
                shell.devices.has_thunder = Some(has_some);
                shell.devices.thunder = devices;
                shell.ask_about_thunder();
            },
        );
    }

    /// Asks about every device that nobody has seen here before, and takes the question back when it goes.
    fn ask_about_thunder(&mut self) {
        let all = self.devices.thunder.clone().unwrap_or_default();
        let is_new = |uid: &String| all.iter().any(|device| device.uid == *uid && device.is_new());
        for gone in self.devices.asked.extract_if(|uid| !is_new(uid)) {
            std::thread::spawn(move || asking::take_back(&question(&gone)));
        }
        let Some(teller) = self.devices.teller.clone() else { return };
        for device in all.into_iter().filter(Thunder::is_new) {
            if !self.devices.asked.insert(device.uid.clone()) {
                continue;
            }
            let [title, note, once, always] =
                [Word::ThunderNew, Word::ThunderNote, Word::AllowOnce, Word::AllowAlways]
                    .map(|word| self.say(word));
            let (teller, text) = (teller.clone(), format!("{}\n{note}", device.name));
            std::thread::spawn(move || {
                let notice = Notice {
                    program: "thunderbolt",
                    icon: "drive-removable-media",
                    title,
                    text: &text,
                    actions: vec![("default", title), ("once", once), ("always", always)],
                    category: "device.added",
                    stays: true,
                    ..Default::default()
                };
                match asking::ask(&question(&device.uid), &notice).as_deref() {
                    Some(way @ ("once" | "always")) => let_in(&device, way == "always", &teller),
                    Some(_) => _ = teller.tell(|shell| shell.show_settings(Page::Thunderbolt)),
                    None => {}
                }
            });
        }
    }

    /// Lets a device of the list in, once or always, or forgets it.
    pub(super) fn answer_thunder(&mut self, index: usize, answer: Answer) {
        let device = self.devices.thunder.as_ref().and_then(|all| all.get(index)).cloned();
        let (Some(device), Some(teller)) = (device, self.devices.teller.clone()) else { return };
        // The system may ask for the password first.
        std::thread::spawn(move || match answer {
            Answer::Once | Answer::Always => let_in(&device, answer == Answer::Always, &teller),
            Answer::Forget => tell_thunder(thunder::forget(&device), &teller),
        });
    }

    // ---- Printers

    pub(super) fn look_at_prints(&mut self) {
        let is_told = self.devices.is_told;
        let ask = move || {
            // First this, so that nothing happens between the two.
            let is_told = is_told
                || prints::is_there()
                    && prints::listen()
                        .inspect_err(|error| eprintln!("the printers are quiet: {error}"))
                        .is_ok();
            (is_told, prints::prints().unwrap_or_default())
        };
        self.worker.ask("prints", ask, |shell, (is_told, prints)| {
            shell.devices.is_told = is_told;
            let before = shell.prints_height();
            shell.devices.prints = prints;
            shell.media.resized |= before != shell.prints_height();
        });
    }

    /// Whether something is printed or waits for that, so that the bar shows it.
    pub(super) fn prints_something(&self) -> bool {
        !self.devices.prints.jobs.is_empty()
    }

    pub(super) fn show_print_sign(&mut self, ui: &mut Ui, place: Rect) {
        let need = self.devices.prints.need();
        let r = spot(ui, "prints", place, false);
        popups::named(ui, &r, self.say(need.map_or(Word::IsPrinting, word_of)));
        let (icon, color) = match need {
            Some(_) => (icons::PRINT_ALERT, ui.ctx.theme.warning),
            None => (icons::PRINT, ui.surface.text()),
        };
        ui.painter().icon(place.center(), 19.0, icon, color);
        if r.clicked {
            self.toggle(View::Quick);
        }
    }

    /// How many of the jobs are shown: on a low screen the first one leaves the calendar its room.
    fn shown_jobs(&self) -> usize {
        let count = self.devices.prints.jobs.len().min(MOST_JOBS);
        let usual = if self.brightness.is_some() { 670.0 } else { 626.0 };
        // The card of what plays is there too, and can be larger.
        let card = if self.has_card() { 100.0 } else { 0.0 };
        let all = usual + self.height_of_watchers() + card + JOB * count as f32 + 10.0 + 2.0 * MARGIN;
        if self.screen.1 as f32 - BAR_ZONE >= all { count } else { count.min(1) }
    }

    pub(super) fn prints_height(&self) -> f32 {
        let count = self.shown_jobs();
        if count > 0 { JOB * count as f32 + 10.0 } else { 0.0 }
    }

    /// What is on its way to the paper, with what a printer needs for it, and a button that ends it.
    pub(super) fn show_prints(&mut self, ui: &mut Ui, area: Rect, top: f32) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let warning = ui.ctx.theme.warning;
        let prints = &self.devices.prints;
        let shown = self.shown_jobs();
        let more = prints.jobs.len().saturating_sub(shown);
        let mut ended = None;
        for (index, job) in prints.jobs.iter().take(shown).enumerate() {
            let row = rect(area.min.x, top + 10.0 + JOB * index as f32, area.width(), JOB - 6.0);
            let ground = ui.surface.fill().fade(0.6);
            ui.painter().fill(row, 10.0, ground);
            let need = prints.printer_of(job).and_then(|printer| printer.need);
            let sign = self.turn(row, rect(row.min.x + 10.0, row.min.y, 20.0, row.height()));
            let (icon, ink) =
                if need.is_some() { (icons::PRINT_ALERT, warning) } else { (icons::PRINT, color) };
            ui.painter().icon(sign.center(), 18.0, icon, ink);
            let text =
                |top: f32| self.turn(row, rect(row.min.x + 42.0, row.min.y + top, row.width() - 84.0, 18.0));
            let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
            // Some programs give no name to what they print.
            let name = if job.name.is_empty() { &job.printer } else { &job.name };
            self.write(ui, text(3.0), name, bold, color);
            let usual = if job.is_printing { Word::IsPrinting } else { Word::WaitsToPrint };
            let mut state = self.say(need.map_or(usual, word_of)).to_string();
            if more > 0 && index + 1 == shown {
                state = format!("{state} · +{more}");
            }
            self.write(ui, text(20.0), &state, TextStyle::new(12.0).max_lines(1), quiet);
            let place = self.turn(row, rect(row.max.x - 36.0, row.min.y + 4.0, 32.0, 32.0));
            let r = spot(ui, ("end print", job.number), place, false);
            popups::named(ui, &r, &format!("{}: {name}", self.say(Word::Cancel)));
            ui.painter().icon(place.center(), 16.0, icons::CLOSE, color);
            if r.clicked {
                ended = Some(job.number);
            }
        }
        if let Some(number) = ended {
            self.worker.ask(
                "end print",
                move || prints::cancel(number),
                |shell, done| {
                    if let Err(error) = done {
                        eprintln!("it is printed all the same: {error}");
                    }
                    shell.look_at_prints();
                },
            );
        }
    }
}

/// What somebody says about a device that wants in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Answer {
    Once,
    Always,
    Forget,
}

/// The name under which a message asks about it.
fn question(uid: &str) -> String {
    format!("thunder {uid}")
}

fn let_in(device: &Thunder, always: bool, teller: &Teller) {
    tell_thunder(thunder::allow(device, always), teller);
}

fn tell_thunder(done: zbus::Result<()>, teller: &Teller) {
    if let Err(error) = done {
        eprintln!("the Thunderbolt device stays as it is: {error}");
    }
    teller.tell(Shell::look_at_thunder);
}

pub(super) fn give_light(level: f32) {
    apps::call(&["brightnessctl", "--quiet", "set", &format!("{:.1}%", level * 100.0)]);
}

fn word_of(need: Need) -> Word {
    match need {
        Need::Paper => Word::NoPaper,
        Need::Jam => Word::PaperJam,
        Need::Ink => Word::NoInk,
        Need::Cover => Word::CoverOpen,
        Need::Away => Word::PrinterAway,
        Need::Help => Word::PrinterHelp,
        Need::Paused => Word::PrinterRests,
        Need::InkSoon => Word::InkSoonOut,
    }
}

/// Waits for what the services of the system say, as long as the desktop runs. It asks nothing itself: the
/// answers would come after what waits here.
fn hear(teller: &Teller) {
    let Some(bus) = wires::system_bus() else { return };
    let signals = MessageIterator::from(bus);
    let names = [SENSORS[0], BOLT[0], SWITCH[0]];
    for name in names {
        wires::listen_to(
            bus,
            &format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{name}'"),
        );
    }
    wires::listen_to(bus, &format!("type='signal',sender='{}',path='{}'", SENSORS[0], SENSORS[1]));
    wires::listen_to(bus, &format!("type='signal',sender='{}',path_namespace='{}'", BOLT[0], BOLT[1]));
    wires::listen_to(bus, prints::NEWS);
    let mut sensor = wires::owner(bus, SENSORS[0]).unwrap_or_default();
    let mut light = None;
    for message in signals.flatten() {
        let head = message.header();
        let (Some(member), Some(sender)) = (head.member(), head.sender()) else { continue };
        let is_heard = match member.as_str() {
            "NameOwnerChanged" if sender.as_str() == "org.freedesktop.DBus" => {
                let Ok((name, _, owner)) = message.body().deserialize::<(String, String, String)>() else {
                    continue;
                };
                if name == SENSORS[0] {
                    (sensor, light) = (owner, None);
                    teller.tell(Shell::follow_senses)
                } else if name == SWITCH[0] {
                    teller.tell(Shell::look_at_cards)
                } else {
                    // Bolt ends when it has nothing to do. What it said stays right.
                    owner.is_empty() || teller.tell(Shell::look_at_thunder)
                }
            }
            "PropertiesChanged" if sender.as_str() == sensor => {
                let body = message.body();
                let Ok((_, facts, _)) = body.deserialize::<(String, Facts, Vec<String>)>() else { continue };
                feel(teller, &facts, &mut light)
            }
            _ if head.path().is_some_and(|path| path.as_str().starts_with(BOLT[1])) => {
                teller.tell(Shell::look_at_thunder)
            }
            _ if head.interface().is_some_and(|name| name.as_str() == prints::INTERFACE) => {
                teller.tell(Shell::look_at_prints)
            }
            _ => true,
        };
        if !is_heard {
            return;
        }
    }
}

/// Tells what is new about how the computer is held and about the light. A sensor says something several times
/// in a second: the desktop only hears of what one can see.
fn feel(teller: &Teller, facts: &Facts, before: &mut Option<f32>) -> bool {
    if sensors::has_other_sensors(facts) {
        return teller.tell(Shell::follow_senses);
    }
    if let Some(turn) = sensors::turn(facts) {
        return teller.tell(move |shell| {
            if let Some(Senses { turn: Some(now), .. }) = &mut shell.devices.senses {
                *now = Some(turn);
                shell.turn_screen();
            }
        });
    }
    let Some(lux) = sensors::light(facts) else { return true };
    let part = sensors::share_of_light(lux);
    if before.is_some_and(|before| (before - part).abs() < 0.03) {
        return true;
    }
    *before = Some(part);
    teller.tell(move |shell| {
        if shell.devices.senses.is_some_and(|senses| senses.light.is_some()) {
            shell.feel_light(lux);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_never_changes_what_the_person_has_set() {
        let mut shell = Shell { brightness: Some(0.8), ..Default::default() };
        shell.devices.dim.part = Some(0.5);
        // What was written is read again, a little beside it.
        shell.see_light(Some(0.396));
        assert_eq!(shell.brightness, Some(0.8));
        // A key makes it brighter, also in this room.
        shell.see_light(Some(0.45));
        assert_eq!(shell.brightness, Some(0.9));
        shell.see_light(Some(0.9));
        assert_eq!(shell.brightness, Some(1.0));
        assert!(shell.devices.dim.dimmed(0.06) >= DARKEST);
        assert!(shell.devices.dim.dimmed(0.02) <= 0.02);
    }

    #[test]
    fn the_next_session_knows_what_was_wanted() {
        assert_eq!(kept_level("0.800 0.400\n", 0.41), Some((0.8, 0.5)));
        for (text, now) in
            [("0.8 0.4", 0.6), ("", 0.5), ("0.8", 0.8), ("NaN 0.4", 0.4), ("x y", 0.4), ("9 0.4", 0.4)]
        {
            assert_eq!(kept_level(text, now), None, "{text}");
        }
    }
}
