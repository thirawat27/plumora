//! Programs that end by themselves, as whoever has started them hears it.

use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use rustix::process::Signal;

/// Why it has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The kernel has ended it with this signal, or it has done so itself.
    Signal(i32),
    /// It has said so with this number.
    Code(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crashed {
    /// The id of the program, or nothing for what has no .desktop file.
    pub program: String,
    pub name: String,
    /// The file that ran. What it was given is left out, because that can be private.
    pub file: PathBuf,
    /// The number of its process.
    pub process: u32,
    pub why: Why,
    /// How long it ran.
    pub after: Duration,
}

/// What a shell adds to the number of the signal that has ended its program.
const OF_SHELLS: i32 = 128;
/// A program in Rust ends like that when it has found a mistake in itself.
const PANIC: i32 = 101;
/// It was there, but could not run, such as without one of its libraries.
const NEVER: [i32; 2] = [126, 127];
/// Later than that such a number is about something else.
const AT_ONCE: Duration = Duration::from_secs(10);

type Hear = Box<dyn Fn(Crashed) + Send + Sync>;

static HEARS: OnceLock<Hear> = OnceLock::new();

/// From now on this hears of each program that this process has started and that ends by itself. Only the first one counts.
pub fn on_crash(hear: impl Fn(Crashed) + Send + Sync + 'static) {
    let _ = HEARS.set(Box::new(hear));
}

pub(crate) fn tell(crashed: Crashed) {
    if let Some(hear) = HEARS.get() {
        // Whoever has waited for the program has only a small stack.
        thread::spawn(move || hear(crashed));
    }
}

/// Nothing if it ended in order, or because somebody wanted it. A terminal ends with the number of what ran in it, so
/// that `says_own` is false for it, and only a signal counts.
pub(crate) fn why(ended: ExitStatus, after: Duration, says_own: bool) -> Option<Why> {
    let is_crash = |signal: i32| {
        [Signal::ILL, Signal::TRAP, Signal::ABORT, Signal::BUS, Signal::FPE, Signal::SEGV, Signal::SYS]
            .iter()
            .any(|one| one.as_raw() == signal)
    };
    if let Some(signal) = ended.signal() {
        return is_crash(signal).then_some(Why::Signal(signal));
    }
    let code = ended.code().filter(|_| says_own)?;
    match code {
        PANIC => Some(Why::Code(code)),
        code if NEVER.contains(&code) => (after < AT_ONCE).then_some(Why::Code(code)),
        code if is_crash(code - OF_SHELLS) => Some(Why::Signal(code - OF_SHELLS)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;
    use std::time::Duration;

    use super::{Why, why};

    #[test]
    fn only_what_nobody_wanted_counts() {
        let soon = Duration::from_secs(1);
        let signal = |number: i32| why(ExitStatus::from_raw(number), soon, true);
        // SIGHUP, SIGINT, SIGKILL, SIGPIPE and SIGTERM.
        assert!([1, 2, 9, 13, 15].into_iter().all(|number| signal(number).is_none()));
        assert_eq!((signal(11), signal(6)), (Some(Why::Signal(11)), Some(Why::Signal(6))));
        // With a file of its memory.
        assert_eq!(signal(0x80 | 11), Some(Why::Signal(11)));
        let code = |code: i32, after, says_own| why(ExitStatus::from_raw(code << 8), after, says_own);
        assert!([0, 1, 2, 130, 137, 143].into_iter().all(|number| code(number, soon, true).is_none()));
        assert_eq!(code(139, soon, true), Some(Why::Signal(11)));
        assert_eq!(code(101, soon, true), Some(Why::Code(101)));
        assert_eq!(code(127, soon, true), Some(Why::Code(127)));
        assert_eq!(code(127, Duration::from_secs(60), true), None);
        // Somebody has typed something wrong in a shell, and then closed it.
        assert!([127, 139, 101].into_iter().all(|number| code(number, soon, false).is_none()));
    }
}
