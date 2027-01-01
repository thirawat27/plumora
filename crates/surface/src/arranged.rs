//! How screens stand beside each other, and the lines of the settings that say so. The page of the settings and the command
//! write the same ones.

use crate::monitors::{Mode, Monitor};

/// What is written here. Everything else that somebody has written of a screen stays.
const WRITTEN: [&str; 11] = ["on", "off", "yes", "no", "true", "false", "size", "rate", "scale", "turn", "place"];

/// As the window manager calls them, for each quarter.
const TURNS: [&str; 4] = ["none", "left", "over", "right"];

/// In hertz. Many screens have 59.94 and 60, which nobody can tell apart.
pub fn whole(rate: u32) -> u32 {
    (rate + 500) / 1000
}

pub fn fastest(modes: &[Mode], size: (u32, u32)) -> Option<usize> {
    let of_size = modes.iter().enumerate().filter(|(_, mode)| mode.size == size);
    of_size.max_by_key(|(_, mode)| mode.rate).map(|(place, _)| place)
}

/// Without room between them, or the pointer could not go from one to the other.
pub fn side_by_side(all: &mut [Monitor]) {
    let mut left = 0;
    for monitor in all.iter_mut().filter(|monitor| monitor.is_on) {
        monitor.place = (left, 0);
        let size = monitor.mode.map(|mode| monitor.modes[mode].size).unwrap_or_default();
        let wide = if monitor.turns % 2 == 1 { size.1 } else { size.0 };
        left += (f64::from(wide) / monitor.scale).ceil() as i32;
    }
}

/// What the settings say of each screen, by its name.
pub type Lines = Vec<(String, String)>;

/// Everything that they say of this one.
pub fn line_of(lines: &Lines, screen: &str) -> String {
    let all = lines.iter().filter(|(name, _)| name == screen).map(|(_, line)| line.as_str());
    all.collect::<Vec<_>>().join(", ")
}

/// The lines for the window manager. Those for screens that are not plugged in stay, and so does what is not written
/// here.
pub fn lines(old: Lines, all: &[Monitor]) -> Lines {
    let was: Vec<String> = all.iter().map(|monitor| line_of(&old, &monitor.name)).collect();
    let is_here = |name: &str| all.iter().any(|monitor| monitor.name == name);
    let mut lines: Vec<_> = old.into_iter().filter(|(name, _)| !is_here(name)).collect();
    for (monitor, was) in all.iter().zip(&was) {
        // Where it is not known whether it adapts, what somebody has written of it stays.
        let knows = |part: &&str| monitor.waits.is_none() || !part.starts_with("adaptive");
        let kept = kept(was).filter(knows).map(String::from);
        if !monitor.is_on {
            lines
                .push((monitor.name.clone(), std::iter::once("off".into()).chain(kept).collect::<Vec<_>>().join(", ")));
            continue;
        }
        let mut parts = vec!["on".to_string()];
        if let Some(mode) = monitor.mode.map(|mode| monitor.modes[mode]) {
            parts.push(format!("size {}x{}", mode.size.0, mode.size.1));
            // A screen that exists only in a program has no rate.
            if mode.rate > 0 {
                parts.push(format!("rate {}", whole(mode.rate)));
            }
        }
        parts.push(format!("scale {}", monitor.scale));
        parts.push(format!("turn {}", TURNS[usize::from(monitor.turns % 4)]));
        parts.push(format!("place {} {}", monitor.place.0, monitor.place.1));
        if let Some(waits) = monitor.waits {
            parts.push(format!("adaptive {}", if waits { "on" } else { "off" }));
        }
        parts.extend(kept);
        lines.push((monitor.name.clone(), parts.join(", ")));
    }
    lines
}

/// The parts of the line of a screen that is not written here.
fn kept(line: &str) -> impl Iterator<Item = &str> {
    line.split(',').map(str::trim).filter(|part| {
        let word = part.split_whitespace().next().unwrap_or_default();
        !word.is_empty() && !WRITTEN.iter().any(|it| it.eq_ignore_ascii_case(word))
    })
}

#[cfg(test)]
mod tests {
    use crate::monitors::{Mode, Monitor};

    use super::{fastest, kept, lines, side_by_side};

    #[test]
    fn screens_stand_beside_each_other_as_they_are_turned_and_scaled() {
        let mode = |size, rate| Mode { size, rate, is_best: false };
        let screen = |name: &str, scale, turns| Monitor {
            name: name.into(),
            is_on: true,
            modes: vec![mode((1920, 1080), 60_000), mode((1920, 1080), 143_981)],
            mode: Some(0),
            scale,
            turns,
            ..Monitor::default()
        };
        let off = Monitor { is_on: false, ..screen("C", 1.0, 0) };
        let mut all = vec![screen("A", 1.5, 0), screen("B", 1.0, 1), off, screen("D", 1.0, 0)];
        all[1].mode = fastest(&all[1].modes, (1920, 1080));
        side_by_side(&mut all);
        let away = ("Z".to_string(), "scale 2".to_string());
        let old = vec![
            away.clone(),
            ("A".into(), "scale 3, hdr on".into()),
            ("C".into(), "profile /c.icc".into()),
            ("A".into(), "margin 20".into()),
        ];
        let lines = lines(old, &all);
        assert_eq!(lines[0], away);
        let told: Vec<&str> = lines[1..].iter().map(|(_, line)| line.as_str()).collect();
        assert_eq!(
            told,
            [
                "on, size 1920x1080, rate 60, scale 1.5, turn none, place 0 0, hdr on, margin 20",
                "on, size 1920x1080, rate 144, scale 1, turn left, place 1280 0",
                "off, profile /c.icc",
                "on, size 1920x1080, rate 60, scale 1, turn none, place 2360 0",
            ]
        );
    }

    #[test]
    fn what_somebody_has_written_by_hand_stays() {
        let line = "on, size 1920x1080, margin 0 0 40 0, HDR on, profile /a b/c.icc, adaptive fullscreen";
        let all: Vec<&str> = kept(line).collect();
        assert_eq!(all, ["margin 0 0 40 0", "HDR on", "profile /a b/c.icc", "adaptive fullscreen"]);
    }
}
