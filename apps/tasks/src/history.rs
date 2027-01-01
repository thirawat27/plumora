//! What was measured in the last two minutes.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Each bar stands for this time, however often somebody looks.
const BAR: Duration = Duration::from_secs(2);
/// Of bars, which are two minutes.
pub const LONG: usize = 60;
/// Of bars. As long as that a look also holds for the time after it.
const HOLDS: u64 = 4;

#[derive(Clone, Debug, Default)]
pub struct History {
    begin: Option<Instant>,
    /// Which bar it is from the beginning on, the sum of what was measured in it, and how often that was.
    bars: VecDeque<(u64, f32, u32)>,
}

impl History {
    /// The times have to go on.
    pub fn add(&mut self, at: Instant, value: f32) {
        let begin = *self.begin.get_or_insert(at);
        let number = (at.saturating_duration_since(begin).as_millis() / BAR.as_millis()) as u64;
        match self.bars.back_mut() {
            Some((last, sum, count)) if *last >= number => (*sum, *count) = (*sum + value, *count + 1),
            _ => self.bars.push_back((number, value, 1)),
        }
        while self.bars.front().is_some_and(|(first, ..)| first + (LONG as u64) <= number) {
            self.bars.pop_front();
        }
    }

    /// The last ones up to the newest, which is the last. Nothing where nobody has looked.
    pub fn bars(&self, count: usize) -> Vec<Option<f32>> {
        let mut all = vec![None; count];
        let Some((newest, ..)) = self.bars.back().copied() else { return all };
        let mut after = newest + 1;
        for (number, sum, times) in self.bars.iter().rev() {
            let until = after.min(number + 1 + HOLDS);
            for bar in *number..until {
                let from_end = (newest - bar) as usize;
                if from_end < count {
                    all[count - 1 - from_end] = Some(sum / *times as f32);
                }
            }
            after = *number;
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{History, LONG};

    #[test]
    fn a_bar_is_the_same_time_however_often_somebody_looks() {
        let begin = Instant::now();
        let after = |millis| begin + Duration::from_millis(millis);
        let mut often = History::default();
        for (millis, value) in [(0, 1.0), (500, 2.0), (1000, 3.0), (1500, 2.0), (2000, 6.0), (2500, 8.0)] {
            often.add(after(millis), value);
        }
        assert_eq!(often.bars(4), [None, None, Some(2.0), Some(7.0)]);
        // Every five seconds there are bars in which nobody has looked.
        let mut rarely = History::default();
        rarely.add(begin, 1.0);
        rarely.add(after(5000), 4.0);
        assert_eq!(rarely.bars(3), [Some(1.0), Some(1.0), Some(4.0)]);
        assert_eq!(rarely.bars(1), [Some(4.0)]);
    }

    #[test]
    fn nobody_looks_while_it_rests() {
        let begin = Instant::now();
        let mut history = History::default();
        assert_eq!(history.bars(2), [None, None]);
        history.add(begin, 1.0);
        history.add(begin + Duration::from_secs(20), 2.0);
        let bars = history.bars(LONG);
        assert_eq!(
            bars[LONG - 11..LONG - 5],
            [Some(1.0); 6][..].iter().take(5).copied().chain([None]).collect::<Vec<_>>()
        );
        assert_eq!((bars[LONG - 2], bars[LONG - 1]), (None, Some(2.0)));
        // What is older than two minutes is gone.
        history.add(begin + Duration::from_secs(600), 3.0);
        assert_eq!(history.bars(LONG).iter().flatten().count(), 1);
    }
}
