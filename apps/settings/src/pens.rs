//! Pens of drawing tablets and of screens: which there are, and how each is used.

use std::fs;

/// The names of all pens that the computer has now. Everybody can read that, on every system.
pub fn pens() -> Vec<String> {
    named(&fs::read_to_string("/proc/bus/input/devices").unwrap_or_default())
}

/// `text` has a few lines for each device. Those that know of a pen have a certain bit among their keys.
fn named(text: &str) -> Vec<String> {
    const PEN: usize = 0x140;
    const BITS: usize = usize::BITS as usize;
    let mut all: Vec<String> = Vec::new();
    for device in text.split("\n\n") {
        let after = |start: &str| device.lines().find_map(|line| line.strip_prefix(start));
        // The last word has the lowest bits.
        let word = after("B: KEY=").and_then(|keys| keys.split_whitespace().rev().nth(PEN / BITS));
        let is_pen = word
            .and_then(|word| usize::from_str_radix(word, 16).ok())
            .is_some_and(|word| word >> (PEN % BITS) & 1 == 1);
        let name = after("N: Name=").map(|name| name.trim().trim_matches('"').trim());
        if let Some(name) = name.filter(|name| is_pen && !name.is_empty() && !all.iter().any(|known| known == name)) {
            all.push(name.into());
        }
    }
    all
}

/// The name as it can stand in a line, where `?` is any sign.
pub fn line_name(name: &str) -> String {
    name.replace(['=', '"', '#', '*'], "?")
}

/// How one pen is used, in the words of the window manager, with commas between them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Use(Vec<(String, String)>);

impl Use {
    pub fn read(text: &str) -> Self {
        let part = |part: &str| {
            let (word, is) = part.trim().split_once(' ')?;
            Some((word.to_string(), is.trim().to_string()))
        };
        Self(text.split(',').filter_map(part).collect())
    }

    /// Of `area`, for example. Empty if nobody has said anything.
    pub fn get(&self, word: &str) -> &str {
        self.0.iter().rev().find(|(known, _)| known == word).map_or("", |(_, is)| is)
    }

    /// Nothing takes it away. The other words stay as they are.
    pub fn set(&mut self, word: &str, is: &str) {
        self.0.retain(|(known, _)| known != word);
        if !is.is_empty() {
            self.0.push((word.into(), is.into()));
        }
    }

    pub fn write(&self) -> String {
        self.0.iter().map(|(word, is)| format!("{word} {is}")).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::{Use, line_name, named};

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn only_what_knows_of_a_pen_is_one() {
        let text = "I: Bus=0003 Vendor=056a Product=037a Version=0110\nN: Name=\"Wacom One by Wacom S Pen\"\nP: Phys=\n\
                    B: PROP=1\nB: EV=1b\nB: KEY=1c03 0 0 0 0 0\nB: ABS=1000003\n\n\
                    I: Bus=0018 Vendor=04f3\nN: Name=\"ELAN Touchpad\"\nB: KEY=e520 10000 0 0 0 0\n\n\
                    N: Name=\"AT Translated Set 2 keyboard\"\nB: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe\n";
        assert_eq!(named(text), ["Wacom One by Wacom S Pen"]);
        assert_eq!(named(""), [""; 0]);
        assert_eq!(line_name("A=B \"C\""), "A?B ?C?");
    }

    #[test]
    fn a_change_leaves_the_other_words_alone() {
        let mut pen = Use::read("screen DP-1, area 0% 0% 50% 100%, calibrate 1 0 0 0 1 0");
        assert_eq!((pen.get("area"), pen.get("turn")), ("0% 0% 50% 100%", ""));
        pen.set("turn", "over");
        pen.set("area", "");
        assert_eq!(pen.write(), "screen DP-1, calibrate 1 0 0 0 1 0, turn over");
        assert_eq!(Use::read("").write(), "");
    }
}
