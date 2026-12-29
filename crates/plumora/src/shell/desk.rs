//! The icons on the desktop: which there are and where they stand. What the hand and the keys do with them is
//! in `hand`, what happens to the files in `deeds`, and how they look in `draw`.

use super::choices::{Choice, Choices};
use super::*;
use crate::desk::{self, Cell, Item, Kind, Order, Places, Wanted};
use crate::files::Step;
use crate::system;
use std::collections::HashSet;

mod deeds;
mod draw;
mod hand;
mod menu;

pub(super) use deeds::filled;
pub use deeds::{Clip, Errand};
pub use draw::forget_pictures;
pub use hand::Over;
use hand::{Band, Held, Near};
pub(super) use menu::{FIELD, List, Naming};

/// The file with the places of the icons.
const PLACES: &str = "icons";

/// The key of what leads to the files for which there is no room.
const MORE: &str = "/more";

/// So long the desktop waits for more changes in its folder: one seldom comes alone.
const REST: Duration = Duration::from_millis(150);

/// What the icons look like now, see `Shell::icons_face`.
pub type IconsFace = (u32, Option<String>, [bool; 2], usize, u32, String);

#[derive(Default)]
pub struct Desk {
    items: Vec<Item>,
    /// The language in which they were read last, and what was wanted.
    read: Option<(usize, Wanted)>,
    /// The cells that were chosen, by the keys of the items, also of a disk that is not there now.
    cells: HashMap<String, Cell>,
    /// Those on screens of all sizes. Those of this one are in `cells`.
    all_cells: Places,
    /// Whether they may not be written down yet.
    is_new: bool,
    /// Where each item stands on this screen.
    places: Vec<Option<Cell>>,
    /// The size of the screen without the bar, once that is known.
    room: Option<Vec2>,
    /// The number of the screen on which they are.
    pub screen: u32,
    /// What stands in the last cell if there is not enough room for all.
    more: Option<Item>,
    /// Whether they lose their places as soon as they come in another order.
    is_sorted_anew: bool,
    /// What the keys are for: the last one that was chosen.
    selected: Option<String>,
    /// All that are chosen. If it is empty, only that one is.
    chosen: HashSet<String>,
    /// Where a choice with Shift begins.
    anchor: Option<String>,
    held: Option<Held>,
    band: Option<Band>,
    /// What is dragged over the icons, by us or by another program.
    pub over: Option<Over>,
    near: Option<Near>,
    /// Whether it is known only now what would happen to them.
    pub has_new_way: bool,
    /// Whether the compositor can carry files from here to other programs.
    pub can_drag: bool,
    /// Whether there are files in the clipboard.
    pub can_paste: bool,
    /// What we have put there ourselves.
    clip: Clip,
    /// What `wayland::transfer` does next.
    pub errands: Vec<Errand>,
    /// What a program says about the files that it carries over the icons, with the number of that question.
    pub answer: Option<(u32, Vec<u8>)>,
    /// What can be undone, the last one at the end.
    done: Vec<Vec<Step>>,
    /// The field for a name that was given or left, while it goes.
    pub(super) named: Option<Naming>,
    /// A new file whose name can be changed as soon as it is there.
    is_named_next: Option<PathBuf>,
    /// Where the menu of the free desktop was opened.
    asked_at: Option<Vec2>,
    /// The documents that can be made as a copy.
    templates: Vec<PathBuf>,
    /// The names of the screens on which the icons could be.
    pub screens: Vec<String>,
    /// Whether the icons of Xfce need white letters there or dark ones. Without it they know it themselves.
    old_ink: Option<bool>,
    /// Whether the keyboard is here.
    pub has_keyboard: bool,
    was_used: bool,
    /// Changes whenever the icons do, or their places.
    turn: u32,
    /// The files of which small pictures were wanted already.
    wished: HashSet<(PathBuf, i64)>,
}

impl Shell {
    /// Whether Plumora shows them, and not Xfce or nobody.
    pub fn has_icons(&self) -> bool {
        self.login.is_none() && self.style.icons > 0 && !self.has_old_icons()
    }

    /// On another system the icons of Xfce belong to Xfce, and paint over our wallpaper.
    pub fn has_old_icons(&self) -> bool {
        self.whole && self.style.old_icons
    }

    /// Before Plumora had icons of its own, those of Xfce had a size that the person has chosen.
    pub(super) fn take_old_size(&self) {
        let is_known = kept("style").is_some_and(|text| text.lines().any(|line| line.starts_with("icons=")));
        if self.whole && !is_known {
            self.worker.ask("old icons", system::old_icons, |shell, way| {
                shell.style.icons = way;
                shell.style.keep();
            });
        }
    }

    /// Starts the icons of Xfce, tells them how large they are, or ends them.
    pub(super) fn tell_old_icons(&mut self) {
        if !self.whole {
            return;
        }
        if self.style.old_icons {
            system::set_old_icons(self.style.icons);
            run(&["/usr/libexec/undora-xfce-icons"]);
            look::tell_old_icons(self.desk.old_ink);
        } else {
            look::tell_old_icons(None);
            run(&["pkill", "-x", "xfdesktop"]);
        }
    }

    /// Which ink the icons of Xfce need on the wallpaper below them. Ours can be read on each.
    pub fn know_ground(&mut self, old_ink: Option<bool>) {
        self.desk.old_ink = old_ink;
        if self.has_old_icons() {
            look::tell_old_icons(old_ink);
        }
    }

    /// What the person wants to see there.
    fn wanted_icons(&self) -> Wanted {
        let style = &self.style;
        Wanted {
            home: style.icon_home,
            trash: style.icon_trash,
            computer: style.icon_computer,
            network: style.icon_network,
            order: [Order::Name, Order::Kind, Order::Size, Order::Date][style.icon_order.min(3)],
            disks: if style.icon_drives { self.drives_here().to_vec() } else { Vec::new() },
        }
    }

    /// Reads what is on the desktop, if that has not been done in this language or something else is wanted.
    pub fn follow_desk(&mut self) {
        let now = (self.language.index, self.wanted_icons());
        if self.desk.read.as_ref() != Some(&now) {
            // Whoever wants another order wants to see it.
            self.desk.is_sorted_anew |=
                self.desk.read.as_ref().is_some_and(|(_, was)| was.order != now.1.order);
            self.read_icons();
        }
    }

    /// Nobody sees them now, or hears when they change.
    pub fn forget_icons(&mut self) {
        let own = &mut self.desk;
        own.read = None;
        (own.has_keyboard, own.held, own.band, own.over) = (false, None, None, None);
    }

    pub fn read_icons(&mut self) {
        let wanted = self.wanted_icons();
        let is_first = self.desk.read.replace((self.language.index, wanted.clone())).is_none();
        let language = self.language.clone();
        let teller = self.worker.teller();
        let again: desk::Again = std::sync::Arc::new(move || _ = teller.tell(Shell::read_icons));
        let read = move || {
            std::thread::sleep(if is_first { Duration::ZERO } else { REST });
            desk::read(&language.keys(), &wanted, &again)
        };
        self.worker.ask("icons", read, Self::take_icons);
    }

    fn take_icons(&mut self, mut items: Vec<Item>) {
        let own = &mut self.desk;
        own.more = items.pop_if(|item| matches!(item.kind, Kind::More(_))).or(own.more.take());
        if own.items.is_empty() && own.cells.is_empty() {
            own.all_cells = Places::read(&kept(PLACES).unwrap_or_default());
            if let Some(room) = own.room {
                own.cells = own.all_cells.of(size_of_room(room)).clone();
            }
        } else {
            desk::follow_name(&mut own.cells, &own.items, &items);
        }
        if std::mem::take(&mut own.is_sorted_anew) {
            own.cells.clear();
        }
        // A disk that comes back stands where it was. So does everything if the folder cannot be read now.
        let keys: HashSet<&str> = items.iter().map(|item| item.key.as_str()).collect();
        if items.iter().any(Item::is_file) {
            let is_there = |key: &String| key.contains('/') || keys.contains(key.as_str());
            own.cells.retain(|key, _| is_there(key));
            own.all_cells.each().for_each(|cells| cells.retain(|key, _| is_there(key)));
        }
        let files: HashSet<(&Path, i64)> =
            items.iter().map(|item| (item.path.as_path(), item.time)).collect();
        own.wished.retain(|(path, time)| files.contains(&(path.as_path(), *time)));
        own.selected.take_if(|key| !keys.contains(key.as_str()));
        own.anchor.take_if(|key| !keys.contains(key.as_str()));
        own.chosen.retain(|key| keys.contains(key.as_str()));
        own.items = items;
        self.place_icons();
        self.name_new_icon();
        self.wish_for_pictures();
    }

    /// Has small pictures made of what has none yet, a few at a time.
    fn wish_for_pictures(&mut self) {
        const MOST: usize = 24;
        if self.worker.is_busy("small pictures") {
            return;
        }
        let own = &mut self.desk;
        let shown = own.items.iter().zip(&own.places).filter(|(_, place)| place.is_some());
        let new = shown.filter_map(|(item, _)| Some((item.path.clone(), item.wish.clone()?, item.time)));
        let new = new.filter(|(path, _, time)| own.wished.insert((path.clone(), *time))).take(MOST);
        let new: Vec<_> = new.map(|(path, wish, _)| (path, wish)).collect();
        if !new.is_empty() {
            // Also if there are none now, the next ones can still get theirs.
            self.worker.ask("small pictures", move || desk::make_small(&new), |shell, _| shell.read_icons());
        }
    }

    // ---- Their places

    /// The screen has so much room for them.
    pub fn give_icons_room(&mut self, width: u32, height: u32) {
        let room = Some(vec2(width as f32, height as f32));
        // The keyboard on the screen covers some of them for a while.
        if self.board.is_none() && self.desk.room != room {
            let own = &mut self.desk;
            if let Some(before) = own.room {
                *own.all_cells.of(size_of_room(before)) = own.cells.clone();
                own.cells = own.all_cells.of((width, height)).clone();
            } else if own.cells.is_empty() {
                own.cells = own.all_cells.of((width, height)).clone();
            }
            own.room = room;
            self.place_icons();
        }
    }

    pub(super) fn icons_room(&self) -> Vec2 {
        self.desk.room.unwrap_or_else(|| self.room())
    }

    fn picture_size(&self) -> f32 {
        system::ICONS[self.style.icons.clamp(1, system::ICONS.len()) - 1] as f32
    }

    /// How much room an icon has with its name.
    fn cell_size(&self) -> Vec2 {
        vec2((self.picture_size() + 48.0).max(96.0), self.picture_size() + 52.0)
    }

    /// How many of them stand side by side, and one below the other.
    fn grid(&self) -> Cell {
        let (room, cell) = (self.icons_room() - Vec2::splat(2.0 * MARGIN), self.cell_size());
        ((room.x / cell.x).max(1.0) as u32, (room.y / cell.y).max(1.0) as u32)
    }

    /// Where a cell is in the room, from the side where the language starts.
    fn cell_place(&self, (column, row): Cell) -> Rect {
        let cell = self.cell_size();
        let place = rect(MARGIN + cell.x * column as f32, MARGIN + cell.y * row as f32, cell.x, cell.y);
        self.turn(Rect::from_min_size(Vec2::ZERO, self.icons_room()), place)
    }

    fn cell_at(&self, at: Vec2) -> Cell {
        let (cell, (columns, rows)) = (self.cell_size(), self.grid());
        let left = if self.language.starts_right() { self.icons_room().x - at.x } else { at.x };
        let index = |at: f32, size: f32, count: u32| (((at - MARGIN) / size).max(0.0) as u32).min(count - 1);
        (index(left, cell.x, columns), index(at.y, cell.y, rows))
    }

    pub(super) fn place_icons(&mut self) {
        if self.desk.room.is_none() {
            return;
        }
        let (grid, is_sorted) = (self.grid(), self.style.icons_sorted);
        let [covered, mut by_hand] = self.covered_cells(self.desk.screen, grid, |cell| self.cell_place(cell));
        by_hand.extend(&covered);
        // One whose cell is covered comes back when there is room again.
        let mut had = if is_sorted { HashMap::new() } else { self.desk.cells.clone() };
        had.retain(|_, cell| !covered.contains(cell));
        let own = &mut self.desk;
        own.items.retain(|item| item.key != MORE);
        let keys: Vec<&str> = own.items.iter().map(|item| item.key.as_str()).collect();
        let (places, more) = desk::arrange_all(&keys, &had, grid, &by_hand);
        own.places = places;
        own.turn += 1;
        // What is new stays where it came. What stands elsewhere only because this screen is too small
        // goes back on a larger one.
        for (item, place) in own.items.iter().zip(&own.places) {
            if let Some(cell) = place.filter(|_| !is_sorted) {
                own.cells.entry(item.key.clone()).or_insert(cell);
            }
        }
        if let (Some(cell), Some(item)) = (more, &own.more) {
            let rest = own.places.iter().filter(|place| place.is_none()).count();
            own.items.push(Item { kind: Kind::More(rest), ..item.clone() });
            own.places.push(Some(cell));
        }
        own.is_new = true;
    }

    /// Where they stand: the corner and the size of each.
    pub(super) fn icon_places(&self) -> Vec<crate::things::Taken> {
        let places = self.desk.places.iter().flatten().map(|cell| self.cell_place(*cell));
        let places = places.map(|place| ((place.min.x, place.min.y), (place.width(), place.height())));
        if self.here == self.desk.screen { places.collect() } else { Vec::new() }
    }

    /// Writes down where they stand, if that has changed.
    pub fn keep_icons(&mut self) {
        if std::mem::take(&mut self.desk.is_new)
            && let Some(room) = self.desk.room
        {
            *self.desk.all_cells.of(size_of_room(room)) = self.desk.cells.clone();
            let text = self.desk.all_cells.write();
            if kept(PLACES).as_deref() != Some(&text) {
                kept::keep(PLACES, &text);
            }
        }
    }

    /// Lets them move up where there is nothing between them.
    fn line_up_icons(&mut self) {
        let own = &mut self.desk;
        let mut all: Vec<(Cell, String)> = own
            .items
            .iter()
            .zip(&own.places)
            .filter_map(|(item, cell)| Some(((*cell)?, item.key.clone())))
            .collect();
        all.sort();
        own.cells.clear();
        let rows = self.grid().1;
        let cells = (0..).map(|index| (index / rows, index % rows));
        self.desk.cells = all.into_iter().map(|(_, key)| key).filter(|key| key != MORE).zip(cells).collect();
        self.place_icons();
    }

    /// Whether the icons need the whole screen for what is done with them.
    fn is_icon_moved(&self) -> bool {
        let own = &self.desk;
        let is_band = own.band.as_ref().is_some_and(|band| band.moves);
        own.held.as_ref().is_some_and(|held| held.moves) || is_band
    }

    /// So wide is the view with them: the rest of the desktop needs no memory. An icon that is moved can go
    /// everywhere.
    pub(super) fn icons_width(&self) -> u32 {
        let room = self.icons_room().x;
        if self.is_icon_moved() {
            return room as u32;
        }
        let columns = self.desk.places.iter().flatten().map(|(column, _)| column + 1).max().unwrap_or(1);
        let width = 2.0 * MARGIN + self.cell_size().x * columns as f32;
        // They may open before the size of the screen is known, and a surface must have a width.
        if room > 0.0 { width.min(room) as u32 } else { width as u32 }
    }

    // ---- Which are chosen

    /// Once neither the keyboard nor what an icon offers is here, no icon is chosen any more.
    pub fn follow_selection(&mut self) {
        self.follow_naming();
        let is_used = self.desk.has_keyboard || self.open == Some(View::Choices) || self.desk.over.is_some();
        if std::mem::replace(&mut self.desk.was_used, is_used) && !is_used {
            self.leave_icon();
        }
    }

    /// All that they look like now, beside what the pointer does.
    pub fn icons_face(&self) -> IconsFace {
        let style = &self.style;
        let look = [self.dark, self.still];
        let (turn, selected) = (self.desk.turn, self.desk.selected.clone());
        (turn, selected, look, style.icons, style.accent, style.font.clone())
    }

    pub fn leave_icon(&mut self) {
        let own = &mut self.desk;
        if !own.chosen.is_empty() {
            own.turn += 1;
        }
        (own.selected, own.anchor) = (None, None);
        own.chosen.clear();
    }

    fn choose_only(&mut self, key: &str) {
        let own = &mut self.desk;
        own.chosen = HashSet::from([key.to_string()]);
        (own.selected, own.anchor) = (Some(key.to_string()), Some(key.to_string()));
        own.turn += 1;
    }

    fn choose_all(&mut self) {
        let own = &mut self.desk;
        own.chosen = own.items.iter().filter(|item| item.key != MORE).map(|item| item.key.clone()).collect();
        own.selected = own.selected.take().or_else(|| own.items.first().map(|item| item.key.clone()));
        own.turn += 1;
    }

    fn is_chosen(&self, key: &str) -> bool {
        self.desk.chosen.contains(key)
            || self.desk.selected.as_deref() == Some(key) && self.desk.chosen.is_empty()
    }

    fn selected(&self) -> Option<&Item> {
        let key = self.desk.selected.as_ref()?;
        self.desk.items.iter().find(|item| item.key == *key)
    }

    /// Everything that is chosen, in the order in which it stands there.
    fn chosen(&self) -> Vec<Item> {
        self.desk.items.iter().filter(|item| self.is_chosen(&item.key)).cloned().collect()
    }

    /// The files among them.
    fn chosen_files(&self) -> Vec<PathBuf> {
        self.chosen().into_iter().filter(Item::is_file).map(|item| item.path).collect()
    }

    pub(super) fn name_of_item(&self, item: &Item) -> String {
        let word = match item.kind {
            Kind::Home => Word::HomeFolder,
            Kind::Trash => Word::Trash,
            Kind::Computer => Word::Computer,
            Kind::Network => Word::Network,
            Kind::More(count) => return self.say(Word::MoreIcons).replace("{}", &count.to_string()),
            _ => match (&item.name, &item.disk) {
                (None, Some(disk)) => return self.name_of_drive(disk),
                (name, _) => return name.clone().unwrap_or_default(),
            },
        };
        self.say(word).to_string()
    }

    /// The middle of the picture of an item, for choices that a key has opened.
    fn middle_of_item(&self, key: &str) -> Vec2 {
        let index = self.desk.items.iter().position(|item| item.key == key);
        let cell = index.and_then(|index| *self.desk.places.get(index)?);
        cell.map_or(Vec2::splat(MARGIN), |cell| self.cell_place(cell).center())
    }
}

fn size_of_room(room: Vec2) -> Cell {
    (room.x as u32, room.y as u32)
}

#[cfg(test)]
mod tests {
    use super::draw::{SHADOW, SHADOWS, two_lines};
    use super::*;
    use crate::files::Way;
    use crate::shell::told::tests::names_in;
    use alovira::context::Viewport;
    use alovira::input::{Event, Key, Modifiers};

    fn item(key: &str, kind: Kind) -> Item {
        let name = key.trim_start_matches('/').to_string();
        let path = Path::new("/nowhere").join(&name);
        Item::new(key.to_string(), Some(name), path, kind)
    }

    /// Two columns of three: the home folder, the trash, and files.
    fn desktop(files: &[&str]) -> Shell {
        let mut shell = Shell { language: Language::new(0), screen: (260, 420), ..Default::default() };
        shell.desk.items = vec![item("/home", Kind::Home), item("/trash", Kind::Trash)];
        shell.desk.items.extend(files.iter().map(|name| item(name, Kind::File)));
        shell.give_icons_room(260, 420);
        assert_eq!(shell.grid(), (2, 3));
        shell
    }

    fn cell_of(shell: &Shell, key: &str) -> Option<Cell> {
        shell.desk.places[shell.desk.items.iter().position(|item| item.key == key).unwrap()]
    }

    /// Shows them once for each event.
    fn use_them(shell: &mut Shell, ctx: &mut Context, events: &[Event]) {
        let screen = vec2(260.0, 420.0);
        for (index, event) in events.iter().enumerate() {
            // Slowly, so that no two clicks are one.
            ctx.run(Viewport::new(screen, 1.0), index as f64, [event.clone()], |ctx| {
                Ui::root(ctx, |ui| shell.show_icons(ui));
            });
        }
    }

    #[test]
    fn an_icon_takes_a_free_cell_or_changes_with_another() {
        let mut shell = desktop(&["a", "b"]);
        assert_eq!((cell_of(&shell, "a"), cell_of(&shell, "b")), (Some((0, 2)), Some((1, 0))));
        let middle = |shell: &Shell, cell| shell.cell_place(cell).center();
        let at = middle(&shell, (1, 2));
        shell.drop_icon("a", at);
        assert_eq!(cell_of(&shell, "a"), Some((1, 2)));
        let at = middle(&shell, (1, 0));
        shell.drop_icon("a", at);
        assert_eq!((cell_of(&shell, "a"), cell_of(&shell, "b")), (Some((1, 0)), Some((1, 2))));
        // Far outside is the nearest cell.
        shell.drop_icon("/home", vec2(9000.0, 9000.0));
        assert_eq!((cell_of(&shell, "/home"), cell_of(&shell, "b")), (Some((1, 2)), Some((0, 0))));
        // The home folder does not go into the trash: they change their places.
        let at = middle(&shell, (0, 1));
        shell.drop_icon("/home", at);
        assert_eq!(cell_of(&shell, "/trash"), Some((1, 2)));
    }

    #[test]
    fn a_smaller_screen_forgets_no_place() {
        let mut shell = desktop(&["a"]);
        let at = shell.cell_place((1, 2)).center();
        shell.drop_icon("a", at);
        shell.give_icons_room(140, 420);
        assert_eq!(cell_of(&shell, "a"), Some((0, 2)));
        shell.give_icons_room(260, 420);
        assert_eq!(cell_of(&shell, "a"), Some((1, 2)));
        // There is no room for all of them, and also not for one.
        shell.give_icons_room(20, 20);
        assert_eq!((shell.grid(), cell_of(&shell, "a")), ((1, 1), None));
    }

    #[test]
    fn what_goes_is_forgotten_but_not_a_disk() {
        let mut shell = desktop(&["a", "b"]);
        let mut items = shell.desk.items.clone();
        items.push(item("/drive/media/me/stick", Kind::Drive));
        shell.take_icons(items.clone());
        assert_eq!(cell_of(&shell, "/drive/media/me/stick"), Some((1, 1)));
        items.retain(|item| item.is_file() && item.key != "b" || item.key == "/home");
        shell.desk.selected = Some("b".to_string());
        shell.take_icons(items);
        assert!(shell.desk.cells.contains_key("/drive/media/me/stick"));
        assert!(shell.desk.cells.contains_key("a") && !shell.desk.cells.contains_key("b"));
        assert_eq!(shell.desk.selected, None);
    }

    #[test]
    fn a_hand_moves_an_icon_only_when_it_means_to() {
        let mut shell = desktop(&["a"]);
        let mut ctx = Context::default();
        let (from, to) = (shell.cell_place((0, 2)).center(), shell.cell_place((1, 1)).center());
        let near = from + Vec2::splat(3.0);
        let down = [Event::PointerMoved(from), Event::PointerMoved(from), Event::PointerDown];
        use_them(&mut shell, &mut ctx, &down);
        assert_eq!(shell.desk.selected.as_deref(), Some("a"));
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(near)]);
        assert!(shell.desk.held.as_ref().is_some_and(|held| !held.moves));
        assert!(shell.icons_width() < 260);
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(to)]);
        // It needs the whole screen then.
        assert!(shell.desk.held.as_ref().is_some_and(|held| held.moves));
        assert_eq!(shell.icons_width(), 260);
        use_them(&mut shell, &mut ctx, &[Event::PointerUp]);
        assert_eq!(cell_of(&shell, "a"), Some((1, 1)));
        assert!(shell.desk.held.is_none());

        // A click beside them chooses none, and one with the other button offers something.
        let beside = shell.cell_place((1, 2)).center();
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(beside), Event::PointerDown, Event::PointerUp]);
        assert_eq!(shell.desk.selected, None);
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(to), Event::SecondaryClick]);
        assert_eq!(shell.open, Some(View::Choices));
        assert!(matches!(&shell.choices, Some(Choices::Item { item, .. }) if item.key == "a"));
    }

    #[test]
    fn the_hand_does_not_wait_for_a_disk() {
        let mut shell = desktop(&[]);
        let mut folder = item("a", Kind::Folder);
        folder.path = std::env::temp_dir();
        shell.desk.items.push(folder.clone());
        shell.place_icons();
        let at = shell.cell_place(cell_of(&shell, "a").unwrap()).center();
        shell.carry(Some(Over { at, files: vec![folder.path], keys: Vec::new() }));
        // Nobody has looked yet, and a disk in the network can take long to answer.
        assert_eq!(shell.way_of_drop(), Way::Copy);
        while !shell.hear() {
            std::thread::yield_now();
        }
        assert!(std::mem::take(&mut shell.desk.has_new_way));
        assert_eq!(shell.way_of_drop(), Way::Move);
        // At another time another disk can be there.
        shell.carry(None);
        assert_eq!(shell.way_of_drop(), Way::Copy);
    }

    #[test]
    fn the_keys_go_from_one_to_the_next() {
        let mut shell = desktop(&["alpha", "beta", "able"]);
        let mut ctx = Context::default();
        let mut after = |shell: &mut Shell, event: Event| {
            use_them(shell, &mut ctx, &[event]);
            shell.desk.selected.clone().unwrap_or_default()
        };
        assert_eq!(after(&mut shell, Event::Key(Key::Down)), "/home");
        assert_eq!(after(&mut shell, Event::Key(Key::Down)), "/trash");
        assert_eq!(after(&mut shell, Event::Key(Key::Right)), "able");
        assert_eq!(after(&mut shell, Event::Key(Key::Right)), "able");
        assert_eq!(after(&mut shell, Event::Key(Key::Up)), "beta");
        assert_eq!(after(&mut shell, Event::Text("a".to_string())), "able");
        assert_eq!(after(&mut shell, Event::Text("a".to_string())), "alpha");
        // The name that is shown counts.
        assert_eq!(after(&mut shell, Event::Text("H".to_string())), "/home");
        assert_eq!(after(&mut shell, Event::Text("x".to_string())), "/home");
    }

    #[test]
    fn a_choice_ends_with_the_keyboard() {
        let mut shell = desktop(&["a"]);
        shell.desk.selected = Some("a".to_string());
        shell.desk.has_keyboard = true;
        shell.follow_selection();
        shell.offer_icon();
        shell.desk.has_keyboard = false;
        shell.follow_selection();
        assert_eq!(shell.desk.selected.as_deref(), Some("a"));
        shell.open = None;
        shell.follow_selection();
        assert_eq!(shell.desk.selected, None);
    }

    #[test]
    fn the_icons_have_a_width_before_the_screen_is_known() {
        // A compositor ends a program that asks for a surface without a width.
        let shell = Shell::default();
        assert_eq!(shell.screen, (0, 0));
        assert!(shell.size(View::Icons).0 >= 96, "{:?}", shell.size(View::Icons));
    }

    #[test]
    fn a_name_can_be_read_on_every_color_of_a_wallpaper() {
        // Beside a letter at least three copies of the near shadow lie on each other.
        let solid = 1.0 - (1.0 - SHADOWS[1].1).powi(3);
        for ground in [0x000000, 0x2A1E66, 0x6A57D5, 0xC23FB5, 0xFF8A5C, 0xFFC77A, 0xFFFFFF].map(Color::hex) {
            let contrast = Color::WHITE.contrast(ground.lerp(SHADOW, solid));
            assert!(contrast >= 7.0, "{contrast} on {ground:?}");
        }
    }

    #[test]
    fn a_long_name_has_two_lines() {
        let mut ctx = Context::default();
        let mut lines = Vec::new();
        for name in ["short", "a name that goes on and on", "Unbreakablelettersofalongname.tar.gz", ""] {
            ctx.run(Viewport::new(vec2(100.0, 100.0), 1.0), 0.0, [], |ctx| {
                Ui::root(ctx, |ui| lines = two_lines(ui, name, 80.0));
            });
            assert!((1..=2).contains(&lines.len()), "{lines:?}");
            // Nothing is lost but the space between them.
            assert_eq!(lines.concat().replace(' ', ""), name.replace(' ', ""));
        }
    }

    fn with(modifiers: &str) -> Event {
        let (shift, ctrl) = (modifiers.contains("shift"), modifiers.contains("ctrl"));
        Event::Modifiers(Modifiers { shift, ctrl, command: ctrl, ..Modifiers::default() })
    }

    fn all_chosen(shell: &Shell) -> Vec<String> {
        shell.chosen().into_iter().map(|item| item.key).collect()
    }

    #[test]
    fn several_are_chosen_with_ctrl_shift_and_a_frame() {
        let mut shell = desktop(&["a", "b", "c"]);
        let mut ctx = Context::default();
        let place = |shell: &Shell, cell| shell.cell_place(cell).center();
        let mut click = |shell: &mut Shell, keys: &str, cell: Cell| {
            let at = Event::PointerMoved(place(shell, cell));
            let events = [with(keys), at.clone(), at, Event::PointerDown, Event::PointerUp, with("")];
            use_them(shell, &mut ctx, &events);
            all_chosen(shell)
        };
        assert_eq!(click(&mut shell, "", (0, 2)), ["a"]);
        assert_eq!(click(&mut shell, "ctrl", (1, 1)), ["a", "c"]);
        assert_eq!(click(&mut shell, "ctrl", (0, 2)), ["c"]);
        // From the last one that was clicked without Shift up to this one, as they stand there.
        assert_eq!(click(&mut shell, "shift", (0, 1)), ["/trash", "a"]);
        assert_eq!(click(&mut shell, "shift", (1, 1)), ["a", "b", "c"]);
        assert_eq!(click(&mut shell, "shift", (1, 0)), ["a", "b"]);
        // A click on one of them leaves only that one.
        assert_eq!(click(&mut shell, "", (0, 2)), ["a"]);
        // Beside them nothing is lost with Ctrl.
        assert_eq!(click(&mut shell, "ctrl", (1, 2)), ["a"]);
        assert!(click(&mut shell, "", (1, 2)).is_empty());

        let (from, to) = (place(&shell, (1, 2)), place(&shell, (1, 0)));
        let events = [Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(to)];
        use_them(&mut shell, &mut ctx, &events);
        assert_eq!((all_chosen(&shell), shell.icons_width()), (vec!["b".to_string(), "c".to_string()], 260));
        // One is enough if the frame becomes smaller again.
        let back = place(&shell, (1, 1));
        use_them(&mut shell, &mut ctx, &[Event::PointerMoved(back), Event::PointerUp]);
        assert_eq!(all_chosen(&shell), ["c"]);
        assert!(shell.desk.band.is_none());
        let everything = [with("ctrl"), Event::Key(Key::Char('a')), with("shift"), Event::Key(Key::Home)];
        use_them(&mut shell, &mut ctx, &everything[..2]);
        assert_eq!(all_chosen(&shell).len(), 5);
        use_them(&mut shell, &mut ctx, &everything[2..]);
        assert_eq!(all_chosen(&shell), ["/home", "/trash", "a", "b", "c"]);
    }

    #[test]
    fn all_that_are_chosen_move_together() {
        let mut shell = desktop(&["a", "b"]);
        let keys = ["/home".to_string(), "/trash".to_string()];
        shell.desk.chosen = keys.iter().cloned().collect();
        let to = shell.cell_place((1, 1)).center();
        shell.drop_icons(&keys, "/home", to, None);
        assert_eq!((cell_of(&shell, "/home"), cell_of(&shell, "/trash")), (Some((1, 1)), Some((1, 2))));
        assert_eq!((cell_of(&shell, "a"), cell_of(&shell, "b")), (Some((0, 2)), Some((1, 0))));
        // At the edge they come as near as there is room, and none is above another.
        let to = shell.cell_place((1, 2)).center();
        shell.drop_icons(&keys, "/home", to, None);
        let cells: HashSet<Cell> = shell.desk.places.iter().flatten().copied().collect();
        assert_eq!(cells.len(), 4);
    }

    #[test]
    fn they_begin_where_the_language_does() {
        let mut shell = desktop(&["a"]);
        let left = shell.cell_place((0, 0));
        let arabic = crate::words::LANGUAGES.iter().position(|(code, _)| code.starts_with("ar")).unwrap();
        shell.language = Language::new(arabic);
        let right = shell.cell_place((0, 0));
        assert_eq!((right.max.x, right.min.y), (260.0 - left.min.x, left.min.y));
        for cell in [(0, 0), (1, 0), (0, 2), (1, 2)] {
            assert_eq!(shell.cell_at(shell.cell_place(cell).center()), cell);
        }
        // The view is narrower than the room, and stands at its right side.
        let at = vec2(259.0, 5.0);
        assert_eq!(shell.in_room(vec2(119.0, 5.0), 120), at);
        assert_eq!(shell.of_paper(at, 120), vec2(119.0, 5.0));
        // The left arrow goes on there.
        let mut ctx = Context::default();
        let keys = [Key::Down, Key::Left].map(Event::Key);
        use_them(&mut shell, &mut ctx, &keys);
        assert_eq!(shell.desk.selected.as_deref(), Some("/home"));
    }

    #[test]
    fn what_finds_no_room_is_told() {
        let mut shell = desktop(&[]);
        let mut items = shell.desk.items.clone();
        items.extend(["a", "b", "c", "d", "e"].map(|name| item(name, Kind::File)));
        items.push(item(MORE, Kind::More(0)));
        shell.take_icons(items);
        let last = shell.desk.items.last().unwrap();
        assert_eq!((last.key.as_str(), &last.kind), (MORE, &Kind::More(2)));
        assert_eq!(cell_of(&shell, MORE), Some((1, 2)));
        assert_eq!(shell.name_of_item(last), "2 more");
        shell.choose_all();
        assert!(!all_chosen(&shell).contains(&MORE.to_string()));
        // It goes as soon as there is room.
        shell.give_icons_room(400, 420);
        assert!(shell.desk.items.iter().all(|item| item.key != MORE));
        assert!(shell.desk.places.iter().all(Option::is_some));
    }

    #[test]
    fn a_name_is_looked_at_before_it_is_given() {
        let mut shell = desktop(&["a.txt", "b.txt"]);
        shell.choose_only("a.txt");
        shell.rename_icon();
        assert_eq!(shell.open, Some(View::Choices));
        let mut answer = |new: &str| {
            let Some(Choices::Name(naming)) = &mut shell.choices else { panic!("there is no field") };
            naming.type_in(new);
            shell.new_name().map(|new| new.map(|(item, name)| (item.key, name)))
        };
        assert_eq!(answer("a.txt"), Ok(None));
        assert_eq!(answer("c.txt"), Ok(Some(("a.txt".to_string(), "c.txt".to_string()))));
        assert_eq!([answer(" "), answer("a/b"), answer("..")], [const { Err(Word::BadName) }; 3]);
        assert_eq!(answer("b.txt"), Err(Word::IsThere));
        let mut ctx = Context::default();
        let before = names_in(&mut shell, &mut ctx, View::Choices, false);
        // Escape leaves the old one.
        shell.leave_naming();
        assert!(shell.choices.is_none());
        // The field is there as long as its window.
        shell.open = None;
        assert_eq!(names_in(&mut shell, &mut ctx, View::Choices, true), before);
    }

    #[test]
    fn the_desktop_offers_what_can_be_done() {
        let mut shell = desktop(&["a", "b"]);
        let words = |shell: &Shell, list| -> Vec<Word> {
            shell.lines_of_desk(list).into_iter().map(|(_, word, _)| word).collect()
        };
        assert!(!words(&shell, List::All).contains(&Word::Undo));
        shell.desk.done.push(Vec::new());
        assert!(words(&shell, List::All).contains(&Word::Undo));
        assert_eq!(words(&shell, List::Documents), [Word::EmptyDocument]);
        assert!(shell.is_on(Choice::Sort(0)) && !shell.is_on(Choice::Sort(1)));
        // With several there is nothing that is only for one.
        shell.choose_all();
        let item = shell.desk.items[2].clone();
        let lines: Vec<Word> = shell.lines_of_item(&item).into_iter().map(|(_, word, _)| word).collect();
        assert_eq!(lines, [Word::OpenIt, Word::Cut, Word::Copy, Word::ToTrash]);
        assert_eq!(shell.name_of_items(&item), "a and more: 3");
        shell.choose_only("a");
        let lines: Vec<Word> = shell.lines_of_item(&item).into_iter().map(|(_, word, _)| word).collect();
        let after = [Word::Cut, Word::Copy, Word::Rename, Word::ToTrash, Word::Properties];
        assert_eq!((lines.len(), &lines[2..]), (7, &after[..]));
    }

    #[test]
    fn the_icons_can_be_heard() {
        let mut shell = desktop(&["a", "b"]);
        shell.choose_only("a");
        let parts = told::tests::go_through(&mut shell, View::Icons);
        let marked = told::focus_of(&parts, None, View::Icons);
        assert_eq!(parts.iter().find(|part| Some(part.node.id) == marked).unwrap().node.name, "a");
    }
}
