//! The calendar: a month, one of its days with what is planned, and a form for one event. All of them have the same place.

use std::time::Duration;

use alovira::input::Key;
use alovira::{Rect, Ui};
use jiff::civil::Date;
use jiff::{ToSpan, ZonedDateTime};
use plumora_look::link::{Act, CalendarAct, Days, Happening};
use plumora_look::words;

use super::day::{self, Asks, Last};
use super::form::{Form, Gives};
use super::here::Here;
use super::month::{CELLS, Month};

/// The daemon answers sooner. Until then there is no event, and nobody has to read that there is none.
const TELLS: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Plans {
    month: Month,
    days: Option<Days>,
    /// What the daemon was asked for.
    asked: Option<(Date, Date)>,
    open: Option<Date>,
    form: Option<Form>,
    /// Somebody has left it with Escape before it was saved. It comes back when they open it again.
    kept: Option<Form>,
    /// The month is open to choose a day for the form.
    is_choosing: bool,
    last: Option<Last>,
}

impl Plans {
    pub fn hear(&mut self, days: &Days) {
        if !days.trouble.is_empty() {
            self.last = Some(Last::Failed);
        }
        self.days = Some(days.clone());
    }

    /// Somebody writes, and the arrows belong to that.
    pub fn is_written(&self) -> bool {
        self.form.is_some() && !self.is_choosing
    }

    /// A day, its form, and the month to choose another one.
    #[cfg(test)]
    pub fn is_open(&self) -> (bool, bool, bool) {
        (self.open.is_some(), self.form.is_some(), self.is_choosing)
    }

    /// What stands in the form.
    #[cfg(test)]
    pub fn title(&self) -> Option<&str> {
        self.form.as_ref().map(Form::title)
    }

    /// One layer back. Says whether there was one.
    pub fn leave(&mut self) -> bool {
        if self.is_choosing {
            self.is_choosing = false;
        } else if self.form.is_some() {
            self.kept = self.form.take().filter(Form::is_changed);
        } else if self.open.is_some() {
            (self.open, self.last) = (None, None);
        } else {
            return false;
        }
        true
    }

    pub fn follow_keys(&mut self, ui: &mut Ui) {
        if (self.open.is_some() || self.form.is_some()) && ui.ctx.input.take_key(Key::Escape) {
            self.leave();
            ui.ctx.request_repaint();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, here: &mut Here, area: Rect) {
        self.show_at(ui, here, area, &words::now());
    }

    pub(super) fn show_at(&mut self, ui: &mut Ui, here: &mut Here, area: Rect, now: &ZonedDateTime) {
        self.look(here, now.date());
        let all = self.days.as_ref().map_or(&[][..], |days| &days.all);
        if let Some(form) = self.form.as_mut().filter(|_| !self.is_choosing) {
            match form.show(ui, here, area, now.date()) {
                Some(Gives::Leave) => self.form = None,
                Some(Gives::Choose) => {
                    self.is_choosing = true;
                    self.month.go(form.day(), now.date());
                }
                Some(Gives::Do(does)) => {
                    let is_deleted = matches!(does, CalendarAct::Delete { .. });
                    self.last = is_deleted.then_some(Last::Deleted);
                    if !here.desktop.act(Act::Calendar(does)) {
                        self.last = Some(Last::Failed);
                    }
                    // It is seen on the day on which it is now.
                    let day = form.day();
                    self.form = None;
                    self.open = Some(day);
                    self.month.go(day, now.date());
                }
                None => return,
            }
            return ui.ctx.request_repaint();
        }
        let Some(open) = self.open.filter(|_| !self.is_choosing) else {
            let Some(day) = self.month.show(ui, here, area, (now, &marks(self.month.from(here, now.date()), all)))
            else {
                return;
            };
            match &mut self.form {
                Some(form) if self.is_choosing => form.go(day),
                _ => self.open = Some(day),
            }
            (self.is_choosing, self.last) = (false, None);
            return ui.ctx.request_repaint();
        };
        let planned: Vec<&Happening> = all.iter().filter(|it| is_on(it, open)).collect();
        let is_known = self.days.as_ref().is_some_and(|days| days.from <= open && open < days.until);
        if !is_known {
            ui.ctx.request_repaint_after(TELLS);
        }
        match day::show(ui, here, area, (open, &planned, is_known, self.last)) {
            Some(Asks::Leave) => (self.open, self.last) = (None, None),
            Some(Asks::New) => {
                let mut form = self.kept_or(Form::new(open, now, here));
                form.go(open);
                self.form = Some(form);
            }
            Some(Asks::Change(number)) => {
                let form = planned.get(number).map(|it| Form::of(it, here));
                self.form = form.map(|form| self.kept_or(form));
            }
            Some(Asks::Back) => {
                here.act(Act::Calendar(CalendarAct::Back));
                self.last = None;
            }
            None => return,
        }
        ui.ctx.request_repaint();
    }

    /// What was written before, if it was about the same.
    fn kept_or(&mut self, form: Form) -> Form {
        match self.kept.take().filter(|kept| kept.is_like(&form)) {
            Some(kept) => kept.again(),
            None => form,
        }
    }

    /// The daemon tells what is planned in the weeks that are shown.
    fn look(&mut self, here: &mut Here, today: Date) {
        let from = self.month.from(here, today);
        let until = from.checked_add((CELLS as i64).days()).unwrap_or(from);
        if self.asked != Some((from, until)) {
            self.asked = Some((from, until));
            here.act(Act::Calendar(CalendarAct::Look { from, until }));
        }
    }
}

/// What the panel says when it closes: nobody looks any more.
pub fn end() -> Act {
    Act::Calendar(CalendarAct::Look { from: Date::ZERO, until: Date::ZERO })
}

fn is_on(it: &Happening, day: Date) -> bool {
    let (from, until) = (it.is.from, it.is.until);
    from.date() == day || (from.date() < day && until > day.to_datetime(jiff::civil::Time::midnight()))
}

/// How many events each day of these weeks has.
fn marks(from: Date, all: &[Happening]) -> [usize; CELLS] {
    let mut marks = [0; CELLS];
    let mut day = from;
    for mark in &mut marks {
        *mark = all.iter().filter(|it| is_on(it, day)).count();
        day = day.tomorrow().unwrap_or(day);
    }
    marks
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date, datetime};
    use plumora_look::link::{Draft, EventId, Happening, Repeat};

    use super::marks;

    #[test]
    fn every_day_of_an_event_is_marked() {
        let it = |from, until, is_whole| Happening {
            event: EventId::default(),
            place: String::new(),
            is: Draft { title: "x".into(), from, until, is_whole, repeats: Repeat::Never, reminder: None },
        };
        let first: Date = date(2026, 12, 28);
        let whole = it(datetime(2026, 12, 28, 0, 0, 0, 0), datetime(2026, 12, 30, 0, 0, 0, 0), true);
        let night = it(datetime(2026, 12, 29, 22, 0, 0, 0), datetime(2026, 12, 30, 1, 0, 0, 0), false);
        let moment = it(datetime(2026, 12, 31, 0, 0, 0, 0), datetime(2026, 12, 31, 0, 0, 0, 0), false);
        assert_eq!(marks(first, &[whole, night, moment])[..5], [1, 2, 1, 1, 0]);
    }
}
