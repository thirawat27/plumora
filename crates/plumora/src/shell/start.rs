//! The start menu: the programs, and what the search finds besides them.

use super::carry::{Held, sorted};
use super::leave::End;
use super::*;
use crate::habits::Habits;
use crate::places::Place;
use crate::recent::Recent;
use alovira::input::Key;

mod form;
mod found;
mod offers;

use found::{Entry, Found, Spot, Way};

/// Programs that are on the bar until the person chooses others, if they are installed.
pub(super) const PINNED: [&str; 8] = [
    "thunar",
    // Debian, Arch and openSUSE, Fedora, and the snap of Ubuntu each give Firefox another name.
    "firefox-esr",
    "firefox",
    "org.mozilla.firefox",
    "firefox_firefox",
    "foot",
    "org.xfce.mousepad",
    "org.gnome.Software",
];

/// From one line of the ways to end to the next.
const LINE: f32 = 46.0;

/// What the start menu shows first, after those.
const FAVORITES: [&str; 10] = [
    "atril",
    "org.xfce.ristretto",
    "io.github.celluloid_player.Celluloid",
    "galculator",
    "org.gnome.FileRoller",
    "xarchiver",
    "xfce4-taskmanager",
    "undora-tools",
    "org.gnome.SimpleScan",
    "calamares",
];

/// What the start menu lists.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Shelf {
    #[default]
    Favorites,
    All,
    Of(Group),
    Places,
    Recent,
}

const SHELVES: [(Icon, Shelf); 8] = [
    (icons::STAR, Shelf::Favorites),
    (icons::APPS, Shelf::All),
    (icons::DOCUMENT, Shelf::Of(Group::Office)),
    (icons::PHOTO, Shelf::Of(Group::Media)),
    (icons::TOOLBOX, Shelf::Of(Group::Tools)),
    (icons::GEAR, Shelf::Of(Group::System)),
    (icons::FOLDER, Shelf::Places),
    (icons::HISTORY, Shelf::Recent),
];

impl Shelf {
    pub(super) fn name(self) -> Word {
        match self {
            Self::Favorites => Word::Favorites,
            Self::All => Word::All,
            Self::Of(group) => group.name(),
            Self::Places => Word::Places,
            Self::Recent => Word::LastFiles,
        }
    }
}

/// What the foot of the menu does to end.
#[derive(Clone, Copy)]
enum Out {
    Run(&'static [&'static str]),
    End(End),
}

/// What the menu knows, and what is done with it now.
#[derive(Default)]
pub(super) struct Menu {
    /// The programs that the person has put first, in that order.
    pub favorites: Vec<String>,
    pub places: Vec<Place>,
    pub recent: Vec<Recent>,
    pub habits: Habits,
    /// The names of all programs in the folders for commands, sorted.
    pub commands: Rc<Vec<String>>,
    /// The programs that the person has taken out, and whether they are shown all the same.
    hidden: Vec<App>,
    shows_hidden: bool,
    /// The place in the list that Enter opens.
    marked: usize,
    /// Whether the arrows have chosen it. While somebody types, they move in the text.
    is_chosen: bool,
    /// Whether the arrows are among the shelves.
    on_shelves: bool,
    /// The field for the search, once it was drawn.
    field: Option<Id>,
    /// What is listed, and what it was made from.
    found: Option<(Source, Rc<Found>)>,
    offer: Option<offers::Offer>,
    form: Option<form::Form>,
    /// A favorite in the hand.
    held: Option<Held<String>>,
    /// Whether the key for menus was pressed since the last picture.
    wants_offer: bool,
}

/// Everything from which a list is made, and that can change while the menu is there: what is typed, the shelf,
/// the columns, how many programs there are, the windows with their titles, and the turns of the files and of what
/// extensions have found.
#[derive(Clone, Debug, PartialEq)]
struct Source(String, Shelf, usize, usize, Vec<(u32, String)>, [usize; 2]);

/// What the person has put first, or what is usual.
fn read_favorites(text: Option<String>) -> Vec<String> {
    let Some(text) = text else { return PINNED.iter().chain(&FAVORITES).map(|id| id.to_string()).collect() };
    text.lines().map(str::trim).filter(|id| !id.is_empty()).map(str::to_string).collect()
}

impl Menu {
    /// What the person has done with it before.
    pub fn kept() -> Self {
        Self { favorites: read_favorites(kept("favorites")), habits: Habits::read(), ..Default::default() }
    }
}

impl Shell {
    /// Makes the menu ready for somebody who opens it.
    pub(super) fn begin_menu(&mut self) {
        self.search.clear();
        self.ending = false;
        self.shelf = self.shown_shelves().first().map_or(Shelf::All, |(_, shelf)| *shelf);
        let menu = &mut self.menu;
        (menu.marked, menu.is_chosen, menu.on_shelves, menu.shows_hidden) = (0, false, false, false);
        (menu.found, menu.offer, menu.form, menu.held) = (None, None, None, None);
        (menu.field, menu.wants_offer) = (None, false);
        self.files.read();
        // Programs may have come or gone since the last time.
        self.read_apps();
        self.ask_ways();
        // Each of them alone: a folder on a server that does not answer holds up only the places.
        self.worker.ask("places", crate::places::read, |shell, places| {
            (shell.menu.places, shell.menu.found) = (places, None);
        });
        if self.style.menu_recent {
            // Somebody who wants no such list has none here, whatever other programs still write.
            let read =
                || Some(crate::recent::read()).filter(|all| all.is_empty() || settings::keeps_recent());
            self.worker.ask(
                "recent",
                move || read().unwrap_or_default(),
                |shell, recent| {
                    (shell.menu.recent, shell.menu.found) = (recent, None);
                },
            );
        }
        self.read_commands();
        self.look_at_devices();
    }

    pub(super) fn read_commands(&mut self) {
        self.worker.ask("commands", crate::commands::programs, |shell, commands| {
            shell.menu.commands = Rc::new(commands);
            shell.menu.found = None;
            shell.know_ways();
        });
    }

    /// Notes which programs there are, after they were read.
    pub(super) fn meet_apps(&mut self, hidden: Vec<App>) {
        (self.menu.hidden, self.menu.found) = (hidden, None);
        if self.menu.habits.meet(self.apps.iter().map(|app| app.id.as_str())) {
            self.keep_habits();
        }
    }

    pub(super) fn keep_habits(&self) {
        let habits = self.menu.habits.clone();
        self.worker.tell("habits", move || habits.keep());
    }

    /// What makes this program use the second graphics card, if it wants that or the person does.
    pub(super) fn card_for(&self, app: &App, is_wanted: bool) -> Vec<(String, String)> {
        let card = self.fast_card().filter(|_| is_wanted || app.is_heavy);
        card.map(|card| card.environment.clone()).unwrap_or_default()
    }

    /// Escape first puts back what is dragged on a bar, and closes what is open in the menu before the menu
    /// itself. Whether there was something.
    pub fn step_back(&mut self) -> bool {
        self.put_back()
            || self.open == Some(View::Start)
                && (self.menu.offer.take().is_some() || self.menu.form.take().is_some())
    }

    /// The key for menus: what there is for what is marked. Whether the menu is there at all.
    pub fn offer_by_key(&mut self) -> bool {
        if self.open != Some(View::Start) || self.menu.form.is_some() {
            return false;
        }
        self.menu.wants_offer = true;
        true
    }

    /// The parts of the menu that the person wants, without groups that have no program.
    fn shown_shelves(&self) -> Vec<(Icon, Shelf)> {
        let style = &self.style;
        let is_shown = |shelf: Shelf| match shelf {
            Shelf::Favorites => style.menu_favorites,
            Shelf::All => true,
            Shelf::Of(group) => style.menu_groups && self.apps.iter().any(|app| app.group == group),
            Shelf::Places => style.menu_places,
            Shelf::Recent => style.menu_recent,
        };
        SHELVES.into_iter().filter(|(_, shelf)| is_shown(*shelf)).collect()
    }

    pub(super) fn start(&mut self, ui: &mut Ui) {
        if self.menu.form.is_some() {
            return self.show_form(ui);
        }
        let area = ui.area();
        let line = ui.surface.separator();
        if self.menu.offer.is_some() {
            self.show_offer(ui);
        }

        const SIDE: f32 = 164.0;
        const FOOT: f32 = 52.0;
        let field_high = ui.ctx.theme.control_height;
        let top = area.min.y + field_high + 12.0;
        // Some computers have more ways to end than fit beside each other.
        let more = if self.ending { self.foot_lines() - 1.0 } else { 0.0 };
        let bottom = area.max.y - FOOT - more * LINE;
        let shelves = self.shown_shelves();
        // One shelf alone is nothing to choose from.
        let side = if shelves.len() > 1 { SIDE + 12.0 } else { 0.0 };
        let list = Rect::from_min_max(vec2(area.min.x + side, top), vec2(area.max.x, bottom - 8.0));
        let columns = self.menu_columns(list.width());

        let hint = self.say(Word::Search);
        self.find_field(ui, ui.id().with(("field", hint)));
        let mut found = self.list(columns);
        let has_moved = self.walk_list(ui, &found, &shelves);
        let (entered, in_terminal) = self.take_enter(ui);
        if entered && let Some(entry) = found.entries.get(self.menu.marked) {
            self.open_entry(entry, in_terminal);
            found = self.list(columns);
            ui.ctx.request_repaint();
        }

        let glass = std::mem::replace(&mut ui.surface.glass, true);
        let field = ui.add(TextField::new(hint, &mut self.search).search().width(area.width()));
        ui.surface.glass = glass;
        self.menu.field = Some(field.id);
        if field.changed {
            (self.menu.marked, self.menu.is_chosen, self.menu.on_shelves) = (0, false, false);
            found = self.list(columns);
        }

        let column = rect(area.min.x, top, SIDE, bottom - 8.0 - top);
        if side > 0.0 {
            self.show_shelves(ui, column, &shelves);
        }
        self.menu.marked = self.menu.marked.min(found.entries.len().saturating_sub(1));
        if !self.search.trim().is_empty() {
            self.tell_found(ui, &found);
        }
        let list = self.turn(area, list);
        self.show_found(ui, list, &found, has_moved);
        ui.painter().line(vec2(area.min.x, bottom), vec2(area.max.x, bottom), 1.0, line);
        self.foot(ui, rect(area.min.x, bottom + 10.0, area.width(), FOOT - 10.0 + more * LINE));
    }

    /// The list for what is typed, or the one of the shelf. It is made again when something of it is new.
    fn list(&mut self, columns: usize) -> Rc<Found> {
        let wanted = self.search.trim().to_string();
        self.ask_extras(&wanted.to_lowercase());
        let windows = self.windows.iter().map(|window| (window.number, window.title.clone())).collect();
        let turns = [self.files.turn(), self.extras.finds];
        let source = Source(wanted, self.shelf, columns, self.apps.len(), windows, turns);
        if let Some((_, found)) = self.menu.found.as_ref().filter(|(known, _)| *known == source) {
            return found.clone();
        }
        let found = Rc::new(self.look_for(&source.0, columns));
        self.menu.found = Some((source, found.clone()));
        found
    }

    /// The field has the keyboard before it is there for the first time: somebody may have typed already.
    /// Letters come back to it from everywhere.
    fn find_field(&mut self, ui: &mut Ui, id: Id) {
        // Space presses the button that the Tab key has reached.
        let is_typed = !matches!(ui.ctx.input.text.as_str(), "" | " ") && self.menu.offer.is_none();
        if self.menu.field.is_none() || is_typed || ui.ctx.focus().is_none() {
            ui.ctx.set_focus(Some(id));
        }
    }

    /// Whether Enter is for the list, and whether Ctrl was held with it.
    fn take_enter(&mut self, ui: &mut Ui) -> (bool, bool) {
        // It also presses the button that the Tab key has reached.
        let is_elsewhere =
            ui.ctx.focus().is_some_and(|focus| Some(focus) != self.menu.field && ui.ctx.shows_focus(focus));
        let entered = !is_elsewhere && ui.ctx.input.take_key(Key::Enter);
        (entered, ui.ctx.input.modifiers.ctrl)
    }

    /// The arrows go through the list and the shelves. Whether another one is marked.
    fn walk_list(&mut self, ui: &mut Ui, found: &Found, shelves: &[(Icon, Shelf)]) -> bool {
        let is_searching = !self.search.trim().is_empty();
        let (back, on) =
            if self.language.starts_right() { (Key::Right, Key::Left) } else { (Key::Left, Key::Right) };
        let ways = [(Key::Up, Way::Up), (Key::Down, Way::Down), (back, Way::Back), (on, Way::On)];
        let with_ctrl = ui.ctx.input.modifiers.ctrl;
        let mut has_moved = false;
        for (key, way) in ways {
            let is_side = matches!(way, Way::Back | Way::On);
            // In a text that is typed, these move the caret, until the list was reached.
            if is_side && is_searching && !self.menu.is_chosen {
                continue;
            }
            while ui.ctx.input.take_key(key) {
                has_moved = true;
                ui.ctx.set_focus(self.menu.field);
                self.go(found, shelves, way, with_ctrl, is_searching);
            }
        }
        for (key, way) in [(Key::PageUp, Way::Up), (Key::PageDown, Way::Down)] {
            while ui.ctx.input.take_key(key) {
                has_moved = true;
                (0..6).for_each(|_| self.menu.marked = found.step(self.menu.marked, way));
                (self.menu.is_chosen, self.menu.on_shelves) = (true, false);
            }
        }
        has_moved
    }

    fn go(
        &mut self,
        found: &Found,
        shelves: &[(Icon, Shelf)],
        way: Way,
        with_ctrl: bool,
        is_searching: bool,
    ) {
        let menu = &mut self.menu;
        if menu.on_shelves {
            let now = shelves.iter().position(|(_, shelf)| *shelf == self.shelf).unwrap_or(0);
            match way {
                Way::On => (menu.on_shelves, menu.is_chosen, menu.marked) = (false, true, 0),
                Way::Up | Way::Down => {
                    let next = if way == Way::Up { now.saturating_sub(1) } else { now + 1 };
                    if let Some((_, shelf)) = shelves.get(next) {
                        (self.shelf, menu.marked) = (*shelf, 0);
                    }
                }
                Way::Back => {}
            }
            return;
        }
        let is_first = found.spots.get(menu.marked).is_none_or(|spot| spot.column == 0);
        let can_leave = !is_searching && shelves.len() > 1 && !with_ctrl;
        if way == Way::Back && can_leave && (is_first || !menu.is_chosen) {
            (menu.on_shelves, menu.is_chosen) = (true, false);
            return;
        }
        // The first key shows where the keyboard is.
        if !menu.is_chosen && !is_searching {
            menu.is_chosen = true;
            return;
        }
        menu.is_chosen = true;
        let next = found.step(menu.marked, way);
        if with_ctrl && !is_searching && self.shelf == Shelf::Favorites {
            self.move_favorite(self.menu.marked, next);
        }
        self.menu.marked = next;
    }

    fn move_favorite(&mut self, from: usize, to: usize) {
        if let Some(sorted) = self.sorted_favorites(from, to) {
            (self.menu.favorites, self.menu.found) = (sorted, None);
            self.keep_favorites();
        }
    }

    /// The favorites with one at the place of another. Those that are not installed keep their neighbours.
    fn sorted_favorites(&self, from: usize, to: usize) -> Option<Vec<String>> {
        let shown: Vec<String> = self.favorites().into_iter().map(|app| app.id).collect();
        sorted(&self.menu.favorites, &shown, from, to)
    }

    fn show_found(&mut self, ui: &mut Ui, list: Rect, found: &Found, has_moved: bool) {
        let (tint, quiet, accent) = (self.tint(), ui.surface.secondary(), ui.ctx.theme.accent);
        let is_searching = !self.search.trim().is_empty();
        if found.entries.is_empty() {
            let place = rect(list.min.x, list.min.y, list.width(), 38.0);
            let word = if is_searching { Word::NothingFound } else { Word::NothingHere };
            self.write(ui, place, self.say(word), TextStyle::new(13.5), quiet);
        }
        let can_drag = self.shelf == Shelf::Favorites && !is_searching;
        let starts_right = self.language.starts_right();
        let shows_mark = is_searching || self.menu.is_chosen;
        let (mut opened, mut asked, mut dropped) = (None, None, None);
        let wants_offer = std::mem::take(&mut self.menu.wants_offer);
        // Every list has a place of its own, so that a new one starts from above.
        let name = if is_searching { ("found", 0) } else { ("shelf", self.shelf.name() as usize) };
        ui.at(Id::new(name), list, |ui| {
            let scroll = Scroll::vertical();
            self.roll_to_marked(ui, &scroll, list, found, has_moved);
            roll(ui, &scroll, list.height(), |ui| {
                let all = ui.allocate(vec2(ui.available_width(), found.high));
                let all = rect(all.min.x, all.min.y, all.width() - 12.0, all.height());
                let seen = ui.clip();
                self.show_titles(ui, all, found);
                let place_of = |spot: &Spot| {
                    let wide = all.width() / spot.columns as f32;
                    let column = if starts_right { spot.columns - 1 - spot.column } else { spot.column };
                    let left = all.min.x + wide * column as f32;
                    rect(left, all.min.y + spot.top, wide, spot.high).shrink(1.0)
                };
                let target = self.menu.held.as_ref().filter(|held| held.moves).map(|held| {
                    let near = |spot: &Spot| place_of(spot).center().distance(held.at);
                    let spots = found.spots.iter().enumerate();
                    spots.min_by(|(_, a), (_, b)| near(a).total_cmp(&near(b))).map_or(0, |(index, _)| index)
                });
                for (index, (entry, spot)) in found.entries.iter().zip(&found.spots).enumerate() {
                    let place = place_of(spot);
                    if place.max.y < seen.min.y || place.min.y > seen.max.y {
                        continue;
                    }
                    let is_marked = shows_mark && index == self.menu.marked && !self.menu.on_shelves;
                    let r = self.entry_spot(ui, entry, index, place, can_drag);
                    if is_marked {
                        ui.painter().fill(place, 10.0, tint);
                    }
                    if is_marked && self.menu.is_chosen {
                        told::is_at(ui, r.id);
                    }
                    let is_held = match (&self.menu.held, entry) {
                        (Some(held), Entry::App(app)) => held.moves && held.id == app.id,
                        _ => false,
                    };
                    if target == Some(index) && !is_held {
                        ui.painter().stroke(place, 10.0, 2.0, accent);
                    }
                    ui.faded(if is_held { 0.35 } else { 1.0 }, |ui| self.show_entry(ui, place, entry));
                    if r.released && is_held {
                        dropped = Some((index, target.unwrap_or(index)));
                    } else if r.clicked && self.menu.held.as_ref().is_none_or(|held| !held.moves) {
                        opened = Some(index);
                    }
                    if r.secondary_clicked {
                        asked = Some((index, r.pointer.unwrap_or(place.center())));
                    } else if wants_offer && is_marked {
                        asked = Some((index, place.center()));
                    }
                }
                self.show_held(ui);
            });
        });
        if !ui.ctx.input.down && self.menu.held.is_some() {
            self.menu.held = None;
        }
        if let Some((from, to)) = dropped {
            self.move_favorite(from, to);
        } else if let Some(index) = opened {
            self.open_entry(&found.entries[index], ui.ctx.input.modifiers.ctrl);
        } else if let Some((index, at)) = asked {
            self.menu.marked = index;
            self.offer_entry(&found.entries[index], at);
        }
    }

    /// Rolls the list until the marked entry is seen. One that was found anew starts from above.
    fn roll_to_marked(&self, ui: &mut Ui, scroll: &Scroll, list: Rect, found: &Found, has_moved: bool) {
        let menu = &self.menu;
        let now = scroll.offset(ui).y;
        let wanted = match found.spots.get(menu.marked) {
            Some(spot) if has_moved => {
                // The first one brings its title along.
                let top = if menu.marked == 0 { 0.0 } else { spot.top };
                now.min(top).max(spot.top + spot.high - list.height())
            }
            _ if !self.search.trim().is_empty()
                && menu.marked == 0
                && !menu.is_chosen
                && self.is_new_list(ui) =>
            {
                0.0
            }
            _ => now,
        };
        if wanted != now {
            scroll.scroll_to(ui, vec2(0.0, wanted));
        }
    }

    /// The words above the parts of the list, as far as they are seen.
    fn show_titles(&self, ui: &mut Ui, all: Rect, found: &Found) {
        let (seen, quiet) = (ui.clip(), ui.surface.secondary());
        let title = TextStyle::new(12.0).weight(Weight::Bold).max_lines(1);
        for (top, word) in &found.titles {
            let place = rect(all.min.x + 10.0, all.min.y + top, all.width() - 20.0, found::TITLE);
            if place.max.y > seen.min.y && place.min.y < seen.max.y {
                self.label(ui, place, self.say(*word), title, quiet);
            }
        }
    }

    /// The favorite that the hand carries to another place.
    fn show_held(&self, ui: &mut Ui) {
        if let Some(held) = self.menu.held.as_ref().filter(|held| held.moves)
            && let Some(app) = self.apps.iter().find(|app| app.id == held.id)
        {
            let size = Vec2::splat(self.menu_sizes().0 * 1.15);
            let place = Rect::from_center_size(held.at, size);
            ui.faded(0.9, |ui| show_icon(ui, place, app));
        }
    }

    /// How much was found, and what the Enter key takes.
    fn tell_found(&self, ui: &mut Ui, found: &Found) {
        if !ui.ctx.accessibility() {
            return;
        }
        match found.entries.first() {
            Some(first) => {
                let (name, count) = (self.name_of_entry(first), found.entries.len());
                announce(ui, &format!("{name}. {}: {count}", self.say(Word::Results)));
            }
            None => announce(ui, self.say(Word::NothingFound)),
        }
    }

    /// Whether something else was typed since this was asked last.
    fn is_new_list(&self, ui: &mut Ui) -> bool {
        let id = Id::new("what was typed");
        let is_new = ui.ctx.try_get::<String>(id).as_ref() != Some(&self.search);
        ui.ctx.set(id, self.search.clone());
        is_new
    }

    /// The place of one thing in the list. A favorite can also be dragged from there.
    fn entry_spot(
        &mut self,
        ui: &mut Ui,
        entry: &Entry,
        index: usize,
        place: Rect,
        can_drag: bool,
    ) -> Response {
        let r = match entry {
            Entry::App(app) if can_drag => drag_spot(ui, ("start", &app.id), place),
            Entry::App(app) => spot(ui, ("start", &app.id), place, false),
            _ => spot(ui, ("other", index), place, false),
        };
        named(ui, &r, &self.name_of_entry(entry));
        if let (true, Entry::App(app), Some(at)) = (can_drag, entry, r.pointer) {
            if r.pressed {
                self.menu.held = Some(Held::new(app.id.clone(), at));
            } else if let Some(held) = self.menu.held.as_mut().filter(|held| held.id == app.id) {
                held.follow(at);
            }
        }
        r
    }

    /// The parts of the menu, one below the other in `column`.
    fn show_shelves(&mut self, ui: &mut Ui, column: Rect, shelves: &[(Icon, Shelf)]) {
        let (area, color, tint) = (ui.area(), ui.surface.text(), self.tint());
        let is_marked = self.search.trim().is_empty();
        // They stand closer on a low screen, such as above the keyboard on it.
        let step = (column.height() / shelves.len() as f32).min(40.0);
        for (index, (icon, shelf)) in shelves.iter().copied().enumerate() {
            let top = column.min.y + step * index as f32;
            let place = self.turn(area, rect(column.min.x, top, column.width(), step - 2.0));
            let r = spot(ui, ("shelf", index), place, false);
            is_a(ui, &r, Role::Tab, |node| node.selected(is_marked && self.shelf == shelf));
            if self.menu.on_shelves && self.shelf == shelf {
                told::is_at(ui, r.id);
            }
            if is_marked && self.shelf == shelf {
                ui.painter().fill(place, 10.0, tint);
                if self.menu.on_shelves {
                    let accent = ui.ctx.theme.accent;
                    ui.painter().stroke(place, 10.0, 2.0, accent);
                }
            }
            let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, place.height()));
            ui.painter().icon(sign.center(), 18.0, icon, color);
            let text = rect(place.min.x + 40.0, place.min.y, column.width() - 48.0, place.height());
            let text = self.turn(place, text);
            let name = self.say(shelf.name());
            self.label(ui, text, name, TextStyle::new(13.5).max_lines(1), color);
            if r.clicked {
                self.shelf = shelf;
                self.search.clear();
                (self.menu.marked, self.menu.is_chosen, self.menu.on_shelves) = (0, false, false);
                ui.ctx.request_repaint();
            }
        }
    }

    /// The ways to end the session, with those that only some computers have.
    fn ends(&self) -> Vec<(Icon, Word, Out)> {
        let ways = self.energy.ways;
        let all = [
            (true, icons::LOCK, Word::Lock, Out::Run(&["plumora-lock"])),
            (true, icons::SIGN_OUT, Word::LogOut, Out::End(End::LogOut)),
            (true, icons::MOON, Word::Sleep, Out::Run(&["systemctl", "suspend"])),
            (ways.hibernate, icons::SNOWFLAKE, Word::Hibernate, Out::Run(&["systemctl", "hibernate"])),
            (
                ways.later,
                icons::BED,
                Word::SleepThenHibernate,
                Out::Run(&["systemctl", "suspend-then-hibernate"]),
            ),
            (true, icons::REFRESH, Word::Restart, Out::End(End::Restart)),
            (true, icons::POWER, Word::ShutDown, Out::End(End::ShutDown)),
        ];
        all.into_iter().filter(|way| way.0).map(|(_, icon, word, way)| (icon, word, way)).collect()
    }

    fn foot_lines(&self) -> f32 {
        if self.ends().len() > 5 { 2.0 } else { 1.0 }
    }

    /// Who uses the computer, and how to end.
    fn foot(&mut self, ui: &mut Ui, area: Rect) {
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        if self.ending {
            let ways = self.ends();
            let in_line = ways.len().div_ceil(self.foot_lines() as usize);
            let width = area.width() / in_line as f32;
            for (index, (icon, word, way)) in ways.into_iter().enumerate() {
                let corner = vec2(width * (index % in_line) as f32, LINE * (index / in_line) as f32);
                let place = rect(area.min.x + corner.x, area.min.y + corner.y, width - 6.0, LINE - 4.0);
                let place = self.turn(area, place);
                let r = spot(ui, ("end", index), place, false);
                let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y, 18.0, place.height()));
                ui.painter().icon(sign.center(), 18.0, icon, color);
                let text = rect(place.min.x + 36.0, place.min.y, width - 46.0, place.height());
                let style = TextStyle::new(13.0).max_lines(2);
                self.write(ui, self.turn(place, text), self.say(word), style, color);
                named(ui, &r, self.say(word));
                match way {
                    Out::Run(command) if r.clicked => {
                        self.open = None;
                        run(command);
                    }
                    // The other button of the mouse asks without hurry.
                    Out::End(end) if r.clicked || r.secondary_clicked => self.leave(end, !r.clicked),
                    _ => {}
                }
            }
            return;
        }
        let name = std::env::var("USER").unwrap_or_default();
        let face = self.turn(area, rect(area.min.x + 2.0, area.min.y + 5.0, 32.0, 32.0));
        crate::login::show_face(ui, face, [&name, &name], accent);
        let text = self.turn(area, rect(area.min.x + 46.0, area.min.y, 260.0, area.height()));
        self.write(ui, text, &name, TextStyle::new(14.0).weight(Weight::Bold), color);
        for (index, icon) in [icons::POWER, icons::GEAR].into_iter().enumerate() {
            let place = rect(area.max.x - 40.0 - 44.0 * index as f32, area.min.y + 1.0, 40.0, 40.0);
            let place = self.turn(area, place);
            let r = spot(ui, ("foot", index), place, false);
            named(ui, &r, self.say(if index == 0 { Word::ShutDown } else { Word::Settings }));
            ui.painter().icon(place.center(), 19.0, icon, color);
            if r.clicked && index == 0 {
                self.ending = true;
                self.ask_ways_out();
            } else if r.clicked {
                self.toggle(View::Settings);
            }
        }
    }
}

/// A place like `spot` from which something can also be dragged.
fn drag_spot(ui: &mut Ui, name: impl std::hash::Hash, place: Rect) -> Response {
    let id = ui.name(name);
    let r = ui.interact(id, place, Sense::Drag);
    let strength = ui.ctx.animate(id.with("light"), if r.hovered { 0.7 } else { 0.0 }, Motion::SMOOTH);
    let color = ui.surface.fill().fade(strength);
    ui.painter().fill(place, 12.0, color);
    ui.focusable(&r);
    ui.focus_ring(id, place, 12.0);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::tests::frame;
    use alovira::input::Event;

    fn shell(ids: &[&str]) -> Shell {
        let mut shell = Shell { open: Some(View::Start), language: Language::new(0), ..Default::default() };
        shell.screen = (1366, 768);
        shell.apps = ids.iter().map(|id| App::unknown(id, id, None)).collect();
        shell.menu.favorites = ids.iter().map(|id| id.to_string()).collect();
        shell
    }

    fn context() -> Context {
        Context::new(alovira::text::TextEngine::new())
    }

    fn press(shell: &mut Shell, ctx: &mut Context, keys: &[Key]) {
        for key in keys {
            frame(shell, ctx, View::Start, vec![Event::Key(*key)]);
        }
    }

    #[test]
    fn what_is_typed_before_the_first_picture_is_not_lost() {
        let (mut shell, mut ctx) = (shell(&["paint"]), context());
        let events = ["p", "a"].map(|text| Event::Text(text.to_string())).to_vec();
        frame(&mut shell, &mut ctx, View::Start, events);
        frame(&mut shell, &mut ctx, View::Start, vec![Event::Text("i".to_string())]);
        frame(&mut shell, &mut ctx, View::Start, Vec::new());
        assert_eq!(shell.search, "pai");
    }

    #[test]
    fn the_arrows_reach_the_list_and_the_shelves() {
        let (mut shell, mut ctx) = (shell(&["a", "b", "c", "d", "e"]), context());
        frame(&mut shell, &mut ctx, View::Start, Vec::new());
        // The first key only shows where the keyboard is.
        press(&mut shell, &mut ctx, &[Key::Down]);
        assert_eq!((shell.menu.marked, shell.menu.is_chosen), (0, true));
        press(&mut shell, &mut ctx, &[Key::Right, Key::Down]);
        assert_eq!(shell.menu.marked, 3);
        press(&mut shell, &mut ctx, &[Key::Left, Key::Left]);
        assert!(shell.menu.on_shelves);
        press(&mut shell, &mut ctx, &[Key::Down, Key::Right]);
        assert_eq!((shell.shelf, shell.menu.on_shelves, shell.menu.marked), (Shelf::All, false, 0));

        // From right to left they are the other way round.
        shell.language = Language::new(2);
        press(&mut shell, &mut ctx, &[Key::Left]);
        assert_eq!(shell.menu.marked, 1);
    }

    #[test]
    fn a_favorite_goes_to_another_place() {
        let mut shell = shell(&["a", "b", "c", "d"]);
        // One that is not installed now stays where it is.
        shell.menu.favorites.insert(1, "gone".to_string());
        shell.menu.favorites = shell.sorted_favorites(0, 2).unwrap();
        assert_eq!(shell.menu.favorites, ["gone", "b", "c", "a", "d"]);
        shell.menu.favorites = shell.sorted_favorites(3, 0).unwrap();
        assert_eq!(shell.menu.favorites, ["gone", "d", "b", "c", "a"]);
        assert!(shell.sorted_favorites(1, 1).is_none() && shell.sorted_favorites(1, 9).is_none());
        assert_eq!(read_favorites(Some(" a \n\nb\n".to_string())), ["a", "b"]);
        assert!(read_favorites(None).len() > 3 && read_favorites(Some(String::new())).is_empty());
    }

    #[test]
    fn a_menu_with_nothing_in_it_can_be_used() {
        let (mut shell, mut ctx) = (shell(&[]), context());
        for style in [true, false] {
            (shell.style.menu_favorites, shell.style.menu_places, shell.style.menu_recent) =
                (style, style, style);
            shell.shelf = shell.shown_shelves()[0].1;
            press(
                &mut shell,
                &mut ctx,
                &[Key::Down, Key::Up, Key::Left, Key::Right, Key::PageDown, Key::Enter],
            );
            assert!(shell.offer_by_key());
            frame(&mut shell, &mut ctx, View::Start, Vec::new());
            assert!(shell.menu.offer.is_none() && shell.open == Some(View::Start));
        }
        assert_eq!(shell.shown_shelves().len(), 1);
    }

    #[test]
    fn escape_closes_first_what_is_on_top() {
        let (mut shell, mut ctx) = (shell(&["a", "b"]), context());
        press(&mut shell, &mut ctx, &[Key::Down]);
        assert!(shell.offer_by_key());
        frame(&mut shell, &mut ctx, View::Start, Vec::new());
        while shell.worker.is_busy("offer") {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        shell.hear();
        assert!(shell.menu.offer.is_some());
        assert!(shell.step_back() && shell.menu.offer.is_none());
        assert!(!shell.step_back());
    }

    #[test]
    fn every_shelf_can_be_heard() {
        let mut shell = told::tests::desktop();
        for shelf in [Shelf::Favorites, Shelf::All, Shelf::Places, Shelf::Recent] {
            shell.shelf = shelf;
            told::tests::go_through(&mut shell, View::Start);
        }
    }

    #[test]
    fn a_window_that_took_the_place_of_another_is_found() {
        let mut shell = shell(&["foot"]);
        let window = |number: u32, title: &str| crate::shell::Window {
            number,
            title: title.to_string(),
            ..Default::default()
        };
        let titles = |shell: &mut Shell| -> Vec<String> {
            let found = shell.list(1);
            found
                .entries
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Window(_, title, _) => Some(title.clone()),
                    _ => None,
                })
                .collect()
        };
        shell.search = "letter".to_string();
        shell.windows = vec![window(1, "Letter one")];
        assert_eq!(titles(&mut shell), ["Letter one"]);
        shell.windows = vec![window(2, "Letter two")];
        assert_eq!(titles(&mut shell), ["Letter two"]);
    }
}
