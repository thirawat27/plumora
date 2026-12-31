//! Programs of GTK and Qt look like the desktop, as far as they can. They ask in two ways: those of GTK read the settings
//! of GNOME, and all others the portal of the session. What somebody had there before comes back when the session ends.

mod before;
mod gnome;
mod look;
mod portal;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use plumora_base::complain;

pub use look::Look;

use gnome::Gnome;
use look::read_aloud;
use portal::Portal;

enum Event {
    /// Nothing if they are to look as before, and whether somebody has the screen read aloud.
    Look(Box<Option<Look>>, bool),
    End(Sender<()>),
}

pub struct Guests(Sender<Event>);

impl Guests {
    /// Goes on as long as the process. What was before stands in the file `before`. Without the address of a bus it is
    /// that of the session.
    pub fn start(address: Option<String>, before: PathBuf) -> Self {
        let (events, heard) = channel();
        thread::spawn(move || run(address.as_deref(), Gnome::new("gsettings".into(), before), &heard));
        Self(events)
    }

    /// How they look, if they are to follow the desktop, and whether they have to say what they show.
    pub fn set(&self, look: Option<Look>, is_read: bool) {
        // It only ends with the process.
        let _ = self.0.send(Event::Look(Box::new(look), is_read));
    }

    /// Before the session ends. Afterwards everything is as it was before.
    pub fn end(&self) {
        let (done, is_done) = channel();
        if self.0.send(Event::End(done)).is_ok() {
            let _ = is_done.recv();
        }
    }
}

fn run(address: Option<&str>, mut gnome: Gnome, heard: &Receiver<Event>) {
    let portal = Portal::start(address);
    let portal =
        portal.map_err(|error| complain!("plumora-daemon: programs do not hear how they should look: {error}"));
    let mut last = None;
    while let Ok(event) = heard.recv() {
        match event {
            Event::Look(look, is_read) if last.as_ref().is_none_or(|(was, read)| (was, *read) != (&*look, is_read)) => {
                if let Ok(portal) = &portal {
                    portal.tell(look.as_ref().as_ref());
                }
                let mut wishes = look.as_ref().as_ref().map(Look::wishes).unwrap_or_default();
                if is_read {
                    wishes.extend(read_aloud());
                }
                let done = if wishes.is_empty() { gnome.go_back() } else { gnome.wish(&wishes) };
                if let Err(error) = done {
                    complain!("plumora-daemon: programs of GTK do not look like the desktop: {error}");
                }
                last = Some((*look, is_read));
            }
            Event::Look(..) => {}
            Event::End(done) => {
                if let Err(error) = gnome.go_back() {
                    complain!("plumora-daemon: programs of GTK go on looking like this desktop: {error}");
                }
                let _ = done.send(());
                return;
            }
        }
    }
}
