//! How parts of the processor are said.

/// Of a hundredth. Less than that nobody has to know.
pub fn tenths(part: f32) -> u32 {
    (part * 1000.0).round() as u32
}

/// `12%`, or `0.4%` for little.
pub fn percent(part: f32) -> String {
    match tenths(part) {
        0 => "0%".into(),
        little @ 1..=99 => format!("{}.{}%", little / 10, little % 10),
        much => format!("{}%", (much + 5) / 10),
    }
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn parts_are_short() {
        let is = [(0.0, "0%"), (0.0004, "0%"), (0.004, "0.4%"), (0.099, "9.9%"), (0.125, "13%"), (1.0, "100%")];
        assert!(is.into_iter().all(|(part, text)| percent(part) == text));
    }
}
