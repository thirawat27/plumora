//! The start menu: when it is open, and what the keys do in it.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use alovira::{Ui, rect};
use plumora_base::complain;
use plumora_look::corner::{bars, free, place};
use plumora_look::link::{Act, State, Timer, Ways};
use plumora_look::settings::{self, SIMPLE, Simple};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId, Side, Window};
use plumora_look::{Answer, Desktop, Field, Menu, Popup, Program, open_settings, panel, turn};

use crate::act::{Does, act, choose, items};
use crate::disk::{self, Disk};
use crate::entries::{Entry, Goes, Shelf, What, of_part};
use crate::files::{File, Files};
use crate::found::{find, ways_out};
use crate::grid::{Grid, Way};
use crate::keys::{Wanted, take_keys};
use crate::kinds::{Part, parts};
use crate::leaving::area;
use crate::timers;
use crate::used::Used;
use crate::view::{self, Foot, Pressed, ROW, ROWS, Sheet, TILES};

const SIZE: (f32, f32) = (620.0, 500.0);
/// How often it looks whether the disk has answered.
const AGAIN: Duration = Duration::from_millis(40);
/// A menu that somebody had opened in the time before this program is not there any more.
const BEFORE: Duration = Duration::from_secs(1);
/// After it was used, what the card and the pictures took stays with the program. A fresh one needs a fraction of it, and
/// the session starts that at once.
pub fn rest(desktop: &Desktop) -> Duration {
    Duration::from_secs(if desktop.settings.get(&SIMPLE) == Simple::On { 5 } else { 60 })
}

pub struct Launcher {
    open: Option<Open>,
    used: Used,
    /// What it was the last time, until it is read again.
    disk: Disk,
    /// What the daemon will repeat of what it was told.
    echoes: Vec<Option<String>>,
    began: Instant,
    has_heard: bool,
    /// When it was used for the last time.
    closed: Option<Instant>,
    known: Known,
    /// Somebody has chosen something that has a panel of its own.
    goes: Option<Goes>,
}

/// What else can be found: how somebody can leave now, and the timers that run.
#[derive(Default)]
struct Known {
    ways: Ways,
    timers: Vec<Timer>,
}

/// The menu as long as it is on the screen.
#[derive(Default)]
struct Open {
    /// Empty where nobody knows it: then the window manager takes the one that is used.
    screen: String,
    field: Field,
    part: Part,
    /// The keys are at the side, and not on the page.
    is_beside: bool,
    /// The keys are in the last line, on this button.
    foot: Option<Foot>,
    marked: Option<usize>,
    rolled: f32,
    parts_rolled: f32,
    disk: Option<Receiver<Disk>>,
    files: Option<Files>,
    found: Found,
    /// Of something that was clicked with the other button, or on which Tab was pressed.
    menu: Option<Menu<Does>>,
    is_begun: bool,
}

/// What was found, and by what: as long as that is the same, nothing has to be searched again.
#[derive(Default)]
struct Found {
    text: String,
    files: Vec<File>,
    windows: Vec<Window>,
    programs: usize,
    timers: Vec<Timer>,
    entries: Vec<Entry>,
}

impl Launcher {
    pub fn new() -> Self {
        let (used, began) = (Used::of_session(), Instant::now());
        Self {
            open: None,
            used,
            disk: Disk::default(),
            echoes: Vec::new(),
            began,
            known: Known::default(),
            goes: None,
            has_heard: false,
            closed: None,
        }
    }

    /// When it was used for the last time.
    pub fn closed(&self) -> Option<Instant> {
        self.closed
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// What the daemon has told, for what is found.
    pub fn know(&mut self, state: &State) {
        match state {
            State::Ways(ways) => self.known.ways = ways.clone(),
            State::Timers(timers) => self.known.timers.clone_from(timers),
            _ => {}
        }
    }

    /// What somebody has just chosen here, once.
    pub fn goes(&mut self) -> Option<Goes> {
        self.goes.take()
    }

    /// Something else is on the screen now.
    pub fn give_way(&mut self, desktop: &mut Desktop) {
        if self.open.is_some() {
            self.close(desktop);
        }
    }

    fn show(&mut self, screen: String) {
        // Somebody may have had it forgotten.
        self.used = Used::of_session();
        self.open = Some(Open { screen, disk: disk::read(), ..Open::default() });
    }

    /// The bar lights its button after it.
    fn tell(&mut self, desktop: &mut Desktop) {
        let is = self.open.as_ref().map(|open| open.screen.clone());
        if desktop.act(Act::Menu(is.clone())) {
            self.echoes.push(is);
        }
    }

    fn close(&mut self, desktop: &mut Desktop) {
        self.leave();
        self.tell(desktop);
    }

    fn go(&mut self, goes: Goes, desktop: &mut Desktop) {
        self.goes = Some(goes);
        self.close(desktop);
    }

    fn leave(&mut self) {
        self.closed = self.open.take().map(|_| Instant::now()).or(self.closed);
    }
}

impl Program for Launcher {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let Some(open) = &self.open else { return Vec::new() };
        let screen = desktop.screens.iter().find(|screen| screen.name == open.screen);
        vec![Layer {
            name: "plumora-menu",
            screen: screen.map_or_else(ScreenId::default, |screen| screen.id),
            // Also in front of a film that fills the screen.
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: 0,
            keys: Keys::Always,
        }]
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
        let State::Menu(wanted) = state else { return };
        let is_old = !std::mem::replace(&mut self.has_heard, true) && self.began.elapsed() < BEFORE;
        if self.echoes.first() == Some(&wanted) {
            self.echoes.remove(0);
            return;
        }
        self.echoes.clear();
        if wanted.as_ref() == self.open.as_ref().map(|open| &open.screen) {
            return;
        }
        match wanted {
            Some(_) if is_old => self.tell(desktop),
            Some(screen) => self.show(screen),
            None => self.leave(),
        }
    }

    fn ask_for_menu(&mut self, desktop: &mut Desktop) {
        if self.open.is_some() {
            return self.close(desktop);
        }
        self.show(desktop.used_screen().map(|screen| screen.name.clone()).unwrap_or_default());
        self.tell(desktop);
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let Some(open) = &mut self.open else { return Look { input: Some(Vec::new()), blurred: Vec::new() } };
        let bars = bars(desktop.bars(), &open.screen);
        let (free, is_mirrored) = (free(ui.area(), &bars), desktop.words.is_from_right());
        let sheet = Sheet { panel: place(free, &bars, is_mirrored, SIZE, (&[settings::Part::Start], 0)), is_mirrored };
        // A click on a bar belongs to the bar, which then closes the menu.
        let look = Look { input: Some(vec![area(free)]), blurred: area(sheet.panel).rounded(view::CORNERS as i32) };
        if let Some(disk) = open.disk.as_ref().and_then(|disk| disk.try_recv().ok()) {
            (self.disk, open.disk) = (disk, None);
        }
        let input = &ui.ctx.input;
        let is_outside = (input.pressed || input.secondary_clicked)
            && input.pointer.is_some_and(|pointer| !sheet.panel.contains(pointer));
        panel(ui, sheet.panel, view::CORNERS);
        let chosen = open.show(ui, &sheet, (layer, desktop), (&self.used, &self.disk, &self.known));
        if open.disk.is_some() || open.files.as_ref().is_some_and(Files::looks) {
            ui.ctx.request_repaint_after(AGAIN);
        }
        match chosen {
            Some(Chosen::Entry(What::Leave(leave))) => self.go(Goes::Leave(Some(leave)), desktop),
            Some(Chosen::Leave) => self.go(Goes::Leave(None), desktop),
            Some(Chosen::Entry(What::Work(does))) => self.go(Goes::Work(does), desktop),
            Some(Chosen::Entry(what)) => {
                if let What::Copy(text) = &what {
                    ui.ctx.copy_text(text.clone());
                }
                choose(&what, desktop, &mut self.used);
                self.close(desktop);
            }
            Some(Chosen::Settings) => {
                if let Err(error) = open_settings("") {
                    complain!("plumora-menu: {error}");
                }
                self.close(desktop);
            }
            Some(Chosen::Nothing) => self.close(desktop),
            None if is_outside => self.close(desktop),
            None => {}
        }
        look
    }

    fn popup(&self) -> Option<Popup> {
        Some(self.open.as_ref()?.menu.as_ref()?.popup())
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let Some(menu) = self.open.as_mut().and_then(|open| open.menu.as_mut()) else { return Look::default() };
        let (look, answer) = menu.draw(ui, desktop.words.is_from_right());
        let is_done = match answer {
            Answer::Open => return look,
            Answer::Closed => false,
            Answer::Chosen(does) => {
                if let Does::Copy(text) = &does {
                    ui.ctx.copy_text(text.clone());
                }
                match &does {
                    Does::Choose(What::Work(does)) => self.goes = Some(Goes::Work(does.clone())),
                    Does::Choose(What::Leave(leave)) => self.goes = Some(Goes::Leave(Some(*leave))),
                    _ => {}
                }
                act(does, desktop, &mut self.used)
            }
        };
        self.popup_closed();
        if is_done {
            self.close(desktop);
        }
        look
    }

    fn popup_closed(&mut self) {
        if let Some(open) = &mut self.open {
            open.menu = None;
        }
    }
}

/// What somebody has done that closes the menu.
enum Chosen {
    Entry(What),
    Settings,
    Leave,
    Nothing,
}

impl Chosen {
    fn of(foot: Foot) -> Self {
        match foot {
            Foot::Settings => Self::Settings,
            Foot::Leave => Self::Leave,
        }
    }
}

impl Open {
    fn show(
        &mut self,
        ui: &mut Ui,
        sheet: &Sheet,
        (layer, desktop): (&Layer, &mut Desktop),
        (used, disk, others): (&Used, &Disk, &Known),
    ) -> Option<Chosen> {
        if !std::mem::replace(&mut self.is_begun, true) {
            self.field.begin(ui.ctx.time());
        }
        // In the last line the arrows go from button to button, whatever is in the field.
        let keys = take_keys(ui, !self.field.text().is_empty() && self.foot.is_none(), sheet.is_mirrored);
        let hint = desktop.words.say("Search apps, files and settings");
        self.field.show(ui, sheet.search(), hint, sheet.is_mirrored);
        let is_search = !self.field.text().trim().is_empty();
        let shelves = if is_search {
            self.search(ui, desktop, (used, disk, others));
            vec![Shelf { heading: None, entries: self.found.entries.clone() }]
        } else {
            if !std::mem::take(&mut self.found.text).is_empty() {
                (self.marked, self.rolled, self.is_beside, self.foot) = (None, 0.0, false, None);
            }
            of_part(self.part, desktop, used, disk)
        };
        let form = if is_search || self.part == Part::Recent { ROWS } else { TILES };
        let counts: Vec<_> = shelves.iter().map(|shelf| (shelf.entries.len(), shelf.heading.is_some())).collect();
        let grid = Grid::new(form, sheet.page().width(), &counts);
        let headings: Vec<&str> = shelves.iter().filter_map(|shelf| shelf.heading.as_deref()).collect();
        let entries: Vec<Entry> = shelves.iter().flat_map(|shelf| shelf.entries.iter().cloned()).collect();
        let sides = parts(desktop.programs.all());

        let mut has_more = false;
        for key in keys {
            match key {
                Wanted::Leave if self.field.text().is_empty() => return Some(Chosen::Nothing),
                Wanted::Leave => self.field.clear(),
                Wanted::Choose if self.foot.is_some() => return self.foot.map(Chosen::of),
                Wanted::More if self.foot.is_some() => {}
                Wanted::Choose if self.is_beside => self.enter(),
                Wanted::Choose => {
                    if let Some(entry) = self.marked.and_then(|marked| entries.get(marked)) {
                        return Some(Chosen::Entry(entry.what.clone()));
                    }
                }
                Wanted::More if self.is_beside => self.enter(),
                Wanted::More => has_more = true,
                Wanted::Go(way) => self.go(way, &grid, sheet, (&sides, is_search)),
            }
            ui.ctx.request_repaint();
        }

        let chosen = (!is_search).then_some(self.part);
        if let Some(part) = view::show_parts(ui, sheet, (&sides, chosen, &mut self.parts_rolled), desktop) {
            self.field.clear();
            self.turn_to(part);
            ui.ctx.request_repaint();
        }
        let marked = self.marked.filter(|_| !self.is_beside && self.foot.is_none());
        let page = (marked, &mut self.rolled);
        let pressed = turn(ui, "page", (is_search, self.part), |ui| {
            view::show_page(ui, sheet, (&grid, form), (&entries, &headings), page, desktop)
        });
        if entries.is_empty() && !self.files.as_ref().is_some_and(Files::looks) {
            let words = &desktop.words;
            let text = if is_search { words.say("Nothing found") } else { words.say("Nothing here yet") };
            view::show_nothing(ui, sheet, text);
        }
        let more = match pressed {
            Some(Pressed::Chosen(number)) => return Some(Chosen::Entry(entries[number].what.clone())),
            Some(Pressed::Menu(number)) => ui.ctx.input.pointer.map(|at| (number, rect(at.x, at.y, 1.0, 1.0))),
            None => {
                let marked = marked.filter(|marked| has_more && *marked < entries.len());
                marked.map(|marked| (marked, view::place_of(sheet, grid.cells[marked], self.rolled)))
            }
        };
        if let Some((number, around)) = more {
            self.menu = Some(Menu::new(ui, (layer, Side::Below), around, items(&entries[number], desktop)));
        }
        view::show_foot(ui, sheet, disk, self.foot, &desktop.words).map(Chosen::of)
    }

    /// Looks for what is in the field, if that or what there is has changed.
    fn search(&mut self, ui: &mut Ui, desktop: &Desktop, (used, disk, others): (&Used, &Disk, &Known)) {
        let text = self.field.text().trim().to_string();
        if self.files.is_none() && !disk.places.is_empty() {
            // The home folder has all the others in it, so it comes last.
            let folders = disk.places.iter().map(|place| place.path.clone());
            let mut folders: Vec<PathBuf> = folders.collect();
            folders.rotate_left(1);
            self.files = Files::new(folders);
        }
        let mut files = Vec::new();
        if let Some(all) = &mut self.files {
            all.look_for(&text);
            all.take();
            files = all.found().to_vec();
        }
        let (windows, programs) = (&desktop.windows, desktop.programs.all().len());
        let known = &self.found;
        if known.text == text
            && known.files == files
            && known.windows == *windows
            && known.programs == programs
            && known.timers == others.timers
        {
            return;
        }
        let mut entries = timers::of(&text, &others.timers, desktop);
        entries.extend(find(&text, desktop, used, &files, disk.places.first().map(|place| &place.path)));
        entries.extend(ways_out(&text, &desktop.words, &others.ways));
        if known.text == text {
            // Something has come between them: the mark stays with what it was on.
            let marked = self.marked.and_then(|marked| known.entries.get(marked));
            let marked = marked.and_then(|entry| entries.iter().position(|it| it.what == entry.what));
            self.marked = if self.marked == Some(0) { Some(0) } else { marked.or(Some(0)) };
        } else {
            (self.marked, self.rolled, self.is_beside, self.foot) = (Some(0), 0.0, false, None);
        }
        self.found = Found { text, files, windows: windows.clone(), programs, timers: others.timers.clone(), entries };
        ui.ctx.request_repaint();
    }

    fn turn_to(&mut self, part: Part) {
        (self.part, self.marked, self.rolled, self.foot) = (part, None, 0.0, None);
    }

    /// From the side to the page.
    fn enter(&mut self) {
        (self.is_beside, self.marked) = (false, Some(0));
    }

    fn go(&mut self, way: Way, grid: &Grid, sheet: &Sheet, (sides, is_search): (&[Part], bool)) {
        if let Some(foot) = self.foot {
            return self.foot = foot.after(way);
        }
        if self.is_beside {
            let last = sides.len() - 1;
            let own = sides.iter().position(|part| *part == self.part).unwrap_or(0);
            let next = match way {
                Way::Down if own == last => return self.foot = Some(Foot::Settings),
                Way::Up => own.saturating_sub(1),
                Way::Down => (own + 1).min(last),
                Way::First | Way::PageUp => 0,
                Way::Last | Way::PageDown => last,
                Way::On => return self.enter(),
                Way::Back => return,
            };
            self.turn_to(sides[next]);
            let (top, high) = (view::top_of(sides, next), sheet.parts().height());
            self.parts_rolled = self.parts_rolled.min(top).max(top + ROW - high);
            return;
        }
        let seen = sheet.page().height();
        match grid.go(self.marked, way, seen) {
            Some(_) if self.marked.is_none() && way == Way::Back => self.is_beside = true,
            Some(next) => {
                self.marked = Some(next);
                self.rolled = grid.roll_to(next, self.rolled, seen);
            }
            None if way == Way::Down => self.foot = Some(Foot::Settings),
            None if way == Way::Back && !is_search => self.is_beside = true,
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use alovira::rect;

    use super::{Foot, Grid, Open, Part, Sheet, TILES, Way};

    #[test]
    fn the_keys_reach_the_last_line_and_come_back() {
        let sheet = Sheet { panel: rect(0.0, 0.0, 620.0, 500.0), is_mirrored: false };
        let grid = Grid::new(TILES, 400.0, &[(3, false)]);
        let mut open = Open { marked: Some(2), ..Open::default() };
        let mut go = |way| {
            open.go(way, &grid, &sheet, (&[Part::default()], false));
            (open.foot, open.marked)
        };
        assert_eq!(go(Way::Down), (Some(Foot::Settings), Some(2)));
        assert_eq!(go(Way::On), (Some(Foot::Leave), Some(2)));
        assert_eq!(go(Way::Down), (Some(Foot::Leave), Some(2)));
        assert_eq!(go(Way::Back), (Some(Foot::Settings), Some(2)));
        assert_eq!(go(Way::Up), (None, Some(2)));
        // From the parts at the side it is the same.
        let mut open = Open { is_beside: true, ..Open::default() };
        open.go(Way::Down, &grid, &sheet, (&[Part::default()], false));
        assert_eq!((open.foot, open.is_beside), (Some(Foot::Settings), true));
    }
}
