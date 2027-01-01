//! The icons that there are, and what is done with their files.

use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::os::fd::BorrowedFd;
use std::path::PathBuf;

use alovira::{Rect, Ui, Vec2};
use plumora_base::complain;
use plumora_look::programs::{Start, StartError, open};
use plumora_look::{Ask, Desktop, Menu, Photos, open_folder, open_settings};

use super::acts::Does;
use crate::things::ledger::Ledger;
use plumora_look::Chosen;

use super::carry::{Carry, Coming};
use super::deeds::{Deed, Failure, History};
use super::files::{File, Kind, Order, sort};
use super::grid::{Cell, Grid};
use super::naming::{Naming, Notice};
use super::places::Places;
use super::watch::{Seen, Watch};
use plumora_files::make_folder;
use plumora_look::Light;

/// Nobody wants more programs at once.
const MOST_OPENED: usize = 20;

/// What there is of a screen for them.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    pub free: Rect,
    /// Where the clock and the things are. No icon stands there.
    pub taken: &'a [Rect],
    /// How light the wallpaper is.
    pub light: &'a Light,
    /// They are only on one screen.
    pub is_theirs: bool,
    /// The keys belong to one of the things.
    pub is_written: bool,
}

/// An icon, or in the last cell the folder with those for which there is no room.
#[derive(Clone, Debug)]
pub(super) struct Spot {
    pub(super) cell: Cell,
    pub(super) place: Rect,
    /// The number of the file.
    pub(super) file: Option<usize>,
}

/// What the button that is down does.
#[derive(Debug, Default)]
pub(super) enum Pull {
    #[default]
    Nothing,
    /// This was chosen before, perhaps with others.
    Icon { name: OsString, was_chosen: bool },
    /// Around icons, which are added to these.
    Around(Chosen),
}

pub struct Icons {
    /// Nothing while nobody wants to see them.
    pub(super) watch: Option<Watch>,
    pub(super) languages: Vec<String>,
    pub(super) seen: Seen,
    pub(super) places: Places,
    pub(super) history: History,
    /// Nothing before the first picture.
    pub(super) photos: Option<Photos>,
    pub(super) chosen: Chosen,
    pub(super) grid: Option<Grid>,
    /// In the order of their cells.
    pub(super) spots: Vec<Spot>,
    pub(super) pull: Pull,
    pub(super) carry: Option<Carry>,
    pub(super) naming: Option<Naming>,
    pub(super) menu: Option<Menu<Does>>,
    /// Where it was opened.
    pub(super) clicked: Vec2,
    pub(super) ask: Option<Ask>,
    pub(super) notice: Option<Notice>,
    pub(super) typed: (String, f64),
    pub(super) coming: Option<Coming>,
    /// Where files of another program are now.
    pub(super) above: Option<Vec2>,
    /// Somebody wants to paste, and perhaps has said where.
    pub(super) pastes: Option<Option<Vec2>>,
    /// Where the next shortcut comes, and what there was before it.
    pub(super) expected: Option<(Cell, Vec<OsString>)>,
}

impl Default for Icons {
    fn default() -> Self {
        Self::with(Places::of_session())
    }
}

impl Icons {
    pub(super) fn with(places: Places) -> Self {
        Self {
            watch: None,
            languages: Vec::new(),
            seen: Seen::default(),
            places,
            history: History::default(),
            photos: None,
            chosen: Chosen::default(),
            grid: None,
            spots: Vec::new(),
            pull: Pull::default(),
            carry: None,
            naming: None,
            menu: None,
            clicked: Vec2::ZERO,
            ask: None,
            notice: None,
            typed: Default::default(),
            coming: None,
            above: None,
            pastes: None,
            expected: None,
        }
    }

    pub fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.watch.as_ref().map(Watch::bell)
    }

    /// Whether something in the folder is new.
    pub fn listen(&mut self) -> bool {
        let Some((has_rung, seen)) = self.watch.as_ref().map(Watch::take) else { return false };
        // Without anything new in the folder it was a picture that somebody has read.
        let Some(seen) = seen else { return has_rung };
        self.seen = seen;
        self.chosen.keep(&self.names());
        self.place_expected();
        // The spots count the files.
        if let Some(grid) = self.grid.clone() {
            self.lay(grid);
        }
        true
    }

    pub fn asks(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    /// Which things there are. What is done with them can be taken back like everything else here.
    pub fn things(&mut self) -> &mut Ledger {
        &mut self.places.things
    }

    /// Where the menu was opened.
    pub fn clicked(&self) -> Vec2 {
        self.clicked
    }

    /// Somebody does something beside the icons.
    pub fn leave(&mut self, desktop: &Desktop) {
        self.menu = None;
        self.finish_naming(false, desktop);
        self.chosen.clear();
    }

    pub(super) fn names(&self) -> Vec<OsString> {
        self.seen.files.iter().map(|file| file.name.clone()).collect()
    }

    /// In the order in which they stand.
    pub(super) fn shown(&self) -> Vec<OsString> {
        self.spots.iter().filter_map(|spot| Some(self.seen.files[spot.file?].name.clone())).collect()
    }

    pub(super) fn path(&self, name: &OsStr) -> Option<PathBuf> {
        Some(self.seen.folder.as_ref()?.join(name))
    }

    pub(super) fn paths(&self) -> Vec<PathBuf> {
        self.chosen.of(&self.shown()).iter().filter_map(|name| self.path(name)).collect()
    }

    pub(super) fn follow(&mut self, desktop: &Desktop) {
        let languages = desktop.words.language().names();
        if self.watch.is_some() && self.languages == languages {
            return;
        }
        self.watch = Watch::new(languages.clone())
            .map_err(|error| complain!("plumora-desk: the files on the desktop cannot be seen: {error}"))
            .ok();
        self.languages = languages;
    }

    /// Nobody wants to see them any more.
    pub(super) fn end(&mut self) {
        if self.watch.take().is_some() {
            (self.seen, self.spots, self.naming, self.grid) = (Seen::default(), Vec::new(), None, None);
            self.chosen.clear();
        }
    }

    /// Finds a place for each file, which it keeps from then on.
    pub(super) fn lay(&mut self, grid: Grid) {
        let kept: Vec<Option<Cell>> = self.seen.files.iter().map(|file| self.places.of(&file.name)).collect();
        let mut cells = grid.lay(&kept);
        let found = self.seen.files.iter().zip(&kept).zip(&cells);
        let new: Vec<_> = found
            .filter(|((_, kept), cell)| kept.is_none() && cell.is_some())
            .map(|((file, _), cell)| (file.name.clone(), *cell))
            .collect();
        if !new.is_empty() {
            self.places.set(&new);
        }
        let last = grid.cells().last().filter(|_| cells.contains(&None));
        if last.is_some() {
            cells.iter_mut().filter(|cell| **cell == last).for_each(|cell| *cell = None);
        }
        let spot = |cell, file| Spot { cell, place: grid.place(cell), file };
        self.spots = cells.iter().enumerate().filter_map(|(file, cell)| Some(spot((*cell)?, Some(file)))).collect();
        self.spots.extend(last.map(|cell| spot(cell, None)));
        self.spots.sort_by_key(|spot| spot.cell);
        self.grid = Some(grid);
    }

    pub(super) fn at(&self, point: Vec2) -> Option<&Spot> {
        self.spots.iter().find(|spot| spot.place.shrink(3.0).contains(point))
    }

    /// No other icon stands there, and nothing else.
    pub(super) fn is_free(&self, cell: Cell) -> bool {
        self.grid.as_ref().is_none_or(|grid| grid.has(cell)) && self.spots.iter().all(|spot| spot.cell != cell)
    }

    pub(super) fn file(&self, spot: &Spot) -> Option<&File> {
        self.seen.files.get(spot.file?)
    }

    /// Without `stays`, a name that cannot be is forgotten.
    pub(super) fn finish_naming(&mut self, stays: bool, desktop: &Desktop) {
        let Some(mut naming) = self.naming.take() else { return };
        let (Some(folder), Some(to)) = (self.seen.folder.clone(), naming.wanted()) else { return };
        let from = naming.name.clone();
        let result = if to.is_err() {
            Err(Failure { name: from.clone(), error: ErrorKind::InvalidInput.into() })
        } else {
            let to = OsString::from(naming.text());
            let deed = Deed::Rename { folder, from: from.clone(), to: to.clone() };
            self.history.act(deed, &mut self.places).inspect(|()| {
                self.chosen.rename(&from, &to);
                if let Some(file) = self.seen.files.iter_mut().find(|file| file.name == from) {
                    (file.title, file.name) = (to.to_string_lossy().into_owned(), to);
                }
            })
        };
        if let Err(failure) = result {
            let kind = failure.error.kind();
            if stays && matches!(kind, ErrorKind::AlreadyExists | ErrorKind::InvalidInput) {
                naming.set_wrong(kind);
                self.naming = Some(naming);
            } else if kind != ErrorKind::InvalidInput {
                self.notice = Some(Notice::of(&failure, desktop));
            }
        }
    }

    pub fn act(&mut self, deed: Deed, desktop: &Desktop) {
        let result = self.history.act(deed, &mut self.places);
        self.after(result, desktop);
    }

    /// What has gone is not shown until somebody tells it, and what went wrong is said.
    pub(super) fn after(&mut self, result: Result<(), Failure>, desktop: &Desktop) {
        if let Some(folder) = &self.seen.folder {
            self.seen.files.retain(|file| folder.join(&file.name).symlink_metadata().is_ok());
            self.chosen.keep(&self.names());
        }
        // The spots count the files.
        if let Some(grid) = self.grid.clone() {
            self.lay(grid);
        }
        if let Err(failure) = result {
            self.notice = Some(Notice::of(&failure, desktop));
        }
    }

    /// Everything that is chosen, or the folder when there is nothing.
    pub(super) fn open(&mut self, desktop: &Desktop) {
        let names = self.chosen.of(&self.shown());
        if names.is_empty() {
            return self.open_own_folder(desktop);
        }
        for name in names.iter().take(MOST_OPENED) {
            let Some((file, path)) = self.seen.files.iter().find(|file| file.name == *name).zip(self.path(name)) else {
                continue;
            };
            let opened = match &file.kind {
                Kind::Folder => open_folder(&path, &desktop.programs),
                Kind::File => open(&path),
                Kind::Program(program) => program.start(&Start::default()),
            };
            self.say(opened, name, desktop);
        }
    }

    pub(super) fn open_own_folder(&mut self, desktop: &Desktop) {
        if let Some(folder) = self.seen.folder.clone() {
            let opened = open_folder(&folder, &desktop.programs);
            self.say(opened, folder.file_name().unwrap_or_default(), desktop);
        }
    }

    pub(super) fn say(&mut self, result: Result<(), StartError>, name: &OsStr, desktop: &Desktop) {
        if let Err(error) = result {
            complain!("plumora-desk: {error}");
            self.notice = Some(Notice::not_opened(name, desktop));
        }
    }

    pub(super) fn does(&mut self, ui: &mut Ui, does: Does, desktop: &mut Desktop) {
        match does {
            Does::Open => {
                if self.chosen.count() > 0 {
                    self.open(desktop);
                }
            }
            Does::OpenFolder => self.open_own_folder(desktop),
            Does::Cut | Does::Copy => {
                let ask = if does == Does::Cut { Ask::Cut } else { Ask::Copy };
                self.ask = Some(self.paths()).filter(|paths| !paths.is_empty()).map(ask);
            }
            Does::Paste => (self.ask, self.pastes) = (Some(Ask::Paste), Some(Some(self.clicked))),
            Does::Rename => {
                let one = self.chosen.of(&self.shown()).pop();
                let file = self.seen.files.iter().find(|file| Some(&file.name) == one.as_ref());
                self.naming = file.map(|file| Naming::new(file, ui.ctx.time()));
            }
            Does::Trash => {
                let paths = self.paths();
                if !paths.is_empty() {
                    self.act(Deed::Trash(paths), desktop);
                }
            }
            Does::NewFolder => self.make_folder(ui.ctx.time(), desktop),
            Does::NewShortcut => self.new_shortcut(desktop),
            Does::Change => self.change_shortcut(desktop),
            Does::Sort(order) => self.sort(order, desktop),
            Does::Undo => {
                let result = self.history.undo(&mut self.places);
                self.after(result, desktop);
            }
            Does::Redo => {
                let result = self.history.redo(&mut self.places);
                self.after(result, desktop);
            }
            Does::Settings => self.say(open_settings("personalize"), OsStr::new("plumora"), desktop),
            // Other pages of the menu, and what the things do.
            Does::Orders | Does::Ground | Does::Things | Does::Turn(_) | Does::NewNote => {}
        }
    }

    pub(super) fn make_folder(&mut self, time: f64, desktop: &Desktop) {
        let Some(folder) = self.seen.folder.clone() else { return };
        let name = desktop.words.say("New folder");
        match make_folder(&folder, name) {
            Ok(name) => {
                self.history.add(Some(Deed::Trash(vec![folder.join(&name)])));
                let cell = self.grid.as_ref().map(|grid| grid.at(self.clicked)).filter(|cell| self.is_free(*cell));
                if cell.is_some() {
                    self.places.set(&[(name.clone(), cell)]);
                }
                let title = name.to_string_lossy().into_owned();
                let file = File { name: name.clone(), title, kind: Kind::Folder, time: None };
                self.naming = Some(Naming::new(&file, time));
                self.seen.files.push(file);
                self.chosen.only(&name);
                self.after(Ok(()), desktop);
            }
            Err(error) => self.notice = Some(Notice::of(&Failure { name: name.into(), error }, desktop)),
        }
    }

    pub(super) fn sort(&mut self, order: Order, desktop: &Desktop) {
        let Some(grid) = &self.grid else { return };
        let mut files = self.seen.files.clone();
        sort(&mut files, order);
        let cells = grid.lay(&vec![None; files.len()]);
        let places = files.into_iter().map(|file| file.name).zip(cells).collect();
        self.act(Deed::Place(places), desktop);
    }
}
