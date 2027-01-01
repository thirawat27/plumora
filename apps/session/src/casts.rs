//! Lets `plumora-cast` show a screen or a window to somebody, or make a video of it. It has to come from here, as with a
//! picture. Several can be at work at a time. They talk with whoever asked, and go on while the screens are locked: then
//! they show nothing but the lock.

use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command};
use std::sync::Arc;
use std::thread;

use plumora_base::place_of;
use plumora_link::{Asker, CastTold, CastWanted, VideoWanted, VideoWhat, line};

use crate::door::Door;
use crate::locker::Locker;

const NAME: &str = "plumora-cast";

pub struct Casts {
    surroundings: Vec<(&'static str, String)>,
    door: Arc<Door>,
    locker: Arc<Locker>,
}

impl Casts {
    pub fn new(surroundings: &[(&'static str, String)], door: Arc<Door>, locker: Arc<Locker>) -> Self {
        Self { surroundings: surroundings.to_vec(), door, locker }
    }

    pub fn begin(&self, wanted: &CastWanted, asker: Asker) -> io::Result<()> {
        let output = UnixStream::from(asker.give()?);
        match self.start(wanted, &output) {
            // It ends by itself when whoever asked has gone.
            Ok(mut child) => drop(thread::spawn(move || child.wait())),
            Err(why) => (&output).write_all(line(&CastTold::Failed(why)).as_bytes())?,
        }
        Ok(())
    }

    /// Nobody waits for this video: whoever wanted it was only taking a picture before.
    pub fn film(&self, what: VideoWhat) -> Result<(), String> {
        let (output, mut held) = UnixStream::pair().map_err(|error| error.to_string())?;
        let video = Some(VideoWanted { what, ..VideoWanted::default() });
        let mut child = self.start(&CastWanted { video, ..CastWanted::default() }, &output)?;
        thread::spawn(move || {
            // It would end if the other side were closed.
            let _ = io::copy(&mut held, &mut io::sink());
            child.wait()
        });
        Ok(())
    }

    fn start(&self, wanted: &CastWanted, output: &UnixStream) -> Result<Child, String> {
        // Somebody has to be asked on the screen.
        if !self.locker.is_open() {
            return Err("the screens are locked".into());
        }
        let mut command = Command::new(place_of(NAME));
        command.arg(line(wanted).trim_end()).env_remove("DISPLAY").envs(self.surroundings.iter().cloned());
        command.env("WAYLAND_SOCKET", "0");
        let begun = self.door.connect().and_then(|way| {
            let output = std::os::fd::OwnedFd::from(output.try_clone()?);
            command.stdin(way).stdout(output).spawn()
        });
        begun.map_err(|error| format!("cannot start {NAME}: {error}"))
    }
}
