//! What the window has open, and what goes on in it.

use std::collections::HashSet;
use std::path::PathBuf;
use std::{env, io};

use alovira::Rect;
use plumora_deeds::{History, Left, Tools, folder_of_journals, left};
use plumora_look::programs::home;
use plumora_look::{Ask, Field, Menu, Photos};

use crate::bell::Bell;
use crate::commands::{self, Own};
use crate::does::Does;
use crate::drives::{self, Drives, World};
use crate::entry::Place;
use crate::notice::Notice;
use crate::over::{Aside, Dialog};
use crate::pane::{Pane, View};
use crate::shortcuts::{Shortcut, shortcuts};
use crate::work::Works;

/// The name of its .desktop file.
pub const NAME: &str = "plumora-files";

/// What somebody types at the top.
pub enum Typing {
    Path(Field),
    /// With whether the letters still go there, or to the files that were found.
    Search(Field, bool),
}

/// One tab, with one side or two.
pub struct Tab {
    pub sides: Vec<Pane>,
    pub at: usize,
}

/// Where files can be let go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    Folder(PathBuf),
    Trash,
}

/// The files of this window that follow the pointer.
pub struct Carry {
    pub paths: Vec<PathBuf>,
    /// They are out of the trash, and can only go to a folder.
    pub is_trash: bool,
}

pub struct Files {
    pub bell: Bell,
    pub tabs: Vec<Tab>,
    pub at: usize,
    next: u64,
    pub view: View,
    pub works: Works,
    pub history: History,
    pub drives: Drives,
    pub world: World,
    /// Those that are about to open or to go, by their ids.
    pub busy: HashSet<String>,
    pub shortcuts: Vec<Shortcut>,
    pub shows_side: bool,
    pub photos: Photos,
    pub tools: Tools,
    pub commands: Vec<Own>,
    pub menu: Option<Menu<Does>>,
    /// It hangs on the button for more.
    pub has_more: bool,
    pub dialog: Option<Dialog>,
    pub aside: Option<Aside>,
    /// The answer to a question counts for all others as well.
    pub for_all: bool,
    /// Jobs that were interrupted some time.
    pub left: Vec<Left>,
    pub typing: Option<Typing>,
    pub notice: Option<Notice>,
    pub ask: Option<Ask>,
    /// These were cut, and look so until they have gone.
    pub cut: HashSet<PathBuf>,
    pub carry: Option<Carry>,
    /// Where files would go that are let go there.
    pub goals: Vec<(Rect, Goal)>,
    /// All of the window.
    pub room: Rect,
    pub over: Option<(f32, f32)>,
    pub holds_ctrl: bool,
    /// Somebody wants to see the properties of these first.
    pub about: Vec<PathBuf>,
    pub is_over: bool,
}

impl Files {
    pub fn new(places: Vec<PathBuf>, chosen: &[PathBuf], about: Vec<PathBuf>) -> io::Result<Self> {
        let bell = Bell::new()?;
        let journals = folder_of_journals();
        let left = journals.as_deref().map(left).unwrap_or_default();
        let (ring, view) = (bell.clone(), View::default());
        let mut files = Self {
            tabs: Vec::new(),
            at: 0,
            next: 0,
            view,
            works: Works::new(bell.clone(), journals),
            history: History::default(),
            drives: Drives::new(bell.clone()),
            world: World::default(),
            busy: HashSet::new(),
            shortcuts: shortcuts(&|name| env::var_os(name)),
            shows_side: true,
            photos: Photos::new(move || ring.ring()),
            tools: Tools::find(),
            commands: commands::load(),
            menu: None,
            has_more: false,
            dialog: None,
            aside: None,
            for_all: false,
            left,
            typing: None,
            notice: None,
            ask: None,
            cut: HashSet::new(),
            carry: None,
            goals: Vec::new(),
            room: Rect::from_min_size(alovira::Vec2::ZERO, alovira::Vec2::ZERO),
            over: None,
            holds_ctrl: false,
            about,
            is_over: false,
            bell,
        };
        let places = if places.is_empty() { vec![home()] } else { places };
        for place in places {
            files.open_tab(Place::Folder(place));
        }
        files.at = 0;
        files.pane().want(chosen);
        Ok(files)
    }

    /// The side that somebody uses.
    pub fn pane(&mut self) -> &mut Pane {
        let tab = &mut self.tabs[self.at];
        &mut tab.sides[tab.at]
    }

    pub fn seen(&self) -> &Pane {
        let tab = &self.tabs[self.at];
        &tab.sides[tab.at]
    }

    /// The side beside it, if there are two.
    pub fn other(&self) -> Option<&Pane> {
        let tab = &self.tabs[self.at];
        tab.sides.iter().enumerate().find(|(at, _)| *at != tab.at).map(|(_, pane)| pane)
    }

    pub fn new_pane(&mut self, place: Place) -> Pane {
        self.next += 1;
        Pane::new(self.next, place, self.bell.clone())
    }

    pub fn open_tab(&mut self, place: Place) {
        let pane = self.new_pane(place);
        let at = (self.at + 1).min(self.tabs.len());
        self.tabs.insert(at, Tab { sides: vec![pane], at: 0 });
        self.at = at;
    }

    /// The last one takes the window along.
    pub fn close_tab(&mut self, at: usize) {
        if self.tabs.len() == 1 {
            self.is_over = true;
            return;
        }
        self.tabs.remove(at);
        if self.at > at || self.at == self.tabs.len() {
            self.at -= 1;
        }
    }

    pub fn drive(&self, does: drives::Does) {
        self.drives.act(does);
    }

    /// The jobs go on when the window has gone.
    pub fn finish(self) {
        self.works.finish();
    }
}
