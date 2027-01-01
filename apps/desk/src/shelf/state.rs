//! Whether the shelf is open, and what comes on it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_look::settings::{SHELF_EDGE, ShelfEdge};
use plumora_look::surface::{Area, Brought, CarryEvent, Depth, Edges, Keys, Layer, Look, ScreenId, WindowId};
use plumora_look::words::to_say;
use plumora_look::{Ask, Chosen, Desktop, Photos};

use super::sheet::{AROUND, WIDE};
use super::store::{Kind, Store, There, folder_of_session, there};

pub(super) const PANEL: &str = "plumora-shelf";
const STRIP: &str = "plumora-shelf-edge";
/// As thin as it can be, because nobody can click through it.
const THIN: u32 = 1;
/// So much of the edge it leaves free, above and below.
const FREE: f32 = 0.2;
/// So long the panel waits for the pointer once nothing is pulled over it any more, and after something came on it.
const LINGERS: Duration = Duration::from_millis(1200);
const STAYS: Duration = Duration::from_secs(4);

/// What is at which place.
type Found = Vec<(PathBuf, Option<There>)>;

pub struct Shelf {
    /// Nothing for somebody without a home folder.
    pub(super) folder: Option<PathBuf>,
    pub(super) store: Store,
    pub(super) open: Option<Open>,
    pub(super) chosen: Chosen,
    pub(super) pull: Option<Pull>,
    pub(super) ask: Option<Ask>,
    /// Only while it is open.
    pub(super) photos: Option<Photos>,
    /// What is at the places of the files, as far as it is known.
    pub(super) there: HashMap<PathBuf, Option<There>>,
    /// Somebody else looks, because a disk can be on another computer that does not answer.
    pub(super) looks: Option<Receiver<Found>>,
    /// The window that somebody uses.
    pub(super) used: Option<WindowId>,
    /// What went wrong last.
    pub(super) wrong: Option<&'static str>,
    /// Until when a second click clears everything.
    pub(super) clears: Option<f64>,
    /// The list rolls to this one.
    pub(super) shows: Option<usize>,
}

#[derive(Debug)]
pub(super) struct Open {
    pub(super) screen: ScreenId,
    /// Somebody has opened it with a key, or uses it. Otherwise it goes by itself.
    pub(super) is_kept: bool,
    /// It takes the keyboard by itself.
    pub(super) has_keys: bool,
    /// Something lies over it that somebody pulls.
    pub(super) is_over: bool,
    /// Something of it is on its way to somewhere else.
    pub(super) is_away: bool,
    pub(super) until: Instant,
}

/// The button is down on this one, which was chosen before, perhaps with others.
#[derive(Debug)]
pub(super) struct Pull {
    pub(super) key: OsString,
    pub(super) was_chosen: bool,
}

impl Default for Shelf {
    fn default() -> Self {
        Self::with(folder_of_session())
    }
}

impl Shelf {
    pub(super) fn with(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            store: Store::default(),
            open: None,
            chosen: Chosen::default(),
            pull: None,
            ask: None,
            photos: None,
            there: HashMap::new(),
            looks: None,
            used: None,
            wrong: None,
            clears: None,
            shows: None,
        }
    }

    pub fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let edge = desktop.settings.get(&SHELF_EDGE);
        let is_left = edge == ShelfEdge::Left;
        let edges = Edges { top: true, bottom: true, left: is_left, right: !is_left };
        let strip = |screen| Layer {
            name: STRIP,
            screen,
            // A window that fills the screen has all of it.
            depth: Depth::Top,
            edges,
            size: (THIN, 0),
            keeps: 0,
            keys: Keys::Never,
        };
        let strips = desktop.screens.iter().filter(|_| edge != ShelfEdge::Never).map(|screen| strip(screen.id));
        let panel = self.open.as_ref().map(|open| Layer {
            name: PANEL,
            screen: open.screen,
            depth: Depth::Overlay,
            edges,
            size: (WIDE as u32 + 2 * AROUND as u32, 0),
            keeps: 0,
            keys: if open.has_keys { Keys::Always } else { Keys::Clicked },
        });
        strips.chain(panel).collect()
    }

    pub fn is_of(layer: &Layer) -> bool {
        [PANEL, STRIP].contains(&layer.name)
    }

    pub fn is_strip(layer: &Layer) -> bool {
        layer.name == STRIP
    }

    /// The middle of the edge, as corners do something else.
    pub fn strip(area: alovira::Rect) -> Look {
        let free = area.height() * FREE;
        let high = (area.height() - 2.0 * free).max(1.0);
        let middle = Area::new(0, free.round() as i32, area.width().ceil() as i32, high.round() as i32);
        Look { input: Some(vec![middle]), blurred: Vec::new() }
    }

    /// With a key or a command.
    pub fn turn(&mut self, desktop: &Desktop) {
        if self.open.as_ref().is_some_and(|open| open.is_kept) {
            return self.close();
        }
        let screen = self.open.as_ref().map(|open| open.screen);
        let used = || desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id);
        if let Some(screen) = screen.or_else(used) {
            self.open_on(screen, true);
        }
    }

    fn open_on(&mut self, screen: ScreenId, is_kept: bool) {
        if self.open.is_none() {
            self.store = Store::from(self.folder.clone());
            self.look();
        }
        // It can be another layer than the one before.
        self.photos = None;
        let until = Instant::now() + LINGERS;
        self.open = Some(Open { screen, is_kept, has_keys: is_kept, is_over: false, is_away: false, until });
    }

    /// Nothing of it is kept in memory while nobody sees it.
    pub(super) fn close(&mut self) {
        (self.open, self.photos, self.looks, self.pull) = (None, None, None, None);
        (self.wrong, self.clears) = (None, None);
        self.store = Store::default();
        self.there.clear();
        self.chosen.clear();
    }

    pub fn asks(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    /// Whoever goes on in a window wants the keyboard there.
    pub fn see_windows(&mut self, desktop: &Desktop) {
        let used = desktop.windows.iter().find(|window| window.active).map(|window| window.id);
        if used.is_some() && used != self.used {
            self.let_keys_go();
        }
        self.used = used;
    }

    fn let_keys_go(&mut self) {
        if let Some(open) = &mut self.open {
            // The panel comes as another layer then, and that one knows none of the photos.
            if std::mem::take(&mut open.has_keys) {
                self.photos = None;
            }
        }
    }

    /// `own` are the files that somebody pulls out of this program.
    pub fn carried(&mut self, layer: &Layer, event: CarryEvent, own: &[PathBuf]) {
        if matches!(event, CarryEvent::Over(..)) && self.open.is_none() {
            self.open_on(layer.screen, false);
        }
        let Some(open) = &mut self.open else { return };
        match event {
            CarryEvent::Over(..) => open.is_over = true,
            CarryEvent::Left => (open.is_over, open.until) = (false, Instant::now() + LINGERS),
            CarryEvent::Dropped(..) => {
                open.is_over = false;
                self.add_files(own.to_vec());
            }
            CarryEvent::Ended => (open.is_away, open.until) = (false, Instant::now() + LINGERS),
        }
    }

    /// Out of another program.
    pub fn take(&mut self, brought: Brought, desktop: &Desktop) {
        let first = desktop.screens.first().map(|screen| screen.id);
        // The other program may have needed its time.
        if let (None, Some(screen)) = (&self.open, first) {
            self.open_on(screen, false);
        }
        self.let_keys_go();
        if let Some(thing) = brought.thing {
            let names = (desktop.words.say("Text"), desktop.words.say("Picture"));
            let result = self.store.add_thing(&thing, names);
            self.wrong = result.is_err().then_some(to_say("This could not be saved here"));
            if let Err(error) = result {
                complain!("plumora-desk: nothing comes on the shelf: {error}");
            }
        }
        self.add_files(brought.files);
    }

    pub fn pasted(&mut self, files: Vec<PathBuf>) {
        if self.open.is_some() {
            self.add_files(files);
        }
    }

    pub(super) fn add_files(&mut self, files: Vec<PathBuf>) {
        if !files.is_empty() && self.store.add_files(files) == 0 {
            self.wrong = self.store.is_full().then_some(to_say("There is no room for more"));
        }
        if let Some(open) = &mut self.open {
            open.until = Instant::now() + STAYS;
        }
        self.look();
    }

    /// What is at all those places now.
    pub(super) fn look(&mut self) {
        let paths: Vec<PathBuf> = self.store.items.iter().map(|item| item.path.clone()).collect();
        let (tell, comes) = channel();
        let look = move || _ = tell.send(paths.into_iter().map(|path| (path.clone(), there(&path))).collect());
        self.looks = thread::Builder::new().name("shelf".into()).spawn(look).ok().map(|_| comes);
    }

    /// Takes what has come of that. Says whether somebody still looks.
    pub(super) fn hear(&mut self) -> bool {
        let Some(looks) = &self.looks else { return false };
        let all = match looks.try_recv() {
            Ok(all) => all,
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.looks = None;
        self.there.extend(all);
        // What was saved here has been taken away as a whole.
        let is_gone = |path: &PathBuf| self.there.get(path).is_some_and(Option::is_none);
        let gone = self.store.items.iter().filter(|item| item.kind != Kind::File && is_gone(&item.path));
        let gone: Vec<OsString> = gone.map(|item| item.key().to_os_string()).collect();
        if !gone.is_empty() {
            self.remove(&gone);
        }
        false
    }

    pub(super) fn remove(&mut self, keys: &[OsString]) {
        self.store.remove(keys);
        self.chosen.keep(&self.store.keys());
        (self.wrong, self.clears) = (None, None);
    }
}
