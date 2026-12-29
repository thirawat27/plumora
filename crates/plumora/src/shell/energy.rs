//! What keeps the computer awake, what the batteries still have, and what happens when that is almost nothing.

use super::*;
use crate::awake::{self, Asked, Asker};
use crate::bus::{self, Notice};
use crate::power::{self, CHARGED, Device, Kind, Light, Supply, Ways};
use crate::system;
use std::time::Instant;

/// What the cup takes of the bar.
pub(super) const WIDTH: f32 = BUTTON + 4.0;

/// How full the battery is, in percent, when the person hears what will happen, and when it happens.
const ALMOST: u32 = 5;
const LAST: u32 = 3;
/// The time to find the cable then.
const GRACE: Duration = Duration::from_secs(30);
/// Whoever wakes the computer without a cable can work for so long before it happens again.
const AGAIN: Duration = Duration::from_secs(300);

/// How long to stay awake, in minutes, by the names for programs. 0 is until it is turned off.
pub(super) const TIMES: [Option<u32>; 5] = [None, Some(30), Some(60), Some(120), Some(0)];

/// What happens with an empty battery: for the settings, for people and for the system.
type End = (&'static str, Word, &'static str);
pub(super) const ENDS: [End; 4] = [
    ("sleep", Word::Sleep, "systemctl suspend"),
    ("hibernate", Word::Hibernate, "systemctl hibernate || systemctl suspend"),
    ("poweroff", Word::ShutDown, "systemctl poweroff"),
    ("nothing", Word::Nothing, ""),
];
const HIBERNATE: usize = 1;
const SHUT_DOWN: usize = 2;

/// The person wants the computer to stay awake.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Awake {
    /// One of `TIMES`.
    length: u32,
    /// In seconds since 1970, so that the time in which the computer slept counts too.
    end: Option<u64>,
}

#[derive(Default)]
pub(super) struct Energy {
    /// What UPower says, if it is there.
    supply: Option<Supply>,
    /// Whether the computer lives from its battery.
    drains: bool,
    /// The light below the keys, if they have one.
    pub(super) light: Option<Light>,
    pub(super) ways: Ways,
    powers: Vec<Power>,
    /// Whether the panel shows all this in the place of the calendar.
    pub(super) is_open: bool,
    awake: Option<Awake>,
    table: awake::Table,
    asked: Asked,
    /// Whether it is time to sleep, and only a program is in the way.
    is_late: bool,
    /// The devices whose low battery was told.
    told: Vec<String>,
    danger: Danger,
}

/// How far the end of the battery has come.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Danger {
    #[default]
    None,
    /// The person knows.
    Told,
    /// It happens when the grace is over.
    Counts(Instant),
    /// It has happened, and the battery still drains.
    Over(Instant),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Warn,
    Count,
    End,
}

impl Danger {
    /// What comes next with such a battery, and what has to be done for it.
    fn next(self, level: Option<u32>, acts: bool, now: Instant) -> (Self, Option<Step>) {
        let Some(level) = level.filter(|level| *level <= ALMOST) else { return (Self::None, None) };
        let ends = acts && level <= LAST;
        match self {
            Self::None | Self::Told if ends => (Self::Counts(now), Some(Step::Count)),
            Self::None => (Self::Told, Some(Step::Warn)),
            Self::Counts(_) if !ends => (Self::Told, None),
            Self::Counts(since) if now >= since + GRACE => (Self::Over(now), Some(Step::End)),
            Self::Over(since) if ends && now >= since + AGAIN => (Self::Counts(now), Some(Step::Count)),
            // Now it is not to end any more. Whoever stayed here would be asked again without a rest.
            Self::Over(since) if now >= since + AGAIN => (Self::Told, None),
            same => (same, None),
        }
    }

    fn due(self) -> Option<Instant> {
        match self {
            Self::Counts(since) => Some(since + GRACE),
            Self::Over(since) => Some(since + AGAIN),
            _ => None,
        }
    }
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn awake_file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("undora-awake"))
}

/// The number of the compositor, which is another one in the next session.
fn session() -> String {
    std::env::var("LABWC_PID").unwrap_or_default()
}

fn read_awake(text: &str, session: &str, now: u64) -> Option<Awake> {
    let mut words = text.split_whitespace();
    let (length, end) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    let is_ours = words.next().unwrap_or_default() == session && TIMES.contains(&Some(length));
    let end = (length > 0).then_some(end);
    // A clock that was set back must not make a long time out of a short one.
    let is_right = end.is_none_or(|end| end > now && end - now <= u64::from(length) * 60);
    (is_ours && is_right).then_some(Awake { length, end })
}

fn kept_awake() -> Option<Awake> {
    read_awake(&std::fs::read_to_string(awake_file()?).ok()?, &session(), seconds())
}

fn place_of(awake: Option<Awake>) -> usize {
    TIMES.iter().position(|length| *length == awake.map(|awake| awake.length)).unwrap_or(0)
}

/// The place in `TIMES`, for programs that ask without the desktop.
pub(super) fn awake_now() -> usize {
    place_of(kept_awake())
}

/// The place in `ENDS` that the person has chosen.
fn chosen_end() -> Option<usize> {
    let kept = kept("critical")?;
    ENDS.iter().position(|(name, ..)| *name == kept.trim())
}

/// What happens with an empty battery on a computer with these ways to sleep.
fn end_for(chosen: Option<usize>, ways: Ways, is_ups: bool) -> usize {
    match chosen {
        Some(other) if other != HIBERNATE => other,
        // The work is lost when the computer sleeps until nothing is left, but not on the disk.
        _ if ways.hibernate => HIBERNATE,
        _ if is_ups => SHUT_DOWN,
        _ => 0,
    }
}

pub(super) fn critical_end() -> usize {
    chosen_end().unwrap_or_else(|| end_for(None, power::ways(), power::has_only_ups()))
}

fn show(notice: &Notice) {
    if let Err(error) = bus::show(notice) {
        eprintln!("the message about a battery was not shown: {error}");
    }
}

impl Shell {
    /// Listens to UPower and to the programs from now on.
    pub fn start_energy(&mut self) {
        self.energy.awake = kept_awake();
        self.energy.drains = power::is_draining();
        self.ask_ways();
        power::watch(self.worker.teller());
        awake::serve(self.energy.table.clone(), self.worker.teller());
    }

    /// In which ways the computer can sleep now: that depends on the room on the disk.
    pub(super) fn ask_ways(&mut self) {
        self.worker.ask("ways", power::ways, |shell, ways| shell.energy.ways = ways);
    }

    /// Opens what belongs to the energy in the panel, or shuts it.
    pub(super) fn toggle_energy(&mut self) {
        if self.open != Some(View::Quick) {
            self.toggle(View::Quick);
            self.energy.is_open = false;
        }
        self.energy.is_open = !self.energy.is_open;
        if self.energy.is_open {
            self.worker.ask("powers", powers, |shell, powers| shell.energy.powers = powers);
        }
    }

    // ---- Staying awake

    pub(super) fn is_awake(&self) -> bool {
        self.energy.awake.is_some()
    }

    /// The place in `TIMES`.
    pub(super) fn awake_place(&self) -> usize {
        place_of(self.energy.awake)
    }

    pub(super) fn stay_awake(&mut self, place: usize) {
        let length = TIMES.get(place).copied().flatten();
        let end = |length: u32| (length > 0).then(|| seconds() + u64::from(length) * 60);
        self.energy.awake = length.map(|length| Awake { length, end: end(length) });
        let Some(file) = awake_file() else { return };
        let done = match self.energy.awake {
            Some(Awake { length, end }) => {
                std::fs::write(file, format!("{length} {} {}\n", end.unwrap_or(0), session()))
            }
            None => std::fs::remove_file(file).or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(error),
            }),
        };
        if let Err(error) = done {
            eprintln!("whether the computer stays awake was not kept: {error}");
        }
    }

    /// Whether the screen stays on, for the compositor.
    pub fn keeps_screen(&self) -> bool {
        self.is_awake() || self.energy.asked.screen
    }

    /// A program asks for something else now.
    pub fn take_asked(&mut self) {
        self.energy.asked = self.energy.table.now();
        if self.energy.is_late && !self.energy.asked.work {
            self.energy.is_late = false;
            run(&["systemctl", "suspend"]);
        }
    }

    /// What swayidle says: that nobody is there for some time, or that somebody has come back.
    pub fn idle(&mut self, what: &str) {
        match what {
            "dim" => self.dimmed = true,
            // A copy that takes an hour ends first. What was asked while the desktop was busy counts too.
            "sleep" => {
                self.energy.is_late = true;
                self.take_asked();
            }
            _ => (self.dimmed, self.energy.is_late) = (false, false),
        }
    }

    pub fn tell_locked(&mut self, on: bool) {
        let was_locked = std::mem::replace(&mut self.is_locked, on);
        if was_locked && !on {
            self.say_aloud(self.say(Word::ScreenOpen));
        }
        if !on {
            // It has waited, or its time is over.
            self.be_asked_for_network();
        }
        let table = self.energy.table.clone();
        self.worker.tell("locked", move || table.tell_locked(on));
    }

    // ---- The batteries

    /// What UPower says now, or that it is gone.
    pub fn take_supply(&mut self, now: Option<Supply>) {
        let before = self.battery;
        let own = &mut self.energy;
        own.supply = now;
        let Some(supply) = &own.supply else {
            own.light = None;
            // The next look at the computer finds the battery.
            self.looked = None;
            return;
        };
        self.battery = supply.battery;
        if !self.worker.is_busy("keys") {
            own.light = supply.light;
        }
        let drains = supply.drains;
        self.tell_devices();
        self.follow_battery(before, drains);
    }

    pub(super) fn is_on_battery(&self) -> bool {
        self.energy.drains
    }

    fn has_only_ups(&self) -> bool {
        self.energy.supply.as_ref().is_some_and(|supply| supply.is_ups)
    }

    /// Whether nobody tells by itself how full the battery is.
    pub(super) fn asks_battery(&self) -> bool {
        self.energy.supply.is_none()
    }

    /// The battery has changed, or the cable.
    pub(super) fn follow_battery(&mut self, before: Option<(u32, bool)>, drains: bool) {
        self.save_energy(drains);
        if is_warning_due(before, self.battery) {
            self.warn(Word::BatteryLow, self.say(Word::PlugIn).to_string());
        }
        if std::mem::replace(&mut self.energy.drains, drains) != drains {
            system::follow_idle(drains);
            // The time begins anew.
            self.dimmed = false;
        }
        self.follow_danger();
    }

    /// In a lane of its own, so that nobody who draws waits for the bus.
    fn warn(&self, title: Word, text: String) {
        let title = self.say(title);
        self.worker.tell("battery", move || {
            show(&Notice {
                program: "battery",
                icon: "battery-low",
                title,
                text: &text,
                urgency: 2,
                ..Default::default()
            });
        });
    }

    fn follow_danger(&mut self) {
        let level = self.battery.map(|(level, _)| level).filter(|_| self.energy.drains);
        // What the person has chosen is in a file, which is only read when it matters.
        if level.is_none_or(|level| level > ALMOST) {
            self.energy.danger = Danger::None;
            return;
        }
        let (_, word, command) = ENDS[end_for(chosen_end(), self.energy.ways, self.has_only_ups())];
        let (danger, step) = self.energy.danger.next(level, !command.is_empty(), Instant::now());
        self.energy.danger = danger;
        let plug = self.say(Word::PlugIn);
        match step {
            Some(Step::Warn) if command.is_empty() => self.warn(Word::BatteryLow, plug.to_string()),
            Some(Step::Warn) => {
                self.warn(Word::BatteryLow, format!("{plug} {LAST}% → {}", self.say(word)));
            }
            Some(Step::Count) => {
                let text = format!("{plug} {} s → {}", GRACE.as_secs(), self.say(word));
                self.warn(Word::BatteryLow, text);
            }
            Some(Step::End) => run(&["sh", "-c", command]),
            None => {}
        }
    }

    /// Tells once when the battery of a mouse or a headset is low.
    fn tell_devices(&mut self) {
        let Some(supply) = &self.energy.supply else { return };
        for device in low_devices(&supply.devices, &mut self.energy.told) {
            let text = format!("{} · {}%", self.name_of_device(device), device.level);
            let title = self.say(Word::BatteryLow);
            // Each in a lane of its own: two at once are two messages.
            self.worker.tell(&device.place, move || {
                show(&Notice {
                    program: "battery",
                    icon: "battery-low",
                    title,
                    text: &text,
                    urgency: 1,
                    ..Default::default()
                });
            });
        }
    }

    pub(super) fn devices(&self) -> &[Device] {
        self.energy.supply.as_ref().map_or(&[], |supply| &supply.devices)
    }

    pub(super) fn name_of_device(&self, device: &Device) -> String {
        if !device.name.is_empty() {
            return device.name.clone();
        }
        let word = match device.kind {
            Kind::Ups => return "UPS".to_string(),
            Kind::Mouse => Word::Mouse,
            Kind::Keyboard => Word::Keyboard,
            Kind::Phone => Word::Phones,
            _ => Word::Battery,
        };
        self.say(word).to_string()
    }

    // ---- The light below the keys

    pub(super) fn set_key_light(&mut self, part: f32) {
        let Some(light) = &mut self.energy.light else { return };
        let now = light.at(part);
        if std::mem::replace(&mut light.now, now) != now {
            self.worker.tell("keys", move || power::set_light(now));
        }
    }

    // ---- What is due

    /// When something of this is due, if nothing else happens.
    pub fn energy_due(&self) -> Option<Instant> {
        let own = &self.energy;
        let end = own.awake.and_then(|awake| awake.end);
        let end = end.map(|end| Instant::now() + Duration::from_secs(end.saturating_sub(seconds())));
        [end, own.asked.until, own.danger.due()].into_iter().flatten().min()
    }

    /// Does what is due. Returns whether that can be seen.
    pub fn follow_energy(&mut self) -> bool {
        let own = &self.energy;
        let is_awake_over = own.awake.and_then(|awake| awake.end).is_some_and(|end| end <= seconds());
        let is_request_over = own.asked.until.is_some_and(|until| until <= Instant::now());
        let is_in_danger = own.danger.due().is_some_and(|due| due <= Instant::now());
        if is_awake_over {
            self.stay_awake(0);
        }
        if is_request_over {
            self.take_asked();
        }
        if is_in_danger {
            self.follow_danger();
        }
        is_awake_over || is_request_over
    }

    // ---- How it looks

    /// How the computer uses its energy, and how much the battery still has.
    pub(super) fn energy_line(&self) -> String {
        if self.is_awake() {
            return self.say(Word::StayAwake).to_string();
        }
        let power = Power::ALL.iter().find(|(power, ..)| Some(*power) == self.power);
        let energy = self.say(power.map_or(Word::Missing, |(.., word)| *word));
        match self.battery {
            // A line begins in its own direction: a number in front would fall off its edge.
            Some((level, _)) if power.is_some() && self.language.starts_right() => {
                format!("{energy} · {level}%")
            }
            Some((level, _)) if power.is_some() => format!("{level}% · {energy}"),
            Some((level, _)) => format!("{level}%"),
            None => energy.to_string(),
        }
    }

    /// The cup on the bar, for as long as the person wants the computer to stay awake.
    pub(super) fn show_cup(&mut self, ui: &mut Ui, place: Rect) {
        let r = spot(ui, "awake", place, false);
        named(ui, &r, self.say(Word::StayAwake));
        let accent = ui.ctx.theme.accent;
        ui.painter().icon(place.center(), 19.0, icons::COFFEE, accent);
        if r.clicked {
            self.toggle_energy();
        }
    }

    /// The lengths, with the one that is on.
    fn times(&self) -> Vec<(String, bool)> {
        let now = self.awake_place();
        let name = |length: &Option<u32>| match length {
            None => self.say(Word::Off).to_string(),
            Some(0) => self.say(Word::On).to_string(),
            Some(minutes) => format!("{minutes} {}", self.say(Word::Minutes)),
        };
        TIMES.iter().enumerate().map(|(index, length)| (name(length), index == now)).collect()
    }

    pub(super) fn show_energy(&mut self, ui: &mut Ui, area: Rect) {
        let color = ui.surface.text();
        let back = self.turn(area, rect(area.min.x, area.min.y, 32.0, 32.0));
        let r = spot(ui, "back", back, false);
        named(ui, &r, self.say(Word::Back));
        let turned = self.language.starts_right();
        ui.painter().icon(
            back.center(),
            17.0,
            if turned { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT },
            color,
        );
        if r.clicked {
            self.energy.is_open = false;
        }
        let title = self.turn(area, rect(area.min.x + 38.0, area.min.y, area.width() - 110.0, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, self.say(Word::Power), bold, color);
        // The rest is on its page.
        let way = self.turn(area, rect(area.max.x - 34.0, area.min.y, 32.0, 32.0));
        let r = spot(ui, "energy settings", way, false);
        named(ui, &r, self.say(Word::Settings));
        ui.painter().icon(way.center(), 17.0, icons::GEAR, color);
        if r.clicked {
            self.toggle(View::Settings);
            self.turn_to(Page::Power);
            return;
        }
        let list = Rect::from_min_max(area.min + vec2(0.0, 38.0), area.max);
        let high = self.energy_height();
        ui.at(Id::new("energy"), list, |ui| {
            roll(ui, &Scroll::vertical(), list.height(), |ui| {
                let place = ui.allocate(vec2(ui.available_width(), high));
                // The bar for scrolling stands beside them.
                let beside = if high > list.height() { 10.0 } else { 0.0 };
                self.energy_parts(ui, rect(place.min.x, place.min.y, place.width() - beside, high));
            });
        });
    }

    fn energy_height(&self) -> f32 {
        let own = &self.energy;
        let mut high = HEAD + CHOICE + if self.awake_end().is_some() { NOTE } else { 0.0 };
        high += own.asked.askers.len() as f32 * LINE;
        if !own.powers.is_empty() {
            high += HEAD + CHOICE;
        }
        if own.light.is_some() {
            high += CHOICE;
        }
        if !self.devices().is_empty() {
            high += HEAD + self.devices().len() as f32 * LINE;
        }
        high
    }

    /// Until when, on the clock of the person.
    fn awake_end(&self) -> Option<String> {
        let end = self.energy.awake?.end?;
        let time = Now::at(end as i64 + clock::offset()).time(self.style.half_days);
        Some(self.say(Word::Until).replace("{}", &time))
    }

    fn head(&self, ui: &mut Ui, area: Rect, top: &mut f32, word: Word) {
        let place = self.turn(area, rect(area.min.x + 2.0, *top, area.width() - 4.0, HEAD - 4.0));
        let (style, quiet) = (TextStyle::new(12.0).weight(Weight::Bold).max_lines(1), ui.surface.secondary());
        self.label(ui, place, self.say(word), style, quiet);
        *top += HEAD;
    }

    fn energy_parts(&mut self, ui: &mut Ui, area: Rect) {
        let mut top = area.min.y;
        let choice = |top: f32| rect(area.min.x, top, area.width(), CHOICE - 10.0);
        let quiet = ui.surface.secondary();

        self.head(ui, area, &mut top, Word::StayAwake);
        if let Some(index) = self.one_of(ui, choice(top), "awake", &self.times()) {
            self.stay_awake(index);
        }
        top += CHOICE;
        if let Some(end) = self.awake_end() {
            let place = self.turn(area, rect(area.min.x + 2.0, top - 6.0, area.width() - 4.0, NOTE));
            self.write(ui, place, &end, TextStyle::new(12.0).max_lines(1), quiet);
            top += NOTE;
        }
        for asker in self.energy.asked.askers.clone() {
            self.show_asker(ui, rect(area.min.x, top, area.width(), LINE - 6.0), &asker);
            top += LINE;
        }

        if !self.energy.powers.is_empty() {
            self.head(ui, area, &mut top, Word::Power);
            let there = Power::ALL.iter().filter(|(power, ..)| self.energy.powers.contains(power));
            let there: Vec<_> = there.collect();
            let names: Vec<_> = there
                .iter()
                .map(|(power, _, word)| (self.say(*word).to_string(), Some(*power) == self.power))
                .collect();
            if let Some(index) = self.one_of(ui, choice(top), "powers", &names) {
                self.set_power(there[index].0);
            }
            top += CHOICE;
        }

        if let Some(light) = self.energy.light {
            let sign = self.turn(area, rect(area.min.x, top, 36.0, CHOICE - 10.0));
            let color = ui.surface.text();
            ui.painter().icon(sign.center(), 19.0, icons::KEYBOARD, color);
            let place = self.turn(area, rect(area.min.x + 44.0, top, area.width() - 48.0, CHOICE - 10.0));
            let (mut part, label) = (light.part(), self.say(Word::KeyLight));
            ui.at(Id::new("keys"), place, |ui| ui.add(Slider::new(label, &mut part, 0.0..=1.0)));
            if part != light.part() {
                self.set_key_light(part);
            }
            top += CHOICE;
        }

        if !self.devices().is_empty() {
            self.head(ui, area, &mut top, Word::Battery);
            for device in self.devices().to_vec() {
                self.show_device(ui, rect(area.min.x, top, area.width(), LINE - 6.0), &device);
                top += LINE;
            }
        }
    }

    /// A program that keeps the computer awake. A click refuses that, or lets it again.
    fn show_asker(&mut self, ui: &mut Ui, row: Rect, asker: &Asker) {
        let ground = ui.surface.fill().fade(0.6);
        ui.painter().fill(row, 10.0, ground);
        let r = spot(ui, ("asker", asker.process), row, false);
        is_a(ui, &r, Role::Switch, |node| node.toggled(asker.allowed));
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let sign = self.turn(row, rect(row.min.x + 10.0, row.min.y, 22.0, row.height()));
        ui.painter().icon(
            sign.center(),
            18.0,
            if asker.allowed { icons::COFFEE } else { icons::COFFEE_OFF },
            color,
        );
        let text = |top: f32, high: f32| {
            self.turn(row, rect(row.min.x + 42.0, row.min.y + top, row.width() - 104.0, high))
        };
        let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        if asker.reason.is_empty() {
            self.write(ui, text(0.0, row.height()), &asker.name, bold, color);
        } else {
            self.write(ui, text(3.0, 19.0), &asker.name, bold, color);
            self.write(ui, text(22.0, 17.0), &asker.reason, TextStyle::new(12.0).max_lines(1), quiet);
        }
        let place = self.turn(row, rect(row.max.x - 54.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, place, asker.allowed);
        if r.clicked {
            self.energy.table.allow(asker.process, !asker.allowed);
            self.take_asked();
        }
    }

    fn show_device(&self, ui: &mut Ui, row: Rect, device: &Device) {
        let color = ui.surface.text();
        let sign = self.turn(row, rect(row.min.x + 10.0, row.min.y, 22.0, row.height()));
        ui.painter().icon(sign.center(), 19.0, sign_of(device.kind), color);
        let text = self.turn(row, rect(row.min.x + 42.0, row.min.y, row.width() - 134.0, row.height()));
        self.write(ui, text, &self.name_of_device(device), TextStyle::new(13.0).max_lines(1), color);
        let level = self.turn(row, rect(row.max.x - 88.0, row.min.y, 46.0, row.height()));
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, level, &format!("{}%", device.level), TextStyle::new(12.5).max_lines(1), color, side);
        let place = self.turn(row, rect(row.max.x - 36.0, row.min.y, 26.0, row.height()));
        show_battery(ui, place, device.level, device.charging);
    }
}

/// The parts of the panel, from above to below.
const HEAD: f32 = 26.0;
const CHOICE: f32 = 42.0;
const NOTE: f32 = 20.0;
const LINE: f32 = 48.0;

fn sign_of(kind: Kind) -> Icon {
    match kind {
        Kind::Computer => icons::LAPTOP,
        Kind::Ups => icons::PLUG,
        Kind::Mouse => icons::MOUSE,
        Kind::Keyboard => icons::KEYBOARD,
        Kind::Phone => icons::PHONE,
        Kind::Tablet => icons::TABLET,
        Kind::Game => icons::GAMEPAD,
        Kind::Pen => icons::PEN,
        Kind::Headset => icons::HEADSET,
        Kind::Speaker => icons::SPEAKER,
        Kind::Other => icons::BATTERY,
    }
}

/// The drawing of a device, for the settings.
pub(super) fn drawing_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Mouse => "mouse",
        Kind::Keyboard => "keyboard",
        Kind::Phone => "phone",
        Kind::Tablet | Kind::Pen => "tablet",
        Kind::Game => "games",
        Kind::Headset => "headphones",
        Kind::Speaker => "sound",
        Kind::Computer | Kind::Ups | Kind::Other => "energy",
    }
}

/// Those that have become low since they were told last.
fn low_devices<'a>(devices: &'a [Device], told: &mut Vec<String>) -> Vec<&'a Device> {
    /// Some devices are another one after each start.
    const MOST: usize = 64;
    let is_well = |device: &Device| device.charging || device.level >= CHARGED;
    told.retain(|place| !devices.iter().any(|device| device.place == *place && is_well(device)));
    let is_new =
        |device: &&Device| device.level <= power::LOW && !device.charging && !told.contains(&device.place);
    let low: Vec<&Device> = devices.iter().filter(is_new).collect();
    told.extend(low.iter().map(|device| device.place.clone()));
    told.drain(..told.len().saturating_sub(MOST));
    low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_battery_ends_the_work_once() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut danger = Danger::None;
        let mut step = |level: Option<u32>, seconds: u64| {
            let (next, step) = danger.next(level, true, at(seconds));
            danger = next;
            step
        };
        assert_eq!([step(Some(6), 0), step(Some(5), 1), step(Some(4), 2)], [None, Some(Step::Warn), None]);
        assert_eq!([step(Some(3), 10), step(Some(3), 39)], [Some(Step::Count), None]);
        assert_eq!([step(Some(3), 40), step(Some(2), 41)], [Some(Step::End), None]);
        // Somebody has woken the computer without a cable.
        assert_eq!([step(Some(2), 339), step(Some(2), 340)], [None, Some(Step::Count)]);
        // The cable comes in time.
        assert_eq!([step(None, 350), step(Some(3), 351)], [None, Some(Step::Count)]);
    }

    #[test]
    fn nothing_happens_if_the_person_wants_that() {
        let now = Instant::now();
        assert_eq!(Danger::None.next(Some(2), false, now), (Danger::Told, Some(Step::Warn)));
        assert_eq!(Danger::Told.next(Some(1), false, now), (Danger::Told, None));
        // Also in the last moment.
        assert_eq!(Danger::Counts(now).next(Some(1), false, now + GRACE), (Danger::Told, None));
    }

    #[test]
    fn the_end_is_one_that_the_computer_can() {
        let (none, all) = (Ways::default(), Ways { hibernate: true, later: true });
        let end = |chosen: Option<usize>, ways: Ways| end_for(chosen, ways, false);
        assert_eq!([end(None, none), end(None, all)], [0, HIBERNATE]);
        assert_eq!([end(Some(HIBERNATE), none), end(Some(HIBERNATE), all)], [0, HIBERNATE]);
        assert_eq!([end(Some(2), all), end(Some(3), none)], [2, 3]);
        // A computer that sleeps loses its work with the UPS.
        assert_eq!([end_for(None, none, true), end_for(None, all, true)], [SHUT_DOWN, HIBERNATE]);
        assert_eq!([end_for(Some(0), none, true), end_for(Some(HIBERNATE), none, true)], [0, SHUT_DOWN]);
    }

    #[test]
    fn a_low_device_is_told_once() {
        let device = |level: u32, charging: bool| Device {
            place: "/mouse".to_string(),
            kind: Kind::Mouse,
            name: String::new(),
            level,
            charging,
        };
        let mut told = Vec::new();
        let mut count = |devices: &[Device]| low_devices(devices, &mut told).len();
        assert_eq!([count(&[device(11, false)]), count(&[device(10, false)])], [0, 1]);
        // It sleeps, comes back, and goes up and down a little.
        assert_eq!([count(&[]), count(&[device(9, false)]), count(&[device(12, false)])], [0; 3]);
        assert_eq!(count(&[device(10, false)]), 0);
        assert_eq!([count(&[device(10, true)]), count(&[device(10, false)])], [0, 1]);
    }

    #[test]
    fn staying_awake_ends_with_the_session() {
        let read = |text: &str| read_awake(text, "77", 1000);
        assert_eq!(read("30 2800 77\n"), Some(Awake { length: 30, end: Some(2800) }));
        assert_eq!(read("0 0 77\n"), Some(Awake { length: 0, end: None }));
        // It is over, of another session, longer than possible, or nothing that this program writes.
        for text in ["30 1000 77", "30 2800 78", "30 2801 77", "7 1100 77", "", "30", "a b c", "-1 5 77"] {
            assert_eq!(read(text), None, "{text}");
        }
        assert_eq!(
            [None, Some(30), Some(0)]
                .map(|length| { place_of(length.map(|length| Awake { length, end: None })) }),
            [0, 1, 4]
        );
    }

    #[test]
    fn sleep_waits_for_a_program_that_works() {
        let mut shell = Shell::default();
        // The desktop was busy, and has not heard of it yet.
        shell.energy.table.play();
        assert!(!shell.energy.asked.work);
        shell.idle("sleep");
        assert!(shell.energy.is_late && shell.energy.asked.work);
        // Somebody has come back.
        shell.idle("back");
        assert!(!shell.energy.is_late && !shell.dimmed);
    }

    #[test]
    fn the_panel_has_room_for_everything() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        let least = shell.energy_height();
        shell.energy.light = Some(Light { now: 1, most: 2 });
        shell.energy.powers = vec![Power::Saver];
        let device =
            Device { place: String::new(), kind: Kind::Ups, name: String::new(), level: 5, charging: false };
        assert_eq!(shell.name_of_device(&device), "UPS");
        shell.energy.supply = Some(Supply { devices: vec![device; 3], ..Default::default() });
        assert_eq!(shell.energy_height(), least + CHOICE + HEAD + CHOICE + HEAD + 3.0 * LINE);
    }

    #[test]
    fn the_list_in_the_panel_can_be_heard() {
        let mut shell = told::tests::desktop();
        let asker = Asker { process: 7, name: "Videos".into(), reason: "A film".into(), allowed: true };
        (shell.energy.is_open, shell.energy.asked.askers) = (true, vec![asker]);
        let parts = told::tests::go_through(&mut shell, View::Quick);
        assert!(told::tests::has(&parts, Role::Switch, "Videos, A film"));
    }

    #[test]
    fn an_end_that_nobody_wants_any_more_is_not_waited_for() {
        let start = Instant::now();
        // The battery is a little fuller now, or the person has chosen that nothing happens.
        for (level, acts) in [(4, true), (2, false)] {
            let (danger, step) = Danger::Over(start).next(Some(level), acts, start + AGAIN);
            assert_eq!((danger, step, danger.due()), (Danger::Told, None, None), "{level} {acts}");
        }
    }
}
