//! What an alarm and the events of the desktop sound like. It is made here, so that there is no file that could be missing.

use std::f32::consts::TAU;

/// In a second. More would be nothing that somebody hears in these.
pub const RATE: u32 = 22_050;
/// It begins softly, and is as loud as it gets after so many seconds.
const RISES: f32 = 15.0;
const SOFT: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    Bells,
    /// Notes that go up.
    Morning,
    Beeps,
}

/// What happens on the desktop. Each is short, and only heard once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    Message,
    /// Such as a battery that is nearly empty.
    Urgent,
    Plugged,
    Unplugged,
    /// How loud it is now.
    Volume,
}

/// One note: when it begins, how high it is, and how long it takes until little of it is left, in seconds.
type Note = (f32, f32, f32);

/// The notes, how long all of it is, and the tones above each note with their weight.
type Notes = (&'static [Note], f32, &'static [(f32, f32)]);

/// Soft tones like those of a small bell made of wood.
const WOOD: &[(f32, f32)] = &[(1.0, 0.75), (3.0, 0.12), (4.2, 0.05)];

impl Chime {
    fn notes(self) -> Notes {
        match self {
            Self::Message => (&[(0.0, 784.0, 0.3), (0.11, 1174.7, 0.5)], 0.8, WOOD),
            Self::Urgent => (&[(0.0, 659.3, 0.4), (0.17, 659.3, 0.4), (0.34, 493.9, 0.7)], 1.1, WOOD),
            Self::Plugged => (&[(0.0, 523.3, 0.3), (0.09, 784.0, 0.4)], 0.6, WOOD),
            Self::Unplugged => (&[(0.0, 784.0, 0.3), (0.09, 523.3, 0.4)], 0.6, WOOD),
            Self::Volume => (&[(0.0, 880.0, 0.12)], 0.2, WOOD),
        }
    }

    /// From its begin to its end.
    pub fn samples(self) -> Vec<f32> {
        made(self.notes())
    }
}

impl Tune {
    fn notes(self) -> Notes {
        match self {
            // The tones of a bell are no whole multiples of each other.
            Self::Bells => (
                &[(0.0, 659.3, 0.7), (0.45, 523.3, 0.9), (0.9, 784.0, 1.1)],
                2.6,
                &[(1.0, 0.55), (2.76, 0.25), (5.4, 0.1), (0.5, 0.1)],
            ),
            Self::Morning => (
                &[(0.0, 392.0, 0.5), (0.25, 493.9, 0.5), (0.5, 587.3, 0.5), (0.75, 784.0, 0.9), (1.5, 587.3, 0.8)],
                3.0,
                &[(1.0, 0.8), (2.0, 0.15), (3.0, 0.05)],
            ),
            Self::Beeps => (
                &[(0.0, 988.0, 0.0), (0.2, 988.0, 0.0), (0.4, 988.0, 0.0), (0.6, 988.0, 0.0)],
                1.4,
                &[(1.0, 0.7), (3.0, 0.3)],
            ),
        }
    }

    /// One round of it. The next one can follow without a gap.
    pub fn round(self) -> Vec<f32> {
        made(self.notes())
    }
}

fn made((notes, long, tones): Notes) -> Vec<f32> {
    let mut round = vec![0.0; (long * RATE as f32) as usize];
    for &(begins, high, fades) in notes {
        let begins = (begins * RATE as f32) as usize;
        for (place, all) in round[begins..].iter_mut().enumerate() {
            let time = place as f32 / RATE as f32;
            // A beep has an end, and what fades is over when the round is.
            let left = if fades == 0.0 {
                ((0.11 - time) / 0.01).clamp(0.0, 1.0)
            } else {
                let end = (long - time - begins as f32 / RATE as f32) / 0.1;
                (-time / (0.35 * fades)).exp() * end.clamp(0.0, 1.0)
            };
            if left == 0.0 {
                break;
            }
            let tone = |(of, weight): &(f32, f32)| weight * (TAU * high * of * time).sin();
            // Without a moment to begin it would click.
            *all += 0.5 * left * (time / 0.005).min(1.0) * tones.iter().map(tone).sum::<f32>();
        }
    }
    round
}

/// So loud it is after so many samples.
pub fn loud(sample: u64) -> f32 {
    let time = sample as f32 / RATE as f32;
    SOFT + (1.0 - SOFT) * (time / RISES).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::{Chime, RATE, Tune, loud};

    #[test]
    fn every_tune_is_heard_and_never_too_loud_or_with_a_click() {
        for tune in [Tune::Bells, Tune::Morning, Tune::Beeps] {
            let round = tune.round();
            let most = round.iter().fold(0.0_f32, |most, sample| most.max(sample.abs()));
            assert!((0.2..=1.0).contains(&most), "{tune:?} {most}");
            assert!(round.len() > RATE as usize);
            assert!(round[0].abs() < 0.01 && round[round.len() - 1].abs() < 0.01, "{tune:?}");
            let step = round.windows(2).fold(0.0_f32, |most, two| most.max((two[1] - two[0]).abs()));
            assert!(step < 0.6, "{tune:?} {step}");
        }
        for chime in [Chime::Message, Chime::Urgent, Chime::Plugged, Chime::Unplugged, Chime::Volume] {
            let samples = chime.samples();
            let most = samples.iter().fold(0.0_f32, |most, sample| most.max(sample.abs()));
            assert!((0.2..=1.0).contains(&most), "{chime:?} {most}");
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.01, "{chime:?}");
        }
        assert!(loud(0) < 0.3 && loud(u64::from(RATE) * 60) == 1.0);
    }
}
