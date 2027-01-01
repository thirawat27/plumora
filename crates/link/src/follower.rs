//! Following the daemon beside other work, for what is on the screen all the time.

use std::io::{self, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use plumora_base::complain;

use crate::casts::Cast;
use crate::message::{Act, Ask, State, Told, Topic, VERSION};
use crate::wire::{Lines, line};

/// How long a daemon that has gone gets before it is looked for again.
const AGAIN: Duration = Duration::from_millis(500);

/// Never waits. When the daemon ends, the last that it told stays right until there is a new one.
#[derive(Debug)]
pub struct Follower {
    place: PathBuf,
    topics: Vec<Topic>,
    /// What this program shows to others, for everybody to know.
    cast: Option<Cast>,
    link: Option<(UnixStream, Lines)>,
    /// When to look for the daemon.
    due: Instant,
    /// Of the last one that was asked.
    number: u64,
}

impl Follower {
    pub fn new(place: PathBuf, topics: &[Topic]) -> Self {
        Self { place, topics: topics.to_vec(), cast: None, link: None, due: Instant::now(), number: 0 }
    }

    /// From now on it wants to hear of these. What is new among them is told as it is now.
    pub fn follow(&mut self, topics: &[Topic]) {
        if self.topics == topics {
            return;
        }
        self.topics = topics.to_vec();
        self.say(&Ask::Follow(self.topics.clone()));
    }

    /// What this program shows to others from now on, until it ends. A new daemon hears it as well.
    pub fn show(&mut self, cast: Cast) {
        if self.cast.as_ref() != Some(&cast) {
            self.cast = Some(cast.clone());
            self.say(&Ask::Cast(cast));
        }
    }

    /// Has something to read when `take` has something to tell.
    pub fn file(&self) -> Option<BorrowedFd<'_>> {
        self.link.as_ref().map(|(socket, _)| socket.as_fd())
    }

    /// When `take` should be called although there is nothing to read.
    pub fn due(&self) -> Option<Instant> {
        self.link.is_none().then_some(self.due)
    }

    /// What has changed since the last time.
    pub fn take(&mut self) -> Vec<State> {
        if self.link.is_none() && self.due <= Instant::now() {
            self.link = self.begin().ok();
            self.due = Instant::now() + AGAIN;
        }
        let mut states = Vec::new();
        while let Some((socket, lines)) = &mut self.link {
            match lines.read(&*socket) {
                Ok(told) => {
                    for told in told {
                        match told {
                            Told::State(state) => states.push(state),
                            Told::Answer(_, Err(why)) => complain!("the daemon did not do it: {why}"),
                            Told::Hello(_) | Told::Answer(_, Ok(())) => {}
                        }
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => self.lose(),
            }
        }
        states
    }

    /// Says whether there is a daemon that hears it.
    pub fn act(&mut self, act: Act) -> bool {
        self.number += 1;
        self.say(&Ask::Act(self.number, act))
    }

    fn say(&mut self, ask: &Ask) -> bool {
        let text = line(ask);
        let Some((socket, _)) = &mut self.link else { return false };
        // A daemon that has not read for so long that nothing more fits is as good as gone.
        let is_said = socket.write_all(text.as_bytes()).is_ok();
        if !is_said {
            self.lose();
        }
        is_said
    }

    fn begin(&self) -> io::Result<(UnixStream, Lines)> {
        let mut socket = UnixStream::connect(&self.place)?;
        socket.set_nonblocking(true)?;
        let cast = self.cast.iter().map(|cast| line(&Ask::Cast(cast.clone()))).collect::<String>();
        let text = line(&Ask::Hello(VERSION)) + &line(&Ask::Follow(self.topics.clone())) + &cast;
        socket.write_all(text.as_bytes())?;
        Ok((socket, Lines::default()))
    }

    fn lose(&mut self) {
        self.link = None;
        self.due = Instant::now() + AGAIN;
    }
}
