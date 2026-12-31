//! The wheel over something that has a sound makes it louder or quieter: over the sign for the sound, and over the button
//! of a program that plays.

use std::time::{Duration, Instant};

use plumora_look::Desktop;
use plumora_look::link::{Act, Level, Player, Sound, SoundAct, Source};

/// How much louder a step makes it, and how far such a step is.
const STEP: f32 = 5.0;
const WHEEL: f32 = 15.0;
/// How long the button of a program says how loud it is.
const TOLD: Duration = Duration::from_millis(1500);

#[derive(Default)]
pub struct Wheel {
    /// What has been turned since the last whole step.
    turned: f32,
    /// The program that somebody has made louder or quieter, and when.
    last: Option<(String, Instant)>,
}

impl Wheel {
    fn steps(&mut self, far: f32) -> f32 {
        self.turned += far / WHEEL;
        let steps = self.turned.trunc();
        self.turned -= steps;
        steps
    }

    /// Of what the computer plays on.
    pub fn turn(&mut self, far: f32, sound: &mut Sound, desktop: &mut Desktop) {
        let steps = self.steps(far);
        if let Some(output) = sound.outputs.iter_mut().find(|output| output.is_chosen) {
            change(Source::Output(output.id.clone()), &mut output.level, steps, desktop);
        }
    }

    /// Of all that this program plays.
    pub fn turn_program(&mut self, far: f32, program: &str, sound: &mut Sound, desktop: &mut Desktop) {
        if !sound.players.iter().any(|player| is_of(player, program, desktop)) {
            return;
        }
        let steps = self.steps(far);
        for player in &mut sound.players {
            if is_of(player, program, desktop) {
                change(Source::Player(player.number), &mut player.level, steps, desktop);
            }
        }
        if far != 0.0 {
            self.last = Some((program.to_string(), Instant::now()));
        }
    }

    /// How loud this program is and for how long that is said, if somebody has just turned the wheel over it.
    pub fn told(&self, program: &str, sound: &Sound, desktop: &Desktop) -> Option<(Level, Duration)> {
        let (_, when) = self.last.as_ref().filter(|(last, _)| last == program)?;
        let rest = TOLD.checked_sub(when.elapsed()).filter(|rest| !rest.is_zero())?;
        let of_it = sound.players.iter().filter(|player| is_of(player, program, desktop));
        of_it.map(|player| player.level).max_by_key(|level| (!level.is_silent, level.loud)).map(|level| (level, rest))
    }
}

/// Whether the button of this program stands for the one that plays. They do not all write their names in the same way.
fn is_of(player: &Player, program: &str, desktop: &Desktop) -> bool {
    let is_it = |name: &str| {
        !name.is_empty() && (name == program || desktop.programs.of_window(name).is_some_and(|it| it.id == program))
    };
    is_it(&player.program) || is_it(&player.name)
}

fn change(source: Source, level: &mut Level, steps: f32, desktop: &mut Desktop) {
    if steps == 0.0 {
        return;
    }
    if level.is_silent && steps > 0.0 {
        level.is_silent = false;
        desktop.act(Act::Sound(SoundAct::Silent(source.clone(), false)));
    }
    let loud = turned(level.loud, steps);
    if loud != level.loud {
        // The next step begins here, also if the answer is not there yet.
        level.loud = loud;
        desktop.act(Act::Sound(SoundAct::Loud(source, loud)));
    }
}

/// The wheel never makes it louder than the device can do well.
fn turned(loud: u16, steps: f32) -> u16 {
    let most = f32::from(loud.max(100));
    (f32::from(loud) + steps * STEP).clamp(0.0, if steps > 0.0 { most } else { f32::from(loud) }) as u16
}

#[cfg(test)]
mod tests {
    use super::{Wheel, turned};

    #[test]
    fn the_wheel_stays_between_nothing_and_all() {
        assert_eq!([turned(40, 1.0), turned(40, -2.0), turned(3, -1.0), turned(98, 1.0)], [45, 30, 0, 100]);
        // One that is louder than that already only becomes quieter.
        assert_eq!([turned(130, 1.0), turned(130, -1.0)], [130, 125]);
    }

    #[test]
    fn many_small_turns_are_a_step() {
        let mut wheel = Wheel::default();
        assert_eq!([6.0, 6.0, 6.0, -24.0].map(|far| wheel.steps(far)), [0.0, 0.0, 1.0, -1.0]);
    }
}
