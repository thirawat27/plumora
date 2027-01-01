//! Whether the desktop draws in time, and what takes the longest.

use std::collections::BTreeMap;
use std::io::Write;
use std::time::{Duration, Instant};

use plumora_link::{Frame, ScreenTimes, State, Topic};
use serde_json::json;

use crate::daemon::talk;
use crate::failure::Failure;

/// How long it looks, in seconds.
pub const USUAL: &str = "5";
const MOST: u64 = 3600;
/// A screen that shows 60 pictures in a second waits so many microseconds for each.
const TIME: u32 = 16_667;

pub fn show(out: &mut impl Write, seconds: &str, json: bool) -> Result<(), Failure> {
    let wrong = || Failure::Asked(format!("the seconds have to be from 1 to {MOST}"));
    let seconds = seconds.parse().ok().filter(|it| (1..=MOST).contains(it)).ok_or_else(wrong)?;
    let mut talk = talk()?;
    talk.follow(&[Topic::Frames])?;
    let end = Instant::now() + Duration::from_secs(seconds);
    let (mut parts, mut screens) = (BTreeMap::new(), Vec::new());
    while let Some(state) = talk.state_until(end)? {
        match state {
            State::Frame(frame) if json => writeln!(out, "{}", json!(frame))?,
            State::Times(all) if json => all.iter().try_for_each(|it| writeln!(out, "{}", json!(it)))?,
            State::Frame(frame) => {
                parts.entry((frame.program.clone(), frame.part.clone())).or_insert_with(Part::default).add(frame);
            }
            // They are of the last pictures, and so the last ones count.
            State::Times(all) => screens = all,
            _ => {}
        }
        out.flush()?;
    }
    if json {
        return Ok(());
    }
    tell(out, &parts)?;
    tell_screens(out, &screens)
}

fn tell_screens(out: &mut impl Write, all: &[ScreenTimes]) -> Result<(), Failure> {
    for it in all {
        let [mean, longest, room] = [it.mean, it.longest, it.room].map(|time| millis(time.into()));
        writeln!(
            out,
            "screen {}, in ms: usual {mean}, slowest {longest}, and {room} until the next picture. Late: {}",
            it.screen, it.late
        )?;
    }
    Ok(())
}

#[derive(Default)]
struct Part {
    count: u32,
    /// Those that were not ready for the next picture of the screen.
    late: u32,
    all: u64,
    slowest: Frame,
}

impl Part {
    fn add(&mut self, frame: Frame) {
        let whole = frame.whole();
        self.count += 1;
        self.late += u32::from(whole > TIME);
        self.all += u64::from(whole);
        if whole >= self.slowest.whole() {
            self.slowest = frame;
        }
    }
}

fn millis(micros: u64) -> String {
    format!("{}.{}", micros / 1000, micros % 1000 / 100)
}

fn tell(out: &mut impl Write, parts: &BTreeMap<(String, String), Part>) -> Result<(), Failure> {
    if parts.is_empty() {
        writeln!(out, "nothing was drawn: move something while this runs")?;
        return Ok(());
    }
    writeln!(out, "{:<28} {:>8} {:>6} {:>10} {:>10}", "part", "pictures", "late", "usual ms", "slowest ms")?;
    for ((program, part), it) in parts {
        let name = if program == part { program.clone() } else { format!("{program} {part}") };
        let (usual, slowest) = (millis(it.all / u64::from(it.count.max(1))), millis(it.slowest.whole().into()));
        writeln!(out, "{name:<28} {:>8} {:>6} {usual:>10} {slowest:>10}", it.count, it.late)?;
    }
    let Some(slowest) = parts.values().map(|it| &it.slowest).max_by_key(|it| it.whole()) else { return Ok(()) };
    let steps = slowest.work().map(|(name, time)| format!("{name} {}", millis(time.into()))).join(", ");
    writeln!(out, "the slowest is of {}, in ms: {steps}", slowest.program)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use plumora_link::{Frame, ScreenTimes};

    use super::{Part, tell, tell_screens};

    #[test]
    fn a_screen_says_how_long_its_pictures_take() {
        let times = ScreenTimes { screen: "DP-1".into(), room: 6944, mean: 1187, longest: 3018, late: 2 };
        let mut out = Vec::new();
        assert!(tell_screens(&mut out, &[times]).is_ok());
        let said = String::from_utf8(out).unwrap();
        assert_eq!(said, "screen DP-1, in ms: usual 1.1, slowest 3.0, and 6.9 until the next picture. Late: 2\n");
    }

    #[test]
    fn the_slowest_picture_says_what_took_so_long() {
        let frame =
            |laid, drawn| Frame { program: "plumora-bar".into(), laid, drawn, seen: 90_000, ..Frame::default() };
        let mut part = Part::default();
        [frame(1000, 2000), frame(500, 20_500), frame(1000, 2000)].into_iter().for_each(|it| part.add(it));
        let mut out = Vec::new();
        assert!(tell(&mut out, &BTreeMap::from([(("plumora-bar".into(), "popup".into()), part)])).is_ok());
        let said = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = said.lines().collect();
        assert!(lines[1].split_whitespace().eq(["plumora-bar", "popup", "3", "1", "9.0", "21.0"]), "{said}");
        assert_eq!(lines[2], "the slowest is of plumora-bar, in ms: waited 0.0, laid 0.5, drawn 20.5");
    }
}
