//! The form for one event.

use alovira::access::{AccessNode, Role};
use alovira::{Icon, Id, Rect, ResponseExt, TextField, Toggle, Ui, icons};
use jiff::civil::{Date, DateTime, Time, time};
use jiff::{SignedDuration, SpanRelativeTo, ToSpan, Unit, ZonedDateTime};
use plumora_look::link::{CalendarAct, Draft, EventId, Happening, Repeat};
use plumora_look::words::{Hours, read_time, to_say};
use plumora_look::{button, ground, hours};

use super::day::{HEAD, head, word};
use super::here::{Here, NAME, PAD, SMALL};

const ROW: f32 = 39.0;
const FIELD: f32 = 34.0;
const LONGEST: usize = 200;
/// Beside a name, in what is chosen.
const NAMED: f32 = 108.0;

const REPEATS: [(Repeat, &str); 6] = [
    (Repeat::Never, to_say("Never")),
    (Repeat::Daily, to_say("Every day")),
    (Repeat::Workdays, to_say("From Monday to Friday")),
    (Repeat::Weekly, to_say("Every week")),
    (Repeat::Monthly, to_say("Every month")),
    (Repeat::Yearly, to_say("Every year")),
];
const REMINDERS: [Option<i32>; 8] = [None, Some(0), Some(5), Some(10), Some(30), Some(60), Some(120), Some(DAY)];
/// Those of whole days say it at nine o'clock.
const OF_DAYS: [Option<i32>; 4] = [None, Some(-540), Some(DAY - 540), Some(7 * DAY - 540)];
const DAY: i32 = 24 * 60;

/// What comes of the form.
pub enum Gives {
    Leave,
    /// Somebody wants to choose the day in the month.
    Choose,
    Do(CalendarAct),
}

pub struct Form {
    /// Which event it is, and how it was. Nothing for a new one.
    was: Option<(EventId, Draft)>,
    title: String,
    day: Date,
    is_whole: bool,
    from: String,
    until: String,
    /// From one to the other. It ends later when it begins later.
    long: SignedDuration,
    repeats: Repeat,
    reminder: Option<i32>,
    /// It is to be deleted, and there are more of it than this one.
    asks: bool,
    is_new: bool,
}

impl Form {
    pub fn new(day: Date, now: &ZonedDateTime, here: &Here) -> Self {
        let hour = if day == now.date() { (now.hour() + 1).min(23) } else { 9 };
        let from = day.to_datetime(time(hour, 0, 0, 0));
        let until = from.checked_add(1.hour()).unwrap_or(from);
        let (title, repeats) = (String::new(), Repeat::Never);
        let is = Draft { title, from, until, is_whole: false, repeats, reminder: Some(10) };
        Self::with(None, &is, here)
    }

    pub fn of(it: &Happening, here: &Here) -> Self {
        Self::with(Some((it.event.clone(), it.is.clone())), &it.is, here)
    }

    fn with(was: Option<(EventId, Draft)>, is: &Draft, here: &Here) -> Self {
        // Whole days have no time. These are there if somebody gives them one.
        let (from, until) =
            if is.is_whole { (time(9, 0, 0, 0), time(10, 0, 0, 0)) } else { (is.from.time(), is.until.time()) };
        Self {
            was,
            title: is.title.clone(),
            day: is.from.date(),
            is_whole: is.is_whole,
            from: typed(here, from),
            until: typed(here, until),
            long: until.duration_since(from),
            repeats: is.repeats,
            reminder: is.reminder,
            asks: false,
            is_new: true,
        }
    }

    /// Somebody has written something that is not saved.
    pub fn is_changed(&self) -> bool {
        match &self.was {
            Some((_, was)) => self.to().as_ref() != Some(was),
            None => !self.title.trim().is_empty(),
        }
    }

    /// It opens once more, and the letters go there.
    pub fn again(self) -> Self {
        Self { asks: false, is_new: true, ..self }
    }

    #[cfg(test)]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Whether it is about the same event, or a new one.
    pub fn is_like(&self, other: &Self) -> bool {
        self.was == other.was
    }

    pub fn day(&self) -> Date {
        self.day
    }

    pub fn go(&mut self, day: Date) {
        self.day = day;
    }

    /// Nothing as long as something is missing.
    fn to(&self) -> Option<Draft> {
        let title = self.title.trim().to_string();
        let was = self.was.as_ref().map(|(_, was)| was).filter(|was| was.is_whole == self.is_whole);
        // So many days it goes on after the first one.
        let days = was.map_or(0, |was| {
            let relative = SpanRelativeTo::days_are_24_hours();
            (was.until.date() - was.from.date()).total((Unit::Day, relative)).map_or(0, |days| days as i64)
        });
        let (from, until, days) = if self.is_whole {
            (Time::midnight(), Time::midnight(), days.max(1))
        } else {
            let (from, until) = (read_time(&self.from)?, read_time(&self.until)?);
            // One in the night ends on the next day.
            let is_over = until < from || (until == from && days == 1);
            (from, until, if days > 1 { days } else { is_over.into() })
        };
        let from = self.day.to_datetime(from);
        let until: DateTime = self.day.checked_add(days.days()).ok()?.to_datetime(until);
        let (is_whole, repeats, reminder) = (self.is_whole, self.repeats, self.reminder);
        (!title.is_empty()).then_some(Draft { title, from, until, is_whole, repeats, reminder })
    }

    pub fn show(&mut self, ui: &mut Ui, here: &mut Here, area: Rect, today: Date) -> Option<Gives> {
        ground(ui, area);
        let title = match &self.was {
            None => here.say("New event"),
            Some((_, was)) if was.repeats != Repeat::Never => here.say("All days of this event"),
            Some(_) => here.say("Event"),
        };
        let end = here.place(area, area.width() - PAD - 140.0, 7.0, 140.0, 30.0);
        let mut gives = None;
        if self.asks {
            gives = self.ask(ui, here, area);
        } else {
            let (chosen, is_typed) = self.rows(ui, here, area, today);
            let (wide, is_given) = word(ui, here, end, &here.say("Save"), true);
            if let Some(to) = self.to().filter(|_| is_typed || is_given) {
                gives = Some(Gives::Do(match &self.was {
                    None => CalendarAct::Add(to),
                    Some((event, was)) => CalendarAct::Change { event: event.clone(), was: was.from, to },
                }));
            }
            let trash = here.place(end, end.width() - wide - SMALL - 2.0, -2.0, SMALL, SMALL);
            if let Some((event, was)) = &self.was
                && here.sign(ui, trash, Icon::Trash, &here.say("Delete"))
            {
                if was.repeats == Repeat::Never {
                    gives = Some(Gives::Do(CalendarAct::Delete { event: event.clone(), only: None }));
                } else {
                    self.asks = true;
                    ui.ctx.request_repaint();
                }
            }
            gives = gives.or(chosen);
        }
        self.is_new = false;
        if head(ui, here, area, (&title, ""), 120.0) { Some(Gives::Leave) } else { gives }
    }

    fn ask(&mut self, ui: &mut Ui, here: &Here, area: Rect) -> Option<Gives> {
        let (event, was) = self.was.as_ref()?;
        let ink = ui.surface.text();
        let line = |top: f32| here.place(area, 2.0 * PAD, HEAD + top, area.width() - 4.0 * PAD, FIELD);
        here.text(ui, line(16.0), &here.say("It repeats. What is to be deleted?"), &NAME, ink);
        let mut gives = None;
        for (top, text, only) in
            [(62.0, to_say("Only this day"), Some(was.from)), (104.0, to_say("All days of this event"), None)]
        {
            let place = line(top);
            let response = button(ui, text, place, false);
            let (text, ground) = (here.say(text), ui.surface.fill());
            ui.painter().fill(place, 10.0, ground);
            ui.describe(|| AccessNode::new(response.id, Role::Button, place, &text));
            here.text_in(ui, place, &text, &NAME, ink);
            if response.clicked {
                gives = Some(Gives::Do(CalendarAct::Delete { event: event.clone(), only }));
            }
        }
        gives
    }

    /// Says as well whether somebody has pressed Enter in a field.
    fn rows(&mut self, ui: &mut Ui, here: &Here, area: Rect, today: Date) -> (Option<Gives>, bool) {
        let line = |row: u8| here.place(area, PAD, HEAD + f32::from(row) * ROW, area.width() - 2.0 * PAD, FIELD);
        let is_own = self.repeats == Repeat::Other;
        let mut gives = None;
        let name = here.say("What is planned?");
        let (title, mut is_typed) = field(ui, line(0), "title", &name, &mut self.title, LONGEST);
        if self.is_new {
            ui.ctx.set_focus(Some(title));
        }

        let day = line(1);
        let whole = here.place(day, 0.62 * day.width(), 0.0, 0.38 * day.width(), FIELD);
        let text = here.desktop.words.near(self.day, today);
        let tips = [to_say("Previous day"), to_say("Next day")];
        let place = here.place(day, 0.0, 0.0, 0.62 * day.width() - PAD, FIELD);
        match turn(ui, here, place, &text, tips, !is_own) {
            Some(0) => gives = Some(Gives::Choose),
            Some(days) => self.day = self.day.checked_add(i64::from(days).days()).unwrap_or(self.day),
            None => {}
        }
        let (name, ink) = (here.say("All day"), ui.surface.text());
        let wide = 48.0;
        here.text(ui, here.place(whole, 0.0, 0.0, whole.width() - wide, FIELD), &name, &NAME, ink);
        let accent = ui.ctx.theme.accent;
        let id = ui.name("whole");
        let mut is = self.is_whole;
        let toggle = here.place(whole, whole.width() - wide - 3.0, 5.0, wide, FIELD);
        ui.at(id, toggle, |ui| {
            ui.add(Toggle::new(name.as_str(), &mut is).hide_label().tint(accent).scale(0.86));
        });
        if is != self.is_whole && !is_own {
            self.is_whole = is;
            self.reminder = self.reminder.map(|_| if is { -540 } else { 10 });
        }

        let times = line(2);
        if self.is_whole {
            let quiet = ui.surface.secondary();
            here.text(ui, here.place(times, 4.0, 0.0, times.width(), FIELD), &here.say("It has no time"), &NAME, quiet);
        } else {
            let half = 0.5 * times.width() - 12.0;
            let place = here.place(times, 0.0, 0.0, half, FIELD);
            let before = [self.from.clone(), self.until.clone()];
            is_typed |= field(ui, place, "from", &here.say("From"), &mut self.from, 12).1;
            here.text_in(ui, times, "–", &NAME, ink);
            let place = here.place(times, times.width() - half, 0.0, half, FIELD);
            is_typed |= field(ui, place, "until", &here.say("Until"), &mut self.until, 12).1;
            if let (Some(from), Some(until)) = (read_time(&self.from), read_time(&self.until)) {
                if self.until != before[1] {
                    self.long = until.duration_since(from);
                } else if self.from != before[0] {
                    self.until = typed(here, from.wrapping_add(self.long));
                }
            }
        }

        let tips = [to_say("Previous"), to_say("Next")];
        let chosen = |at: usize| here.place(line(at as u8 + 3), NAMED, 0.0, area.width() - 2.0 * PAD - NAMED, FIELD);
        for (at, name) in [to_say("Repeats"), to_say("Reminder")].into_iter().enumerate() {
            here.text(ui, here.place(line(at as u8 + 3), 4.0, 0.0, NAMED - 8.0, FIELD), &here.say(name), &NAME, ink);
        }
        let place = REPEATS.iter().position(|(repeat, _)| *repeat == self.repeats);
        let text = here.say(place.map_or(to_say("In its own way"), |place| REPEATS[place].1));
        let turned = ui.keyed("repeats", |ui| turn(ui, here, chosen(0), &text, tips, !is_own)).inner;
        if let (Some(place), Some(by)) = (place, turned) {
            self.repeats = REPEATS[after(place, by, REPEATS.len())].0;
        }
        let mut all = if self.is_whole { OF_DAYS.to_vec() } else { REMINDERS.to_vec() };
        if !all.contains(&self.reminder) {
            // It comes from another program.
            all.push(self.reminder);
        }
        let text = self.said(here);
        if let Some(by) = ui.keyed("reminder", |ui| turn(ui, here, chosen(1), &text, tips, true)).inner {
            let place = all.iter().position(|it| *it == self.reminder).unwrap_or_default();
            self.reminder = all[after(place, by, all.len())];
        }
        (gives, is_typed)
    }

    /// When it reminds of it.
    fn said(&self, here: &Here) -> String {
        let Some(minutes) = self.reminder else { return here.say("No reminder") };
        if self.is_whole {
            let words = &here.desktop.words;
            let days = minutes.div_euclid(DAY) + i32::from(minutes.rem_euclid(DAY) > 0);
            let at = days * DAY - minutes;
            let at = time((at / 60) as i8, (at % 60) as i8, 0, 0);
            let time = words.time(at, hours(&here.desktop.settings, words), false);
            return match days {
                0 => here.fill("That day at {time}", &[("time", &time)]),
                1 => here.fill("The day before at {time}", &[("time", &time)]),
                _ => here.fill("{days} days before", &[("days", &days.to_string())]),
            };
        }
        match minutes {
            0 => here.say("When it begins"),
            DAY => here.say("One day before"),
            _ if minutes >= DAY && minutes % DAY == 0 => {
                here.fill("{days} days before", &[("days", &(minutes / DAY).to_string())])
            }
            _ if minutes >= 60 && minutes % 60 == 0 => {
                here.fill("{hours} h before", &[("hours", &(minutes / 60).to_string())])
            }
            _ if minutes < 0 => here.fill("{minutes} min after", &[("minutes", &(-minutes).to_string())]),
            _ => here.fill("{minutes} min before", &[("minutes", &minutes.to_string())]),
        }
    }
}

/// A time in a field. From the right it has 24 hours: a field does not show numbers beside letters that are read from there.
fn typed(here: &Here, time: Time) -> String {
    let words = &here.desktop.words;
    let hours = if words.is_from_right() { Hours::TwentyFour } else { hours(&here.desktop.settings, words) };
    words.time(time, hours, false)
}

/// The place so many further, and around at the end.
fn after(place: usize, by: i32, count: usize) -> usize {
    let by = if by < 0 { count - 1 } else { 1 };
    (place + by) % count
}

fn field(ui: &mut Ui, place: Rect, id: &str, name: &str, text: &mut String, longest: usize) -> (Id, bool) {
    let id = ui.name(id);
    let field = TextField::new(name, text).name(name).width(place.width()).max_length(longest);
    let response = ui.at(id, place, |ui| ui.add(field)).inner;
    (response.id, response.submitted(ui))
}

/// What is chosen, between two buttons for the one before and the next one. A click on it says 0.
fn turn(ui: &mut Ui, here: &Here, place: Rect, text: &str, tips: [&str; 2], is_on: bool) -> Option<i32> {
    let light = ui.surface.fill();
    ui.painter().fill(place, 10.0, light);
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    let middle = here.place(place, SMALL, 0.0, place.width() - 2.0 * SMALL, place.height());
    if !is_on {
        here.text_in(ui, middle, text, &NAME, quiet);
        return None;
    }
    let response = button(ui, "middle", middle, false);
    ui.describe(|| AccessNode::new(response.id, Role::Button, middle, text));
    let mut by = response.clicked.then_some(0);
    here.text_in(ui, middle, text, &NAME, ink);
    let (before, next) = (icons::CHEVRON_LEFT, icons::CHEVRON_RIGHT);
    let icons = if here.is_mirrored { [next, before] } else { [before, next] };
    for (at, from, way) in [(0, 0.0, -1), (1, place.width() - SMALL, 1)] {
        let end = here.place(place, from, 0.0, SMALL, place.height());
        if here.sign_in(ui, end, (icons[at], 15.0), &here.say(tips[at]), quiet) {
            by = Some(way);
        }
    }
    by
}

#[cfg(test)]
mod tests {
    use jiff::civil::{date, datetime};
    use plumora_look::Desktop;
    use plumora_look::link::{Draft, EventId, Happening, Repeat};
    use plumora_look::settings::Settings;
    use plumora_look::words::{Language, Words};

    use super::{Form, Here, after};

    fn with(locale: &str, is: Draft, does: impl FnOnce(&mut Form, &Here)) -> Option<Draft> {
        let mut desktop = Desktop::new(&[]);
        desktop.settings = Settings::read("");
        desktop.words = Words::of(Language::from_locale(locale));
        let here = Here { desktop: &mut desktop, is_mirrored: false, is_done: false };
        let mut form = Form::of(&Happening { event: EventId::default(), place: String::new(), is }, &here);
        does(&mut form, &here);
        form.to()
    }

    fn draft(is_whole: bool, days: i8) -> Draft {
        let (from, until) = if is_whole {
            (datetime(2026, 12, 28, 0, 0, 0, 0), datetime(2026, 12, 28 + days, 0, 0, 0, 0))
        } else {
            (datetime(2026, 12, 28, 21, 0, 0, 0), datetime(2026, 12, 28 + days, 22, 30, 0, 0))
        };
        Draft { title: "Tea".into(), from, until, is_whole, repeats: Repeat::Never, reminder: Some(10) }
    }

    #[test]
    fn what_nobody_changes_stays() {
        for locale in ["en_US", "en_GB", "th_TH", "ar_EG"] {
            for is in [draft(false, 0), draft(false, 2), draft(true, 1), draft(true, 3)] {
                assert_eq!(with(locale, is.clone(), |_, _| ()), Some(is), "{locale}");
            }
        }
    }

    #[test]
    fn one_in_the_night_ends_on_the_next_day() {
        let to = with("en_GB", draft(false, 0), |form, _| form.until = "1:15".into()).unwrap();
        assert_eq!(to.until, datetime(2026, 12, 29, 1, 15, 0, 0));
        let to = with("en_GB", to, |form, _| form.until = "23".into()).unwrap();
        assert_eq!(to.until, datetime(2026, 12, 28, 23, 0, 0, 0));
        let to = with("en_GB", draft(true, 2), |form, _| form.go(date(2027, 1, 4))).unwrap();
        assert_eq!((to.from.date(), to.until.date()), (date(2027, 1, 4), date(2027, 1, 6)));
    }

    #[test]
    fn it_needs_a_title_and_times() {
        assert_eq!(with("en_GB", draft(false, 0), |form, _| form.title = "  ".into()), None);
        assert_eq!(with("en_GB", draft(false, 0), |form, _| form.from = "25:00".into()), None);
    }

    #[test]
    fn a_reminder_is_said_as_people_do() {
        let said = |is_whole, minutes| {
            let mut text = String::new();
            with("en_GB", Draft { reminder: minutes, ..draft(is_whole, 1) }, |form, here| text = form.said(here));
            text
        };
        assert_eq!([said(false, Some(10)), said(false, Some(120))], ["10 min before", "2 h before"]);
        assert_eq!([said(false, Some(1440)), said(false, None)], ["One day before", "No reminder"]);
        assert_eq!([said(true, Some(-540)), said(true, Some(900))], ["That day at 09:00", "The day before at 09:00"]);
        assert_eq!([said(true, Some(0)), said(true, Some(7 * 1440 - 540))], ["That day at 00:00", "7 days before"]);
        assert_eq!((after(0, -1, 6), after(5, 1, 6), after(2, 0, 6)), (5, 0, 3));
    }
}
