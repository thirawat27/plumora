//! Counts down on the bar, after `25m` in the search. While somebody wants to focus, messages wait.

use super::*;

/// What it takes of the bar.
pub(super) const WIDTH: f32 = 86.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timer {
    /// In seconds since 1970, so that it goes on while the desktop starts again.
    end: u64,
    length: u64,
    /// Whether it has silenced the messages, and lets them come again.
    quiet: bool,
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

fn file() -> Option<PathBuf> {
    if cfg!(test) {
        // That of the person who tests stays as it is.
        return None;
    }
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("undora-timer"))
}

/// The one that ran before the desktop started again.
pub(super) fn kept_timer() -> Option<Timer> {
    read(&std::fs::read_to_string(file()?).ok()?)
}

fn read(text: &str) -> Option<Timer> {
    let mut words = text.split_whitespace();
    let (end, length) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    Some(Timer { end, length, quiet: words.next() == Some("quiet") })
}

impl Shell {
    pub fn start_timer(&mut self, length: u64, focus: bool) {
        // One that takes the place of another also takes over its silence.
        let before = self.timer.take().is_some_and(|timer| timer.quiet);
        let timer = Timer { end: now().as_secs() + length, length, quiet: focus && before };
        self.set_timer(timer);
        if before && !focus {
            self.set_quiet(false);
        } else if focus && !before {
            // Messages that the person has silenced stay so at the end.
            let work = || !is_quiet();
            self.worker.ask("quiet", work, move |shell, was_loud| {
                // It can be stopped meanwhile.
                if was_loud && shell.timer == Some(timer) {
                    shell.set_timer(Timer { quiet: true, ..timer });
                    shell.set_quiet(true);
                }
            });
        }
    }

    fn set_timer(&mut self, timer: Timer) {
        self.timer = Some(timer);
        if let Some(file) = file() {
            let quiet = if timer.quiet { "quiet" } else { "loud" };
            if let Err(error) = std::fs::write(file, format!("{} {} {quiet}\n", timer.end, timer.length)) {
                eprintln!("the timer was not kept: {error}");
            }
        }
    }

    fn stop_timer(&mut self) -> Option<Timer> {
        if let Some(file) = file() {
            _ = std::fs::remove_file(file);
        }
        self.timer.take()
    }

    /// Tells the person that the time is up. Every bar looks at it, also one that does not show the timer.
    /// Returns how long it still takes.
    pub(super) fn follow_timer(&mut self) -> Option<Duration> {
        let timer = self.timer?;
        let left = Duration::from_secs(timer.end).saturating_sub(now());
        if !left.is_zero() {
            return Some(left);
        }
        self.stop_timer();
        self.cheer = Some(std::time::Instant::now());
        // The messages come again first, or this one would wait too.
        let again = if !timer.quiet {
            ""
        } else if crate::notices::is_old() {
            "makoctl mode -r do-not-disturb; "
        } else {
            self.set_quiet(false);
            ""
        };
        let script = format!(
            "{again}undora sound complete & exec notify-send --app-name=timer \
             --icon=undora-timer --urgency=critical --hint=boolean:suppress-sound:true \"$1\" \"$2\""
        );
        let title = self.say(Word::TimeIsUp);
        run(&["sh", "-c", &script, "sh", title, &clock(timer.length)]);
        None
    }

    /// The time that is left, and a ring that becomes shorter. A click stops it.
    pub(super) fn show_timer(&mut self, ui: &mut Ui, place: Rect) {
        let Some(timer) = self.timer else { return };
        let left = Duration::from_secs(timer.end).saturating_sub(now());
        let r = spot(ui, "timer", place, false);
        // Its time would be read out every second.
        named(ui, &r, &format!("{} {}", self.say(Word::Timer), clock(timer.length)));
        let (color, accent, ground) = (ui.surface.text(), ui.ctx.theme.accent, ui.surface.fill());
        // A bar at the side has room for the sign alone. Its size makes parts of a point of its width.
        let is_narrow = place.width() < BUTTON + 2.0;
        let sign = self.turn(place, rect(place.min.x + 8.0, place.min.y, 20.0, place.height())).center();
        let sign = if is_narrow { place.center() } else { sign };
        if r.hovered {
            ui.painter().icon(sign, 18.0, icons::CLOSE, color);
        } else {
            let part = left.as_secs_f32() / timer.length.max(1) as f32;
            let full = std::f32::consts::TAU;
            ui.painter().arc(sign, 8.0, 3.0, 0.0, full, [ground; 2]);
            ui.painter().arc(sign, 8.0, 3.0, 0.0, full * part.clamp(0.0, 1.0), [accent; 2]);
        }
        let text = rect(place.min.x + 34.0, place.min.y, place.width() - 38.0, place.height());
        let style = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        // It shows 25:00 for the whole first second.
        let whole = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        if !is_narrow {
            self.write(ui, self.turn(place, text), &clock(whole), style, color);
        }
        if r.clicked && self.stop_timer().is_some_and(|timer| timer.quiet) {
            self.set_quiet(false);
        }
        let next = Duration::from_nanos(u64::from(left.subsec_nanos()) + 1_000_000);
        ui.ctx.request_repaint_after(next);
    }
}

pub(super) fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// The time in words such as `25m`, `1h 30m`, `90 s` or `10 นาที`, in seconds, up to a day.
pub(super) fn time_in(text: &str) -> Option<u64> {
    const PARTS: [(&[&str], u64); 3] = [
        (&["h", "hr", "hour", "hours", "ชม.", "ชม", "ชั่วโมง"], 3600),
        (&["m", "min", "mins", "minute", "minutes", "น.", "นาที"], 60),
        (&["s", "sec", "secs", "second", "seconds", "วิ", "วินาที"], 1),
    ];
    let (mut rest, mut all) = (text.trim(), 0_u64);
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit())?;
        let value: u64 = rest[..digits].parse().ok()?;
        rest = rest[digits..].trim_start();
        let end = rest.find(|c: char| c.is_ascii_digit() || c.is_whitespace()).unwrap_or(rest.len());
        let (_, factor) = PARTS.iter().find(|(names, _)| names.contains(&&rest[..end]))?;
        all = all.checked_add(value.checked_mul(*factor)?)?;
        rest = rest[end..].trim_start();
    }
    (1..=86_400).contains(&all).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_understood() {
        let all = [("25m", 1500), ("1h 30m", 5400), ("1h30m", 5400), ("90 s", 90), ("10 นาที", 600)];
        for (text, seconds) in all {
            assert_eq!(time_in(text), Some(seconds), "{text}");
        }
        for text in
            ["", "25", "m", "0m", "25h", "5 km", "99999999999999999999m", "5m x", "18446744073709551615h"]
        {
            assert_eq!(time_in(text), None, "{text}");
        }
        assert_eq!([clock(1500), clock(5405), clock(9)], ["25:00", "1:30:05", "00:09"]);
    }

    #[test]
    fn a_timer_goes_on_after_a_restart() {
        assert_eq!(read("100 60 quiet\n"), Some(Timer { end: 100, length: 60, quiet: true }));
        assert_eq!(read("100 60 loud\n"), Some(Timer { end: 100, length: 60, quiet: false }));
        assert_eq!(read("x"), None);
    }

    #[test]
    fn messages_wait_while_somebody_wants_to_focus() {
        let mut shell = Shell::default();
        let was_loud = !is_quiet();
        let wait = |shell: &mut Shell| {
            while shell.worker.is_busy("quiet") {
                std::thread::sleep(Duration::from_millis(5));
            }
            shell.hear();
        };
        shell.start_timer(60, true);
        wait(&mut shell);
        assert_eq!((shell.quiet, shell.timer.map(|timer| timer.quiet)), (was_loud, Some(was_loud)));
        // One without focus lets them come again, and one that was stopped at once never held them back.
        shell.start_timer(60, false);
        assert!(!shell.quiet && !shell.timer.unwrap().quiet);
        shell.start_timer(60, true);
        shell.stop_timer();
        wait(&mut shell);
        assert!(!shell.quiet);
    }
}
