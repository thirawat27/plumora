//! Leaving: what one can choose, and what has to happen before the computer goes off. No work is lost without somebody
//! saying so: all windows are asked to close first, and those that stay are named.

use std::time::{Duration, Instant};

use plumora_look::link::{Block, Leave, NotLeft, Ways, WhyNot};
use plumora_look::surface::{Window, WindowId};

/// So long nobody hears of a program that takes its time to close.
pub const MOMENT: Duration = Duration::from_millis(1500);
/// The answer about the computer comes at once, or it is not needed.
const ANSWER: Duration = Duration::from_millis(1500);

/// How far somebody has come with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    Choose,
    /// The first one waits until it is known what the computer can do now.
    Looks(Leave, Instant),
    /// These programs do not want it.
    Blocked(Leave, Vec<Block>),
    /// Since then the windows are closing.
    Closes(Leaves, Instant),
    Goes(Leaves),
    Failed(NotLeft),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Leaves {
    pub leave: Leave,
    /// Also against those who block it.
    pub anyway: bool,
    /// Those that were asked to close. What comes later is mostly a question about one of them.
    pub asked: Vec<WindowId>,
}

/// What has to be done now.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Close(Vec<WindowId>),
    Go { leave: Leave, anyway: bool },
}

/// What can be chosen on the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Leave(Leave),
    /// Goes to this window, and stays.
    Window(WindowId),
    Stay,
    Anyway,
}

/// In the order in which they stand beside each other: the first one harms nothing.
pub fn choices(ways: &Ways) -> Vec<Leave> {
    [Leave::Lock, Leave::Sleep, Leave::Hibernate, Leave::LogOut, Leave::Restart, Leave::Off]
        .into_iter()
        .filter(|leave| leave.is_of_session() || way(ways, *leave).is_some())
        .collect()
}

/// Whether somebody may be asked for a password, or nothing if it cannot be done.
pub fn way(ways: &Ways, leave: Leave) -> Option<bool> {
    ways.all.iter().find(|way| way.leave == leave).map(|way| way.asks)
}

impl Stage {
    /// Somebody has chosen it. `is_known` says whether the ways are those of now.
    pub fn choose(
        &mut self,
        leave: Leave,
        (ways, is_known): (&Ways, bool),
        windows: &[Window],
        now: Instant,
    ) -> Option<Step> {
        if !leave.is_of_session() && !is_known {
            *self = Self::Looks(leave, now);
            return None;
        }
        let blocks: Vec<Block> = ways.blocks.iter().filter(|block| block.is_against(leave)).cloned().collect();
        if !leave.is_of_session() && way(ways, leave).is_none() {
            *self = Self::Failed(NotLeft { leave, why: WhyNot::Unable });
            return None;
        }
        if !blocks.is_empty() {
            *self = Self::Blocked(leave, blocks);
            return None;
        }
        self.begin(leave, false, windows, now)
    }

    fn begin(&mut self, leave: Leave, anyway: bool, windows: &[Window], now: Instant) -> Option<Step> {
        let asked: Vec<WindowId> = windows.iter().map(|window| window.id).collect();
        let leaves = Leaves { leave, anyway, asked };
        if !leave.ends_programs() || leaves.asked.is_empty() {
            *self = Self::Goes(leaves);
            return Some(Step::Go { leave, anyway });
        }
        let close = leaves.asked.clone();
        *self = Self::Closes(leaves, now);
        Some(Step::Close(close))
    }

    /// Somebody does not want to wait any longer, whatever is lost.
    pub fn anyway(&mut self, windows: &[Window], now: Instant) -> Option<Step> {
        match self.clone() {
            Self::Blocked(leave, _) => self.begin(leave, true, windows, now),
            Self::Closes(leaves, _) => Some(self.go(leaves)),
            _ => None,
        }
    }

    fn go(&mut self, leaves: Leaves) -> Step {
        let step = Step::Go { leave: leaves.leave, anyway: leaves.anyway };
        *self = Self::Goes(leaves);
        step
    }

    /// Something may have changed meanwhile.
    pub fn go_on(&mut self, ways: (&Ways, bool), windows: &[Window], now: Instant) -> Option<Step> {
        match self.clone() {
            Self::Looks(leave, since) if ways.1 || now >= since + ANSWER => {
                self.choose(leave, (ways.0, true), windows, now)
            }
            Self::Closes(leaves, _) if windows.is_empty() => Some(self.go(leaves)),
            _ => None,
        }
    }

    /// Where somebody has to go for this window: to its question, if its program has just asked one.
    pub fn question(&self, window: WindowId, windows: &[Window]) -> WindowId {
        let Self::Closes(leaves, _) = self else { return window };
        question(&leaves.asked, window, windows)
    }

    /// When to look again although nothing happens.
    pub fn due(&self) -> Option<Instant> {
        match self {
            Self::Looks(_, since) => Some(*since + ANSWER),
            Self::Closes(_, since) => Some(*since + MOMENT),
            _ => None,
        }
    }

    /// The windows that are still open, once that is worth a word.
    pub fn stay<'a>(&self, windows: &'a [Window], now: Instant) -> Vec<&'a Window> {
        let Self::Closes(leaves, since) = self else { return Vec::new() };
        stay(&leaves.asked, *since, windows, now)
    }
}

/// Of the windows that were `asked` to close, this one may have a newer one with a question.
pub fn question(asked: &[WindowId], window: WindowId, windows: &[Window]) -> WindowId {
    let Some(own) = windows.iter().find(|it| it.id == window) else { return window };
    let is_new = |it: &&Window| it.program == own.program && !asked.contains(&it.id);
    windows.iter().filter(is_new).map(|it| it.id).max().unwrap_or(window)
}

/// Those that were `asked` and are still open, or what else there is, once that is worth a word.
pub fn stay<'a>(asked: &[WindowId], since: Instant, windows: &'a [Window], now: Instant) -> Vec<&'a Window> {
    if now < since + MOMENT {
        return Vec::new();
    }
    let known: Vec<&Window> = windows.iter().filter(|window| asked.contains(&window.id)).collect();
    if known.is_empty() { windows.iter().collect() } else { known }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use plumora_look::link::{Block, Leave, WayOut, Ways, WhyNot};
    use plumora_look::surface::{Window, WindowId};

    use super::{ANSWER, MOMENT, Stage, Step, choices};

    fn ways() -> Ways {
        let all = [Leave::Sleep, Leave::Restart, Leave::Off].map(|leave| WayOut { leave, asks: false }).to_vec();
        Ways { all, ..Ways::default() }
    }

    fn window(id: u32) -> Window {
        Window { id: WindowId(id), ..Window::default() }
    }

    fn go(leave: Leave, anyway: bool) -> Option<Step> {
        Some(Step::Go { leave, anyway })
    }

    #[test]
    fn one_can_always_log_out() {
        assert_eq!(choices(&Ways::default()), [Leave::Lock, Leave::LogOut]);
        assert_eq!(choices(&ways()), [Leave::Lock, Leave::Sleep, Leave::LogOut, Leave::Restart, Leave::Off]);
    }

    #[test]
    fn it_goes_on_when_the_last_window_has_closed() {
        let (mut stage, now, ways) = (Stage::Choose, Instant::now(), ways());
        let all = [window(1), window(2)];
        let step = stage.choose(Leave::Off, (&ways, true), &all, now);
        assert_eq!(step, Some(Step::Close(vec![WindowId(1), WindowId(2)])));
        assert!(stage.stay(&all, now).is_empty());
        // The third one asks whether the second is to be saved, and the first has closed.
        let left = [window(2), window(3)];
        assert_eq!(stage.go_on((&ways, true), &left, now + MOMENT), None);
        let ids: Vec<u32> = stage.stay(&left, now + MOMENT).iter().map(|window| window.id.0).collect();
        assert_eq!(ids, [2]);
        assert_eq!(stage.question(WindowId(2), &left), WindowId(3));
        assert_eq!(stage.go_on((&ways, true), &[], now + MOMENT), go(Leave::Off, false));
        assert_eq!(stage.go_on((&ways, true), &[], now + MOMENT), None);
    }

    #[test]
    fn nothing_goes_against_a_window_unless_somebody_says_so() {
        let (mut stage, now, all) = (Stage::Choose, Instant::now(), [window(1)]);
        stage.choose(Leave::LogOut, (&Ways::default(), false), &all, now);
        assert_eq!(stage.go_on((&Ways::default(), true), &all, now + MOMENT * 1000), None);
        assert_eq!(stage.anyway(&all, now), go(Leave::LogOut, false));
    }

    #[test]
    fn whoever_blocks_it_is_named_first() {
        let block = Block { who: "Discs".into(), why: "Writes".into(), sleep: true, off: false };
        let (ways, all, now) = (Ways { blocks: vec![block.clone()], ..ways() }, [window(1)], Instant::now());
        let mut stage = Stage::Choose;
        assert_eq!(stage.choose(Leave::Sleep, (&ways, true), &all, now), None);
        assert_eq!(stage, Stage::Blocked(Leave::Sleep, vec![block]));
        // The windows stay open, because nothing is lost.
        assert_eq!(stage.anyway(&all, now), go(Leave::Sleep, true));
        let mut stage = Stage::Choose;
        assert_eq!(stage.choose(Leave::Off, (&ways, true), &[], now), go(Leave::Off, false));
    }

    #[test]
    fn it_waits_for_what_the_computer_can_do_now() {
        let (mut stage, now, ways) = (Stage::Choose, Instant::now(), ways());
        assert_eq!(stage.choose(Leave::Sleep, (&Ways::default(), false), &[], now), None);
        assert_eq!(stage.go_on((&Ways::default(), false), &[], now), None);
        assert_eq!(stage.go_on((&ways, true), &[], now), go(Leave::Sleep, false));
        let mut stage = Stage::Looks(Leave::Hibernate, now);
        stage.go_on((&ways, false), &[], now + ANSWER);
        assert!(matches!(stage, Stage::Failed(failed) if failed.why == WhyNot::Unable));
    }
}
