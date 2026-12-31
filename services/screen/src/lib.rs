//! How bright the screen of the computer itself is. The kernel shows it in files, and logind changes it for the person
//! who sits there. Screens with a cable have their own buttons.

mod lamp;
mod logind;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use lamp::Lamp;
use logind::Logind;
use plumora_base::complain;
use plumora_link::{Light, State};

/// Where the kernel has the lamps.
const LAMPS: &str = "/sys/class/backlight";

enum Event {
    Changed,
    Light(u32),
}

pub struct Screen(Sender<Event>);

/// Where everything is, if not where it always is.
#[derive(Default)]
pub struct Places {
    pub lamps: Option<PathBuf>,
    /// The address of the bus with logind.
    pub bus: Option<String>,
}

impl Screen {
    /// Goes on as long as the process. `tell` hears how bright it is, now and whenever that changes.
    pub fn start(places: Places, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || {
            // A computer does not get another screen of its own while it runs.
            let lamp = Lamp::find(places.lamps.as_deref().unwrap_or(Path::new(LAMPS)));
            let light = lamp.as_ref().and_then(Lamp::light);
            tell(State::Screen(light));
            if let Some(lamp) = lamp {
                let place = lamp.place().to_path_buf();
                thread::spawn(move || lamp::watch(&place, || own.send(Event::Changed).is_ok()));
                follow(&lamp, light, Logind::new(places.bus), &heard, &tell);
            }
        });
        Self(events)
    }

    /// So bright, in the steps of the screen. Without a screen of its own nothing comes of it.
    pub fn act(&self, light: u32) -> Result<(), String> {
        // Nobody hears it where there is no such screen.
        let _ = self.0.send(Event::Light(light));
        Ok(())
    }
}

fn follow(lamp: &Lamp, mut before: Option<Light>, mut logind: Logind, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    while let Ok(event) = heard.recv() {
        // Of a slider that moves only the last place counts.
        let mut wanted = None;
        for event in [event].into_iter().chain(heard.try_iter()) {
            if let Event::Light(light) = event {
                wanted = Some(light);
            }
        }
        if let Some(light) = wanted
            && let Err(error) = logind.set(lamp.name(), lamp.seen(light))
        {
            complain!("plumora-daemon: the light of the screen stays as it is: {error}");
        }
        let now = lamp.light();
        if now != before {
            tell(State::Screen(now));
            before = now;
        }
    }
}
