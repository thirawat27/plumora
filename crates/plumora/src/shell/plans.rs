//! The appointments in the calendar of the panel, and what reminds of them.

use super::*;
use crate::agenda::{self, Agenda, Draft, Entry, Outcome, Server, day_of};
use crate::bus::Notice;
use crate::system::asking;

const DAY: i64 = 86_400;
/// So far ahead is looked for what a message reminds of. The slider for it goes up to two hours.
const AHEAD: i64 = 3 * 3600;
/// A computer that was asleep still says it so long after the start.
const LATE: i64 = 5 * 60;
/// Between these hours a message reminds of what takes the whole day.
const MORNING: i64 = 8 * 3600;
const NOON: i64 = 12 * 3600;
/// After so many minutes the files are looked at again.
const PAUSE: i64 = 10;
const HOUR: Duration = Duration::from_secs(3600);
const SOON: Duration = Duration::from_secs(600);

const ROW: f32 = 46.0;

#[derive(Default)]
pub struct Plans {
    agenda: Agenda,
    /// What is in a month, for the points below its days.
    month: Option<((i64, u32), Vec<Entry>)>,
    /// What starts soon.
    coming: Vec<Entry>,
    /// Those of which a message has reminded, for a desktop or a computer that starts again, and until when
    /// that matters.
    told: Vec<(u64, i64)>,
    /// The minute in which that was looked at last, and that in which the files were.
    minute: Option<i64>,
    read: Option<i64>,
    /// When the calendars from the net are asked again.
    due: Option<SystemTime>,
    /// The day that is open in the place of the month, counted from 1970.
    pub(super) day: Option<i64>,
    form: Option<Form>,
    /// The own one that goes away after another click.
    leaving: Option<String>,
    pub(super) addresses: Vec<String>,
    pub(super) server: Option<Server>,
}

/// An appointment that somebody writes.
#[derive(Clone, Default)]
struct Form {
    title: String,
    all_day: bool,
    times: [String; 2],
    /// Whether the first field has had the keyboard.
    is_there: bool,
    /// The one that is changed, if it is not a new one.
    before: Option<Entry>,
    /// Whether it is on its way. Another form can be there when the answer comes.
    is_sent: bool,
    trouble: Option<Trouble>,
}

/// Why a form is still there after somebody has said that it is good.
#[derive(Clone, Copy, PartialEq)]
enum Trouble {
    NotSent,
    ChangedElsewhere,
}

/// The clock here, in seconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64) + clock::offset()
}

fn told_file() -> Option<PathBuf> {
    Some(crate::folders::state()?.join("plumora/reminded"))
}

fn read_told(text: &str) -> Vec<(u64, i64)> {
    let line = |line: &str| {
        let (mark, end) = line.split_once(' ')?;
        Some((mark.parse().ok()?, end.parse().ok()?))
    };
    text.lines().filter_map(line).take(500).collect()
}

fn keep_told(told: &[(u64, i64)]) -> std::io::Result<()> {
    let file = told_file().ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
    let text: String = told.iter().map(|(mark, end)| format!("{mark} {end}\n")).collect();
    undora_shared::files::write_whole(&file, text.as_bytes())
}

/// A number for one of them, which says nothing about it to others.
fn mark(entry: &Entry) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    (&entry.title, &entry.place, entry.start).hash(&mut hasher);
    hasher.finish()
}

/// From when to when a message reminds of it.
fn time_for(entry: &Entry, ahead: i64) -> std::ops::Range<i64> {
    if entry.all_day {
        // Nobody wants to hear of it at midnight.
        return entry.start + MORNING..entry.start + NOON;
    }
    entry.start - ahead..entry.start + LATE
}

impl Shell {
    /// Once in a minute, with the clock on the bar.
    pub(super) fn follow_plans(&mut self) {
        let now = now();
        let minute = now.div_euclid(60);
        if self.plans.minute.replace(minute) == Some(minute) {
            return;
        }
        if self.plans.read.is_none_or(|read| (minute - read).abs() >= PAUSE) {
            if self.plans.read.is_none() {
                let told =
                    told_file().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
                self.plans.told = read_told(&told);
            }
            self.read_agenda();
        }
        self.fetch_calendars();
        self.remind(now);
    }

    /// Looks whether the files have something new, and what of it is shown.
    pub(super) fn read_agenda(&mut self) {
        let now = now();
        self.plans.read = Some(now.div_euclid(60));
        let (year, month) = Now::read().month_after(self.turned);
        let (agenda, first) = (self.plans.agenda.clone(), day_of(year, month, 1));
        let work = move || {
            let agenda = agenda.renewed().unwrap_or(agenda);
            // The days of an open one can belong to the next month at midnight.
            let shown = agenda.entries(first * DAY, (first + 32) * DAY);
            let coming = agenda.entries(now - LATE, now + AHEAD);
            (agenda, shown, coming, agenda::addresses(), agenda::server::server())
        };
        self.worker.ask("agenda", work, move |shell, (agenda, shown, coming, addresses, server)| {
            if shell.plans.server != server {
                // The list of its calendars.
                shell.settings.listed = None;
            }
            let plans = &mut shell.plans;
            (plans.agenda, plans.coming, plans.addresses, plans.server) = (agenda, coming, addresses, server);
            plans.month = Some(((year, month), shown));
        });
    }

    /// Asks the calendars of the net once in an hour, unless the energy or the net are short.
    fn fetch_calendars(&mut self) {
        let is_low = self.battery.is_some_and(|(level, charging)| level <= 20 && !charging);
        let is_due = self.plans.due.is_none_or(|due| {
            // A clock that was wrong can say that this is years away.
            due.duration_since(SystemTime::now()).is_ok_and(|rest| rest > HOUR) || due <= SystemTime::now()
        });
        let has_none = self.plans.addresses.is_empty() && self.plans.server.is_none();
        if has_none || is_low || !is_due || self.worker.is_busy("calendars") {
            return;
        }
        let work = || computer::power() != Some(Power::Saver) && agenda::renew();
        self.worker.ask("calendars", work, |shell, is_done| {
            shell.plans.due = Some(SystemTime::now() + if is_done { HOUR } else { SOON });
            shell.read_agenda();
        });
    }

    fn remind(&mut self, now: i64) {
        let ahead = i64::from(self.style.remind_before) * 60;
        let Some(teller) = self.devices.teller() else { return };
        if !self.style.remind {
            return;
        }
        let is_told = |entry: &Entry| self.plans.told.iter().any(|(known, _)| *known == mark(entry));
        let is_due = |entry: &&Entry| time_for(entry, ahead).contains(&now) && !is_told(entry);
        let due: Vec<Entry> = self.plans.coming.iter().filter(is_due).cloned().collect();
        if due.is_empty() {
            return;
        }
        // A clock that goes back a little finds it still there.
        self.plans.told.retain(|(_, end)| *end > now - DAY);
        for entry in due.into_iter().take(10) {
            self.plans.told.push((mark(&entry), time_for(&entry, ahead).end));
            let day = entry.start.div_euclid(DAY);
            let mut text = self.times_of(&entry, day);
            if !entry.place.is_empty() {
                // Whoever has sent the invitation has written this, and may have put marks in it.
                text = format!("{text}\n{}", crate::lines::escaped(&entry.place));
            }
            let title = self.title_of(&entry).to_string();
            let teller = teller.clone();
            std::thread::spawn(move || {
                let notice = Notice {
                    program: "calendar",
                    icon: "appointment-soon",
                    title: &title,
                    text: &text,
                    actions: vec![("default", &title)],
                    urgency: 1,
                    category: "x-plumora.appointment",
                    stays: true,
                    ..Default::default()
                };
                if asking::ask(&title, &notice).is_some() {
                    teller.tell(move |shell| shell.show_day(day));
                }
            });
        }
        let told = self.plans.told.clone();
        self.worker.tell("reminded", move || {
            if let Err(error) = keep_told(&told) {
                eprintln!("a message can come twice: {error}");
            }
        });
    }

    /// Opens the panel on a day.
    fn show_day(&mut self, day: i64) {
        if self.open != Some(View::Quick) {
            self.toggle(View::Quick);
        }
        // Whatever else the panel shows there gives way.
        self.leave_pages();
        self.reading = false;
        self.open_day(day);
    }

    /// Closes what the panel shows in the place of its first page.
    pub(super) fn leave_pages(&mut self) {
        (self.energy.is_open, self.networks.is_open, self.drives.is_shown) = (false, false, false);
    }

    fn open_day(&mut self, day: i64) {
        let (then, now) = (Now::at(day * DAY), Now::read());
        self.turned = (then.year - now.year) * 12 + i64::from(then.month) - i64::from(now.month);
        (self.plans.day, self.plans.form, self.plans.leaving) = (Some(day), None, None);
        self.read_agenda();
    }

    /// The panel begins with the month.
    pub(super) fn leave_day(&mut self) {
        (self.plans.day, self.plans.form, self.plans.leaving) = (None, None, None);
    }

    fn title_of<'a>(&self, entry: &'a Entry) -> &'a str
    where
        'static: 'a,
    {
        if entry.title.is_empty() { self.say(Word::Appointments) } else { &entry.title }
    }

    /// When it is, as far as that is on this day.
    /// When the next one of today begins, and what it is.
    pub(super) fn next_plan(&self) -> Option<(String, String)> {
        let now = now();
        let is_next = |entry: &&Entry| {
            !entry.all_day && entry.start >= now - LATE && entry.start.div_euclid(DAY) == now.div_euclid(DAY)
        };
        let next = self.plans.coming.iter().filter(is_next).min_by_key(|entry| entry.start)?;
        Some((Now::at(next.start).time(self.style.half_days), next.title.clone()))
    }

    fn times_of(&self, entry: &Entry, day: i64) -> String {
        let time = |time: i64| Now::at(time).time(self.style.half_days);
        let (first, last) = (day * DAY, (day + 1) * DAY);
        let begins = if entry.start >= first { time(entry.start) } else { String::new() };
        let ends = if entry.end <= last { time(entry.end) } else { String::new() };
        if entry.all_day || (begins.is_empty() && ends.is_empty()) {
            return self.say(Word::AllDay).to_string();
        }
        if entry.end == entry.start { begins } else { format!("{begins} – {ends}").trim().to_string() }
    }

    /// How much there is on a day of the month that is shown, up to three.
    pub(super) fn count_on(&self, year: i64, month: u32, day: i64) -> usize {
        let shown = self.plans.month.as_ref().filter(|(known, _)| *known == (year, month));
        let day = day_of(year, month, day);
        shown.map_or(0, |(_, all)| all.iter().filter(|entry| entry.is_on(day)).take(3).count())
    }

    /// The points below a day.
    pub(super) fn show_points(&self, ui: &mut Ui, place: Rect, count: usize, color: Color) {
        let left = place.center().x - 2.5 * (count.max(1) - 1) as f32;
        for index in 0..count {
            let center =
                vec2(left + 5.0 * index as f32, place.center().y + (place.height() / 2.0 - 4.0).min(10.0));
            ui.painter().fill(Rect::from_center_size(center, Vec2::splat(3.0)), 1.5, color);
        }
    }

    /// A day in the place of the month: what is on it, and a way to add something.
    pub(super) fn show_open_day(&mut self, ui: &mut Ui, area: Rect, day: i64) {
        let color = ui.surface.text();
        let is_back = self.back_button(ui, area);
        let is_change = self.plans.form.as_ref().is_some_and(|form| form.before.is_some());
        let date = Now::at(day * DAY).date(dates::FULL, &self.language);
        let date = if is_change { self.name(Word::ChangeAppointment) } else { date };
        let title = self.turn(area, rect(area.min.x + 38.0, area.min.y, area.width() - 80.0, 32.0));
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.label(ui, title, &date, bold, color);
        let list = Rect::from_min_max(area.min + vec2(0.0, 40.0), area.max);
        if self.plans.form.is_some() {
            self.show_plan_form(ui, list, day);
            if is_back {
                self.plans.form = None;
            }
            return;
        }
        let place = self.turn(area, rect(area.max.x - 34.0, area.min.y, 32.0, 32.0));
        let r = spot(ui, "new appointment", place, false);
        named(ui, &r, self.say(Word::NewAppointment));
        ui.painter().icon(place.center(), 17.0, icons::PLUS, color);
        if r.clicked {
            self.plans.form = Some(self.new_form(day));
        }
        self.show_entries(ui, list, day);
        if is_back {
            self.leave_day();
        }
    }

    fn show_entries(&mut self, ui: &mut Ui, list: Rect, day: i64) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let all = self.plans.month.iter().flat_map(|(_, all)| all);
        let all: Vec<Entry> = all.filter(|entry| entry.is_on(day)).take(200).cloned().collect();
        if all.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), list.height().min(120.0));
            return write(ui, place, self.say(Word::NothingPlanned), TextStyle::new(13.0), quiet, 0.5);
        }
        let (mut gone, mut chosen) = (None, None);
        ui.at(Id::new("day"), list, |ui| {
            roll(ui, &Scroll::vertical(), list.height(), |ui| {
                let high = ROW * all.len() as f32;
                let place = ui.allocate(vec2(ui.available_width(), high));
                let beside = if high > list.height() { 10.0 } else { 0.0 };
                for (index, entry) in all.iter().enumerate() {
                    let top = place.min.y + ROW * index as f32;
                    let row = rect(place.min.x, top, place.width() - beside, ROW - 6.0);
                    let (ground, accent) = (ui.surface.fill().fade(0.6), ui.ctx.theme.accent);
                    ui.painter().fill(row, 10.0, ground);
                    if self.can_change(entry, day) {
                        // The button for its end stands beside it.
                        let wide = row.width() - if entry.own.is_some() { 104.0 } else { 0.0 };
                        let place = self.turn(row, rect(row.min.x, row.min.y, wide, row.height()));
                        let r = spot(ui, ("change", index), place, false);
                        let title = self.title_of(entry);
                        named(ui, &r, &format!("{}: {title}", self.say(Word::ChangeAppointment)));
                        if r.clicked {
                            chosen = Some(entry.clone());
                        }
                    }
                    let line =
                        self.turn(row, rect(row.min.x + 8.0, row.min.y + 8.0, 3.0, row.height() - 16.0));
                    ui.painter().fill(line, 1.5, accent);
                    let room = row.width() - if entry.own.is_some() { 62.0 } else { 28.0 };
                    let text = |top: f32| self.turn(row, rect(row.min.x + 20.0, row.min.y + top, room, 18.0));
                    let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
                    self.write(ui, text(3.0), self.title_of(entry), bold, color);
                    let mut about = self.times_of(entry, day);
                    if !entry.place.is_empty() {
                        about = format!("{about} · {}", entry.place);
                    }
                    self.write(ui, text(20.0), &about, TextStyle::new(12.0).max_lines(1), quiet);
                    if let Some(uid) = &entry.own
                        && self.show_removal(ui, row, index, uid, self.title_of(entry))
                    {
                        gone = Some(uid.clone());
                    }
                }
            });
        });
        if let Some(entry) = chosen {
            self.plans.form = Some(self.form_of(entry));
        }
        if let Some(uid) = gone {
            self.change_agenda(move || agenda::delete(&uid));
        }
    }

    /// The button that takes an own one away, after a second click. Tells whether that has come.
    fn show_removal(&mut self, ui: &mut Ui, row: Rect, index: usize, uid: &str, title: &str) -> bool {
        if self.plans.leaving.as_deref() != Some(uid) {
            let place = self.turn(row, rect(row.max.x - 36.0, row.min.y + 4.0, 32.0, 32.0));
            let r = spot(ui, ("remove", index), place, false);
            named(ui, &r, &format!("{}: {title}", self.say(Word::Remove)));
            let color = ui.surface.text();
            ui.painter().icon(place.center(), 16.0, icons::TRASH, color);
            if r.clicked {
                self.plans.leaving = Some(uid.to_string());
            }
            return false;
        }
        let place = self.turn(row, rect(row.max.x - 100.0, row.min.y + 5.0, 94.0, row.height() - 10.0));
        let r = spot(ui, ("really remove", index), place, true);
        let danger = ui.ctx.theme.danger;
        ui.painter().fill(place, 12.0, danger);
        let style = TextStyle::new(12.5).max_lines(1);
        label(ui, place.shrink(4.0), self.say(Word::Remove), style, danger.contrasting(), 0.5);
        r.clicked
    }

    fn change_agenda(&mut self, change: impl FnOnce() -> std::io::Result<()> + Send + 'static) {
        self.plans.leaving = None;
        self.worker.change("change agenda", change, |shell, done| {
            if let Err(error) = done {
                eprintln!("the appointments stay as they are: {error}");
            }
            shell.read_agenda();
        });
    }

    /// The form has one day and no more.
    fn can_change(&self, entry: &Entry, day: i64) -> bool {
        let first = day * DAY;
        let is_of_day = if entry.all_day {
            (entry.start, entry.end) == (first, first + DAY)
        } else {
            entry.start >= first && entry.start < first + DAY && entry.end < entry.start + DAY
        };
        entry.can_change && is_of_day
    }

    fn form_of(&self, entry: Entry) -> Form {
        let half_days = self.style.half_days;
        let times = if entry.all_day { [9 * 3600, 10 * 3600] } else { [entry.start, entry.end] };
        let times = times.map(|time| Now::at(time).time(half_days));
        Form {
            title: entry.title.clone(),
            all_day: entry.all_day,
            times,
            before: Some(entry),
            ..Default::default()
        }
    }

    /// Writes what the form says. It stays there until that has worked: nobody writes the same thing twice.
    fn keep_form(&mut self, form: Form, draft: Draft, anew: bool) {
        let before = form.before.clone();
        self.plans.form = Some(Form { trouble: None, is_sent: true, ..form });
        let work = move || match before {
            Some(before) => agenda::change(&before, &draft, anew),
            None => agenda::add(&draft).map(|()| Outcome::Done),
        };
        self.worker.change("keep appointment", work, |shell, done| {
            let trouble = match done {
                Ok(Outcome::Done) => None,
                Ok(Outcome::ChangedElsewhere) => Some(Trouble::ChangedElsewhere),
                Err(error) => {
                    eprintln!("the appointment is not kept: {error}");
                    Some(Trouble::NotSent)
                }
            };
            // Somebody who has left the form does not want it any more, and can be in the next one.
            if let Some(form) = shell.plans.form.as_mut().filter(|form| form.is_sent) {
                (form.trouble, form.is_sent) = (trouble, false);
                if trouble.is_none() {
                    shell.plans.form = None;
                }
            }
            shell.read_agenda();
        });
    }

    /// The person leaves an own change for that of somebody else.
    fn take_other(&mut self, form: &Form) {
        let Some(source) = form.before.as_ref().and_then(|entry| entry.source.clone()) else { return };
        self.change_agenda(move || agenda::server::take_other(&source));
    }

    /// Empty, at the next full hour of a day that begins with work.
    fn new_form(&self, day: i64) -> Form {
        let now = now();
        let hour = if now.div_euclid(DAY) == day { (now.rem_euclid(DAY) / 3600 + 1).min(22) } else { 9 };
        let times = [hour, hour + 1].map(|hour| Now::at(hour * 3600).time(self.style.half_days));
        Form { times, ..Default::default() }
    }

    fn show_plan_form(&mut self, ui: &mut Ui, area: Rect, day: i64) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let Some(mut form) = self.plans.form.take() else { return };
        let mut is_done = false;
        let hint = self.say(Word::WhatIsIt);
        let place = rect(area.min.x, area.min.y, area.width(), 38.0);
        ui.at(Id::new("title"), place, |ui| {
            let r = ui.add(TextField::new(hint, &mut form.title).max_length(200).width(place.width()));
            is_done |= r.submitted(ui);
            if !std::mem::replace(&mut form.is_there, true) {
                ui.ctx.set_focus(Some(r.id));
            }
        });
        let row = rect(area.min.x, area.min.y + 44.0, area.width(), 34.0);
        let r = spot(ui, "all day", row, false);
        let text = self.turn(row, rect(row.min.x + 6.0, row.min.y, row.width() - 70.0, row.height()));
        self.write(ui, text, self.say(Word::AllDay), TextStyle::new(13.5).max_lines(1), color);
        let switch = self.turn(row, rect(row.max.x - 50.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, switch, form.all_day);
        form.all_day ^= r.clicked;
        let times = form.times.clone().map(|time| time_of(&time));
        if !form.all_day {
            let half = (area.width() - 12.0) / 2.0;
            for (index, word) in [Word::Begins, Word::Ends].into_iter().enumerate() {
                let left = area.min.x + (half + 12.0) * index as f32;
                let place = self.turn(area, rect(left, area.min.y + 84.0, half, 38.0));
                let name = self.turn(place, rect(place.min.x + 4.0, place.min.y, half - 96.0, 38.0));
                let ink = if times[index].is_none() { ui.ctx.theme.danger } else { quiet };
                self.label(ui, name, self.say(word), TextStyle::new(12.5).max_lines(1), ink);
                let field = self.turn(place, rect(place.max.x - 90.0, place.min.y, 90.0, 38.0));
                ui.at(Id::new(("time", index)), field, |ui| {
                    let text = &mut form.times[index];
                    let widget = TextField::new("9:00", text).name(self.say(word)).max_length(12);
                    is_done |= ui.add(widget.width(90.0)).submitted(ui);
                });
            }
        }
        let draft = draft_of(&form, day, times);
        let high = if form.all_day { 88.0 } else { 134.0 };
        let place = self.turn(area, rect(area.max.x - 120.0, area.min.y + high, 120.0, 36.0));
        let (r, ink) = tile(ui, "save", place, draft.is_some());
        is_done |= r.clicked;
        let style = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
        label(ui, place.shrink(4.0), self.say(Word::Save), style, ink, 0.5);
        let is_busy = self.worker.is_busy("keep appointment");
        let below = rect(area.min.x, place.max.y + 10.0, area.width(), 40.0);
        if let Some(trouble) = form.trouble.filter(|_| !is_busy) {
            let word = match trouble {
                Trouble::NotSent => Word::NotSent,
                Trouble::ChangedElsewhere => Word::ChangedElsewhere,
            };
            let danger = ui.ctx.theme.danger;
            self.write(ui, below, self.say(word), TextStyle::new(12.5).max_lines(2), danger);
        }
        if form.trouble == Some(Trouble::ChangedElsewhere) && !is_busy {
            let row = rect(area.min.x, below.max.y + 6.0, area.width(), 36.0);
            let ways = [(self.name(Word::KeepMine), false), (self.name(Word::KeepOther), false)];
            match self.one_of(ui, row, "whose", &ways) {
                Some(0) if draft.is_some() => {
                    if let Some(draft) = draft {
                        self.keep_form(form, draft, true);
                    }
                }
                Some(1) => self.take_other(&form),
                _ => self.plans.form = Some(form),
            }
            return;
        }
        match draft.filter(|_| is_done && !is_busy) {
            Some(draft) => self.keep_form(form, draft, false),
            None => self.plans.form = Some(form),
        }
    }
}

/// What the form says, if that is something.
fn draft_of(form: &Form, day: i64, times: [Option<i64>; 2]) -> Option<Draft> {
    let title = form.title.trim();
    if title.is_empty() {
        return None;
    }
    let (start, end) = if form.all_day {
        (0, DAY)
    } else {
        let (start, end) = (times[0]?, times[1]?);
        // What ends before it starts ends on the next day.
        (start, if end < start { end + DAY } else { end })
    };
    let first = day * DAY;
    Some(Draft { title: title.to_string(), start: first + start, end: first + end, all_day: form.all_day })
}

/// What people write for a time, such as `9`, `9:30`, `21.15`, `930` or `9 pm`, in seconds of the day.
fn time_of(text: &str) -> Option<i64> {
    // The digits of Arabic, Persian and Thai too.
    let plain = |letter: char| match letter {
        '٠'..='٩' => char::from(b'0' + (letter as u32 - '٠' as u32) as u8),
        '۰'..='۹' => char::from(b'0' + (letter as u32 - '۰' as u32) as u8),
        '๐'..='๙' => char::from(b'0' + (letter as u32 - '๐' as u32) as u8),
        other => other.to_ascii_lowercase(),
    };
    let text: String = text.chars().map(plain).filter(|letter| !letter.is_whitespace()).collect();
    let half = ["am", "pm"].iter().position(|half| text.ends_with(half));
    let text = half.map_or(&text[..], |_| &text[..text.len() - 2]);
    let (hour, minute) = match text.split_once([':', '.', 'h']) {
        Some((hour, minute)) => (hour, minute),
        None if text.len() > 2 && text.is_ascii() => text.split_at(text.len() - 2),
        None => (text, "0"),
    };
    let number =
        |text: &str| text.parse::<i64>().ok().filter(|_| text.len() <= 2 && !text.starts_with(['+', '-']));
    let (hour, minute) = (number(hour)?, if minute.is_empty() { 0 } else { number(minute)? });
    let hour = match half {
        Some(half) if (1..=12).contains(&hour) => hour % 12 + 12 * half as i64,
        Some(_) => return None,
        None => hour,
    };
    (hour < 24 && minute < 60).then_some(hour * 3600 + minute * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_as_people_write_them() {
        let all = [
            ("9", 540),
            ("9:30", 570),
            ("21.15", 1275),
            ("930", 570),
            ("2115", 1275),
            (" 9 pm", 1260),
            ("12 AM", 0),
            ("12:05PM", 725),
            ("0", 0),
            ("14h30", 870),
            ("14h", 840),
            ("๙:๓๐", 570),
            ("٢١:١٥", 1275),
        ];
        for (text, minutes) in all {
            assert_eq!(time_of(text), Some(minutes * 60), "{text}");
        }
        for text in
            ["", "24", "9:60", "x", "-1", "9:3x", "13 pm", "0 am", "pm", "ก:ข", "99999999999999999999", ":"]
        {
            assert_eq!(time_of(text), None, "{text}");
        }
    }

    #[test]
    fn a_form_becomes_an_appointment() {
        let form = |title: &str, all_day| Form { title: title.into(), all_day, ..Default::default() };
        let draft = draft_of(&form(" Tea ", false), 2, [Some(3600), Some(7200)]).unwrap();
        assert_eq!((&draft.title[..], draft.start, draft.end), ("Tea", 2 * DAY + 3600, 2 * DAY + 7200));
        // Into the next day.
        let late = draft_of(&form("Party", false), 2, [Some(82_800), Some(3600)]).unwrap();
        assert_eq!(late.end - late.start, 7200);
        assert_eq!(draft_of(&form("Trip", true), 2, [None, None]).map(|draft| draft.end), Some(3 * DAY));
        assert_eq!(draft_of(&form("Tea", false), 2, [Some(0), None]), None);
        assert_eq!(draft_of(&form("  ", true), 2, [None, None]), None);
    }

    fn entry(start: i64, end: i64, all_day: bool) -> Entry {
        Entry { start, end, all_day, ..Default::default() }
    }

    #[test]
    fn a_reminder_comes_in_time_and_not_for_ever() {
        let tea = entry(10_000, 12_000, false);
        let due = |now: i64| time_for(&tea, 600).contains(&now);
        assert_eq!(
            [due(9399), due(9400), due(10_000), due(10_299), due(10_300)],
            [false, true, true, true, false]
        );
        let day = entry(0, 3 * DAY, true);
        let due = |hour: i64| time_for(&day, 600).contains(&(hour * 3600));
        assert_eq!(
            [due(0), due(7), due(8), due(11), due(12), due(32)],
            [false, false, true, true, false, false]
        );
    }

    #[test]
    fn what_was_said_is_still_known_after_a_start() {
        assert_eq!(read_told("7 100\nnonsense\n8\n18446744073709551615 -5\n"), [(7, 100), (u64::MAX, -5)]);
        assert!(read_told(&"1 1\n".repeat(10_000)).len() == 500);
    }

    #[test]
    fn a_day_says_what_of_it_belongs_to_it() {
        let shell = Shell::default();
        let times = |start: i64, end: i64, day| shell.times_of(&entry(start, end, false), day);
        assert_eq!(times(36_000, 39_600, 0), "10:00 – 11:00");
        assert_eq!(times(36_000, 36_000, 0), "10:00");
        let night = (82_800, DAY + 3600);
        assert_eq!([times(night.0, night.1, 0), times(night.0, night.1, 1)], ["23:00 –", "– 01:00"]);
        assert_eq!(times(82_800, 3 * DAY, 1), shell.say(Word::AllDay));
    }
}
