//! The desktop as it is now: what somebody has chosen, what else the daemon tells, and the windows.

use std::os::fd::BorrowedFd;
use std::time::Instant;

use plumora_link::{Act, Follower, State, Topic};
use plumora_settings::Settings;
use plumora_surface::{Client, Screen, Space, SpaceId, Window, WindowId, Wish};
use plumora_words::{Language, Words};

pub struct Desktop {
    /// Nothing when there is no place where a daemon could be.
    follower: Option<Follower>,
    pub settings: Settings,
    pub words: Words,
    pub screens: Vec<Screen>,
    /// Only for a program that follows them, as the workspaces.
    pub windows: Vec<Window>,
    pub spaces: Vec<Space>,
    wishes: Vec<Asked>,
}

/// What the window manager has to hear after a picture is drawn.
enum Asked {
    Window(WindowId, Wish),
    Space(SpaceId),
}

impl Desktop {
    /// The settings are there at once, so that nothing shows a wrong color first. The `topics` come when the daemon has
    /// told them.
    pub fn new(topics: &[Topic]) -> Self {
        let settings = Settings::place().and_then(|place| Settings::load(&place).map_err(|error| error.to_string()));
        let mut all = vec![Topic::Settings];
        all.extend(topics);
        let told = |error: String| eprintln!("plumora: {error}");
        Self {
            follower: plumora_link::socket().map(|place| Follower::new(place, &all)).map_err(told).ok(),
            settings: settings.map_err(told).unwrap_or_default(),
            words: Words::of(Language::of_session()),
            screens: Vec::new(),
            windows: Vec::new(),
            spaces: Vec::new(),
            wishes: Vec::new(),
        }
    }

    /// Has something to read when `take` has something to tell.
    pub fn file(&self) -> Option<BorrowedFd<'_>> {
        self.follower.as_ref()?.file()
    }

    /// When `take` should be called although there is nothing to read.
    pub fn due(&self) -> Option<Instant> {
        self.follower.as_ref()?.due()
    }

    /// What has changed since the last time. The settings are already in their place.
    pub fn take(&mut self) -> Vec<State> {
        let states = self.follower.as_mut().map(Follower::take).unwrap_or_default();
        for state in &states {
            let State::Settings(text) = state;
            self.settings = Settings::read(text);
        }
        states
    }

    pub fn wish(&mut self, window: WindowId, wish: Wish) {
        self.wishes.push(Asked::Window(window, wish));
    }

    pub fn go_to(&mut self, space: SpaceId) {
        self.wishes.push(Asked::Space(space));
    }

    pub(crate) fn tell(&mut self, client: &Client) {
        for asked in self.wishes.drain(..) {
            match asked {
                Asked::Window(window, wish) => client.wish(window, wish),
                Asked::Space(space) => client.go_to(space),
            }
        }
    }

    /// Says whether there is a daemon that hears it.
    pub fn act(&mut self, act: Act) -> bool {
        self.follower.as_mut().is_some_and(|follower| follower.act(act))
    }
}
