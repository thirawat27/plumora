//! What all of this needs, and how somebody is asked.

use std::fs::File;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use plumora_look::link::{CastSays, CastWanted};
use plumora_look::surface::{Client, ScreenId};
use plumora_look::{Desktop, run_on};

use rustix::fs::{FlockOperation, flock};

use crate::asker::Asker;
use crate::choose::{Asks, Choose};
use crate::chosen::Chosen;

/// So long what was closed last is still seen fading away.
pub const FADES: Duration = Duration::from_millis(250);
/// Nobody needs more of a screen that is shown small.
const SMALLER: u32 = 3;

pub struct Work {
    pub client: Client,
    pub desktop: Desktop,
    pub wanted: CastWanted,
    pub asker: Asker,
}

impl Work {
    pub fn new(wanted: CastWanted, says: CastSays) -> Result<Self, String> {
        let client = Client::connect().map_err(|error| error.to_string())?;
        let mut work = Self { client, desktop: Desktop::new(&[]), wanted, asker: Asker::new(says) };
        work.client.follow_windows();
        work.look_again()?;
        Ok(work)
    }

    /// Somebody may have gone elsewhere meanwhile.
    fn look_again(&mut self) -> Result<(), String> {
        self.client.settle().map_err(|error| error.to_string())?;
        (self.desktop.screens, self.desktop.windows) = (self.client.screens(), self.client.windows());
        Ok(())
    }

    /// Waits until no other one asks, as long as somebody wants to know it.
    fn turn(&mut self) -> Option<Option<File>> {
        let place =
            std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_default().join("plumora-cast.lock");
        // Without the file they lie on each other, which is better than no question.
        let Ok(file) = File::options().create(true).truncate(false).write(true).open(place) else {
            return Some(None);
        };
        while flock(&file, FlockOperation::NonBlockingLockExclusive).is_err() {
            thread::sleep(Duration::from_millis(200));
            self.asker.read();
            if self.asker.is_gone() {
                return None;
            }
        }
        Some(Some(file))
    }

    /// The screen that somebody looks at.
    pub fn screen(&self) -> Result<ScreenId, String> {
        let screen = self.desktop.used_screen().or(self.desktop.screens.first()).map(|screen| screen.id);
        screen.ok_or_else(|| "there is no screen".into())
    }

    /// Nothing if somebody does not want it, or if nobody waits for it any more.
    pub fn choose(&mut self, asks: Asks) -> Result<Option<Chosen>, String> {
        // Nobody can answer two questions that lie on each other.
        let Some(_turn) = self.turn() else { return Ok(None) };
        self.look_again()?;
        let screen = self.screen()?;
        let screens: Vec<_> = self.desktop.screens.iter().map(|screen| screen.id).collect();
        let glances = screens.into_iter().filter_map(|id| Some((id, self.client.glance(id, SMALLER)?))).collect();
        let Self { client, desktop, wanted, asker } = self;
        let mut choose = Choose::new(asker, (asks, wanted), (screen, glances), desktop);
        run_on(client, &mut choose)?;
        let chosen = choose.chosen();
        if chosen.is_some() {
            thread::sleep(FADES);
            self.look_again()?;
        }
        Ok(chosen)
    }
}
