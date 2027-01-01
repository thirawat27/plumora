//! What somebody has drawn on the screen itself. It stays, or goes away after a while.

use std::time::{Duration, Instant};

use crate::marks::{Mark, Marks};

/// So long a mark is there when it goes away by itself, and so long everybody sees it go.
const STAYS: Duration = Duration::from_secs(5);
const GOES: Duration = Duration::from_millis(600);

#[derive(Debug)]
struct Dated {
    mark: Mark,
    since: Instant,
}

impl AsRef<Mark> for Dated {
    fn as_ref(&self) -> &Mark {
        &self.mark
    }
}

#[derive(Debug, Default)]
pub struct Ink {
    marks: Marks<Dated>,
    fades: bool,
}

impl Ink {
    pub fn add(&mut self, mark: Mark, now: Instant) {
        self.marks.add(Dated { mark, since: now });
    }

    pub fn undo(&mut self, now: Instant) {
        self.marks.undo();
        self.begin_anew(now);
    }

    pub fn redo(&mut self, now: Instant) {
        self.marks.redo();
        self.begin_anew(now);
    }

    pub fn clear(&mut self) {
        self.marks.clear();
    }

    pub fn can_undo(&self) -> bool {
        self.marks.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.marks.can_redo()
    }

    pub fn is_empty(&self) -> bool {
        self.marks.all().is_empty()
    }

    /// Whether the marks go away by themselves.
    pub fn fades(&self) -> bool {
        self.fades
    }

    /// What is there already goes no sooner than what comes now.
    pub fn set_fades(&mut self, fades: bool, now: Instant) {
        self.fades = fades;
        self.begin_anew(now);
    }

    /// Whoever looks at a mark again has time for it.
    fn begin_anew(&mut self, now: Instant) {
        self.marks.all_mut().iter_mut().for_each(|dated| dated.since = now);
    }

    /// Forgets what nobody sees any more. Says when it looks different again: at once as long as something goes.
    pub fn pass(&mut self, now: Instant) -> Option<Duration> {
        if !self.fades {
            return None;
        }
        self.marks.retain(|dated| now.saturating_duration_since(dated.since) < STAYS + GOES);
        let rest = |dated: &Dated| STAYS.saturating_sub(now.saturating_duration_since(dated.since));
        self.marks.all().iter().map(rest).min()
    }

    /// The marks as they look now. One that goes gets thinner until nothing is left: a line consists of many parts, and
    /// where they meet one could see through it otherwise.
    pub fn shown(&self, now: Instant) -> impl Iterator<Item = Mark> + '_ {
        self.marks.all().iter().map(move |Dated { mark, since }| {
            let goes = now.saturating_duration_since(*since).saturating_sub(STAYS);
            let left = if self.fades { 1.0 - goes.as_secs_f32() / GOES.as_secs_f32() } else { 1.0 };
            Mark { thick: mark.thick * left.max(0.0), ..mark.clone() }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use alovira::vec2;

    use super::{GOES, Ink, STAYS};
    use crate::marks::{Mark, Shape};

    fn mark() -> Mark {
        Mark { shape: Shape::Line(vec2(0.0, 0.0), vec2(90.0, 0.0)), color: [0; 3], thick: 4.0 }
    }

    #[test]
    fn marks_go_away_by_themselves_only_when_somebody_wants_it() {
        let (begin, second) = (Instant::now(), Duration::from_secs(1));
        let mut ink = Ink::default();
        ink.add(mark(), begin);
        let late = begin + 100 * second;
        assert_eq!((ink.pass(late), ink.shown(late).collect()), (None, vec![mark()]));
        // The old one gets as much time as a new one.
        ink.set_fades(true, late);
        ink.add(mark(), late + second);
        assert_eq!(ink.pass(late + second), Some(STAYS - second));
        let goes = late + STAYS + GOES / 2;
        assert_eq!(ink.pass(goes), Some(Duration::ZERO));
        let thick: Vec<f32> = ink.shown(goes).map(|mark| mark.thick).collect();
        assert!((thick[0] - 2.0).abs() < 0.01 && thick[1] == 4.0, "{thick:?}");
        ink.pass(late + STAYS + GOES);
        assert_eq!(ink.shown(goes).count(), 1);
        assert_eq!(ink.pass(late + second + STAYS + GOES), None);
        assert!(ink.is_empty() && !ink.can_undo());
    }

    #[test]
    fn what_comes_back_stays_for_as_long_as_something_new() {
        let begin = Instant::now();
        let mut ink = Ink::default();
        ink.set_fades(true, begin);
        ink.add(mark(), begin);
        ink.undo(begin);
        let late = begin + 3 * STAYS;
        ink.redo(late);
        assert_eq!(ink.pass(late), Some(STAYS));
        ink.clear();
        ink.undo(late + STAYS);
        assert_eq!(ink.pass(late + STAYS), Some(STAYS));
    }
}
