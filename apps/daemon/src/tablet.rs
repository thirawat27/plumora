//! Whether the computer is used like a tablet: larger buttons, and a keyboard on the screen. Somebody chooses it, or it is
//! so as long as there is no keyboard.

use std::fs::File;
use std::io::{Read, Seek};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use plumora_base::inputs::{INPUTS, is_tablet};
use plumora_settings::Tablet;
use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;

struct Known {
    chosen: Tablet,
    /// Whether the computer looks like one.
    is: bool,
    told: Option<bool>,
}

type Tell = Box<dyn Fn(bool) + Send + Sync>;

#[derive(Clone)]
pub struct Tablets(Arc<(Mutex<Known>, Tell)>);

impl Tablets {
    /// `tell` hears it once at the beginning, and whenever it changes.
    pub fn start(tell: impl Fn(bool) + Send + Sync + 'static) -> Self {
        let known = Known { chosen: Tablet::Auto, is: false, told: None };
        let all = Self(Arc::new((Mutex::new(known), Box::new(tell))));
        let hears = all.clone();
        thread::spawn(move || {
            // A computer without this file is one of those with a keyboard.
            let _ = follow(&hears);
        });
        all
    }

    pub fn set(&self, chosen: Tablet) {
        self.change(|known| known.chosen = chosen);
    }

    fn change(&self, change: impl FnOnce(&mut Known)) {
        let (known, tell) = &*self.0;
        let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut known);
        let is = match known.chosen {
            Tablet::Auto => known.is,
            Tablet::On => true,
            Tablet::Off => false,
        };
        if known.told.replace(is) != Some(is) {
            tell(is);
        }
    }
}

fn follow(all: &Tablets) -> std::io::Result<()> {
    let mut file = File::open(INPUTS)?;
    loop {
        let mut devices = String::new();
        file.rewind()?;
        file.read_to_string(&mut devices)?;
        all.change(|known| known.is = is_tablet(&devices));
        // The kernel wakes whoever waits for this file when a device comes or goes.
        match poll(&mut [PollFd::new(&file, PollFlags::IN | PollFlags::RDNORM)], None) {
            Ok(_) | Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::{Tablet, Tablets};

    #[test]
    fn what_somebody_has_chosen_counts() {
        let (says, heard) = channel();
        let all = Tablets::start(move |is| says.send(is).unwrap());
        all.set(Tablet::On);
        while !heard.recv().unwrap() {}
        all.set(Tablet::Off);
        assert!(!heard.recv().unwrap());
        all.set(Tablet::Off);
        all.change(|known| known.is = true);
        assert!(heard.try_recv().is_err(), "nothing is new");
        all.set(Tablet::Auto);
        assert!(heard.recv().unwrap());
    }
}
