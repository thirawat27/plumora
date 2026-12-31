//! The programs that make the desktop, beside the window manager. One that crashes comes back.

use std::collections::VecDeque;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::door::Door;
use crate::programs::place_of;

/// In this order, so that the first window already has a title.
const ALL: [&str; 2] = ["plumora-frames", "plumora-bar"];

/// Before it is started again. A window manager that ends takes them along, and then so does the session.
const PAUSE: Duration = Duration::from_secs(1);

/// `surroundings` is what they find the window manager with.
pub fn start(surroundings: &[(&'static str, String)], door: Door) {
    let door = Arc::new(door);
    for name in ALL {
        let mut command = Command::new(place_of(name));
        // The connection is its input.
        command.env_remove("DISPLAY").envs(surroundings.iter().cloned()).env("WAYLAND_SOCKET", "0");
        let door = Arc::clone(&door);
        thread::spawn(move || keep(name, &mut command, &door));
    }
}

fn keep(name: &str, command: &mut Command, door: &Door) {
    let mut starts = Starts::default();
    while starts.may_start(Instant::now()) {
        match door.connect().and_then(|connection| command.stdin(connection).status()) {
            Ok(ended) => eprintln!("plumora-session: {name} has ended: {ended}"),
            Err(error) => {
                eprintln!("plumora-session: cannot start {name}: {error}");
                return;
            }
        }
        thread::sleep(PAUSE);
    }
    eprintln!("plumora-session: {name} ends again and again, and is left out");
}

/// When a program was started. One that never gets far must not keep the computer busy.
#[derive(Default)]
struct Starts(VecDeque<Instant>);

impl Starts {
    const MOST: usize = 5;
    const WITHIN: Duration = Duration::from_secs(60);

    fn may_start(&mut self, now: Instant) -> bool {
        self.0.retain(|start| now.duration_since(*start) < Self::WITHIN);
        self.0.push_back(now);
        self.0.len() <= Self::MOST
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Starts;

    #[test]
    fn a_program_that_ends_at_once_is_left_out() {
        let begin = Instant::now();
        let at = |seconds| begin + Duration::from_secs(seconds);
        let mut starts = Starts::default();
        assert!((0..5).all(|second| starts.may_start(at(second))));
        assert!(!starts.may_start(at(5)));
        let mut starts = Starts::default();
        assert!((0..50).all(|count| starts.may_start(at(count * 13))));
    }
}
