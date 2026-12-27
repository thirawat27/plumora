//! The things on the desktop: how they look, and what a hand does with them. What each one is stands in
//! `crate::things`, and `wayland/things.rs` puts them on the screens.

mod meter;
mod options;
mod photo;

use super::extras::{Popup, forget_images, image_of, tidy_images};
use super::*;
use crate::things::{self, CLOCK, Kind, Place, Thing};
use meter::Meter;
pub(super) use options::Open;
use photo::Photo;
use std::time::Instant;

/// The file with all of them.
const KEPT: &str = "things";
/// What is moved is a second picture of the thing, with this in its number.
pub const GHOST: u32 = 1 << 31;
/// A hand that moves less than this only clicks.
const REACH: f32 = 6.0;
const CORNERS: f32 = 18.0;
/// So long after the last letter a note is written.
const REST: Duration = Duration::from_millis(800);
/// The longest note, in letters.
const LONGEST: usize = 20_000;

/// See `Shell::thing_face`.
pub type ThingFace = (Option<Thing>, [bool; 3], String, u32, String);

#[derive(Default)]
pub struct Things {
    all: Vec<Thing>,
    /// The screen of each one, and the size of each screen without its bar.
    pub screens: HashMap<u32, u32>,
    pub rooms: HashMap<u32, Vec2>,
    pub names: HashMap<u32, String>,
    held: Option<Held>,
    /// Changes whenever one comes, goes or stands elsewhere.
    pub turn: u32,
    notes: HashMap<u32, Note>,
    photos: HashMap<u32, Photo>,
    meter: Meter,
    /// The one that has the keyboard.
    pub has_keyboard: Option<u32>,
    /// Whether the players tell when they play something else.
    hears_players: bool,
    /// What the page of the settings shows in the place of the list, and what is searched there.
    pub(super) page: Option<Open>,
    filter: String,
    /// The name of the clock whose page is open.
    named: (u32, String),
}

struct Held {
    id: u32,
    /// Where the hand has taken it. The large clock is on the others too.
    screen: u32,
    from: Vec2,
    by: Vec2,
    moves: bool,
}

struct Note {
    text: String,
    /// When it is written into its file, if it has changed.
    due: Option<Instant>,
}

/// On a screen with fewer cells than that each one counts.
const FEW: usize = 24;

/// Those that were there the last time.
pub fn kept_things() -> Things {
    let all = things::read(&kept(KEPT).unwrap_or_default());
    Things { all, ..Things::default() }
}

/// Whether nobody has to click on it while it stays where it is.
fn is_passive(kind: &Kind) -> bool {
    matches!(kind, Kind::Large | Kind::Clock { .. } | Kind::Month | Kind::Resources)
}

impl Shell {
    pub fn thing(&self, id: u32) -> Option<&Thing> {
        self.things.all.iter().find(|thing| thing.id == id & !GHOST)
    }

    pub(super) fn large_clock(&self) -> Thing {
        let mut clock = self.thing(CLOCK).cloned().unwrap_or_else(things::usual_clock);
        // Where nobody has put it anywhere, it stands on the side where the icons do not begin. What the hand
        // puts somewhere stands in line, and never just there.
        if clock.place == things::usual_clock().place {
            clock.place.right = !self.language.starts_right();
        }
        clock
    }

    /// Its size on the screen, with the room for its shadow.
    pub fn thing_size(&self, id: u32) -> (u32, u32) {
        let thing = if id & !GHOST == CLOCK { Some(self.large_clock()) } else { self.thing(id).cloned() };
        let (width, height) = thing.map_or((100.0, 100.0), |thing| thing.kind.size(thing.size));
        ((width + 2.0 * MARGIN) as u32, (height + 2.0 * MARGIN) as u32)
    }

    fn room_of(&self, screen: u32) -> Vec2 {
        let usual = || vec2(self.screen.0 as f32, self.screen.1 as f32 - BAR_ZONE);
        self.things.rooms.get(&screen).copied().unwrap_or_else(usual)
    }

    fn screen_of(&self, id: u32) -> u32 {
        // The large clock is on every screen.
        if id & !GHOST == CLOCK {
            self.here
        } else {
            *self.things.screens.get(&(id & !GHOST)).unwrap_or(&self.here)
        }
    }

    /// Its corner in the room of its screen. A ghost is where the hand is.
    pub fn thing_corner(&self, id: u32, screen: u32) -> Vec2 {
        let place = if id & !GHOST == CLOCK {
            Some(self.large_clock().place)
        } else {
            self.thing(id).map(|one| one.place)
        };
        let (width, height) = self.thing_size(id);
        let size = (width as f32, height as f32);
        let room = self.room_of(screen);
        let (left, top) = place.unwrap_or_default().corner(size, (room.x, room.y));
        let by = self.things.held.as_ref().filter(|_| id & GHOST != 0).map_or(Vec2::ZERO, |held| held.by);
        vec2(
            (left + by.x).clamp(0.0, (room.x - size.0).max(0.0)),
            (top + by.y).clamp(0.0, (room.y - size.1).max(0.0)),
        )
    }

    /// The same from the edge of the screen, where the wallpaper begins.
    pub(super) fn thing_on_screen(&self, id: u32) -> Vec2 {
        let above = if self.style.bar_above && !self.style.bar_hides { BAR_ZONE } else { 0.0 };
        self.thing_corner(id, self.screen_of(id)) + vec2(0.0, above)
    }

    /// The one that is moved now, and its ghost's screen.
    pub fn moved_thing(&self) -> Option<(u32, u32)> {
        let held = self.things.held.as_ref().filter(|held| held.moves)?;
        Some((held.id, held.screen))
    }

    /// The edges from which it is measured, the right one and the lower one, and how far it is from them.
    pub fn thing_edges(&self, id: u32, screen: u32) -> ((bool, bool), (i32, i32)) {
        let place =
            if id == CLOCK { Some(self.large_clock().place) } else { self.thing(id).map(|one| one.place) };
        let corner = self.thing_corner(id, screen);
        if id & GHOST != 0 {
            return ((false, false), (corner.x as i32, corner.y as i32));
        }
        let place = place.unwrap_or_default();
        let (size, room) = (self.thing_size(id), self.room_of(screen));
        let across = if place.right { room.x - corner.x - size.0 as f32 } else { corner.x };
        let down = if place.bottom { room.y - corner.y - size.1 as f32 } else { corner.y };
        ((place.right, place.bottom), (across.max(0.0) as i32, down.max(0.0) as i32))
    }

    /// Where the large clock is on a wallpaper of this size, in points, if the person has moved or changed it.
    pub fn moved_clock(&self, screen: u32, size: (u32, u32), scale: u32) -> Option<Rect> {
        let (clock, usual) = (self.large_clock(), things::usual_clock());
        if (clock.place, clock.size) == (usual.place, usual.size) {
            return None;
        }
        let (wide, high) = ((size.0 / scale) as f32, (size.1 / scale) as f32);
        let (own, place) = (self.thing_size(CLOCK), clock.place);
        let own = (own.0 as f32, own.1 as f32);
        // At the start the room is not known yet.
        let above = if self.style.bar_above { BAR_ZONE } else { 0.0 };
        let room = self.things.rooms.get(&screen).copied().unwrap_or(vec2(wide, high - BAR_ZONE));
        let (left, top) = place.corner(own, (room.x, room.y));
        // The letters are only at one side of it.
        let part = own.0 * 0.7;
        let left = if place.right { left + own.0 - part } else { left };
        Some(rect(left, top + above, part, own.1))
    }

    /// The screens that there are with their names, and the first of them.
    pub fn give_rooms(&mut self, rooms: HashMap<u32, Vec2>, names: HashMap<u32, String>, first: Option<u32>) {
        let own = &mut self.things;
        // One whose screen is away stands on the first one, until that comes back.
        let mut screens = HashMap::new();
        for thing in own.all.iter().filter(|thing| thing.id != CLOCK) {
            let known = rooms.keys().find(|screen| names.get(screen) == Some(&thing.screen)).copied();
            if let Some(screen) = known.or(first) {
                screens.insert(thing.id, screen);
            }
        }
        let is_new = own.rooms != rooms
            || own.screens != screens
            || first.is_some_and(|first| first != self.desk.screen);
        (own.rooms, own.names, own.screens) = (rooms, names, screens);
        self.desk.screen = first.unwrap_or(self.desk.screen);
        if is_new {
            self.place_icons();
        }
    }

    /// Whether clicks go to what is below it.
    pub fn is_thing_let_through(&self, id: u32) -> bool {
        let thing = if id == CLOCK { Some(self.large_clock()) } else { self.thing(id).cloned() };
        id & GHOST != 0 || thing.is_none_or(|thing| thing.locked && is_passive(&thing.kind))
    }

    /// Whether something can be typed into it.
    pub fn takes_thing_keys(&self, id: u32) -> bool {
        matches!(self.thing(id).map(|thing| &thing.kind), Some(Kind::Note(_) | Kind::Extension(_)))
            && id & GHOST == 0
    }

    /// All that one looks like now, beside what the pointer does.
    pub fn thing_face(&self, id: u32) -> ThingFace {
        let thing = self.thing(id).cloned();
        let style = &self.style;
        let look = [self.dark, style.half_days, self.contrast];
        let mut turn = 0;
        let own = match thing.as_ref().map(|thing| &thing.kind) {
            Some(Kind::Media) => self.media_face(),
            Some(Kind::Extension(id)) => {
                turn = self.extras.turn;
                self.is_extra_on(id).to_string()
            }
            Some(Kind::Photo(_)) => {
                turn = self.things.photos.get(&(id & !GHOST)).map_or(0, |photo| photo.turn);
                String::new()
            }
            Some(Kind::Note(_)) => {
                self.things.notes.get(&(id & !GHOST)).map_or(String::new(), |note| note.text.clone())
            }
            Some(Kind::Launcher(id)) => self.app_name(id),
            Some(Kind::Clock { .. }) => format!("{} {}", Now::read().number(), Now::read().minutes),
            Some(Kind::Month) => Now::read().number().to_string(),
            _ => String::new(),
        };
        let look_of = format!(
            "{} {} {} {} {} {}",
            self.language.locale(),
            style.font,
            style.accent,
            style.solid,
            style.frosted,
            self.turn_of_frost
        );
        (thing, look, own, turn, look_of)
    }

    /// When it has to be drawn again, if nothing happens before.
    pub fn thing_rest(&self, id: u32) -> Option<Duration> {
        let now = Now::read();
        match &self.thing(id)?.kind {
            Kind::Large | Kind::Clock { .. } => Some(now.rest()),
            // Until midnight, and a second more.
            Kind::Month => Some(now.rest() + Duration::from_secs(u64::from(1439 - now.minutes) * 60 + 1)),
            Kind::Resources => Some(meter::PAUSE),
            Kind::Photo(_) => {
                let due = self.things.photos.get(&(id & !GHOST))?.next?;
                Some(due.saturating_duration_since(Instant::now()))
            }
            _ => None,
        }
    }

    // ---- How they come, change and go

    fn keep_things(&mut self) {
        self.things.turn += 1;
        let text = things::write(&self.things.all);
        self.worker.tell("keep things", move || keep(KEPT, &text));
        // The icons make room.
        self.place_icons();
    }

    /// Puts something new on the screen that is used, where there is room.
    pub fn add_thing(&mut self, kind: Kind) -> Option<u32> {
        if self.things.all.len() >= things::MOST || kind == Kind::Large {
            return None;
        }
        let id = self.things.all.iter().map(|thing| thing.id).max().unwrap_or(0) + 1;
        let mut thing = Thing {
            id,
            kind,
            screen: self.things.name_of(self.here),
            place: Place::default(),
            size: 1,
            locked: false,
        };
        let size = thing.kind.size(1);
        let size = (size.0 + 2.0 * MARGIN, size.1 + 2.0 * MARGIN);
        let room = self.room_of(self.here);
        let mut others: Vec<((f32, f32), (f32, f32))> = self.icon_places();
        for other in &self.things.all {
            let is_here = other.id != CLOCK && self.things.screens.get(&other.id) == Some(&self.here);
            if is_here || other.id == CLOCK && self.style.clock {
                let (corner, size) = (self.thing_corner(other.id, self.here), self.thing_size(other.id));
                others.push(((corner.x, corner.y), (size.0 as f32, size.1 as f32)));
            }
        }
        thing.place = things::free_place(size, (room.x, room.y), &others);
        self.things.screens.insert(id, self.here);
        self.things.all.push(thing);
        self.keep_things();
        Some(id)
    }

    /// Something with this name, for the command and for the tools: `clock Asia/Tokyo`, `photo /a/b.png`.
    pub fn add_thing_by_name(&mut self, kind: &str, what: &str) {
        if let Some(kind) = kind_by_name(kind, what) {
            self.add_thing(kind);
        }
    }

    pub fn remove_thing(&mut self, id: u32) {
        if id == CLOCK {
            self.style.clock = false;
            return self.later(settings::Act::DeskClock);
        }
        let Some(index) = self.things.all.iter().position(|thing| thing.id == id) else { return };
        self.keep_note(id);
        self.things.all.remove(index);
        self.things.notes.remove(&id);
        self.things.photos.remove(&id);
        self.things.page.take_if(|page| *page == Open::One(id));
        self.keep_things();
    }

    /// An extension was removed, and with it goes what it has shown.
    pub(super) fn forget_things_of(&mut self, extension: &str) {
        let before = self.things.all.len();
        self.things.all.retain(|thing| !matches!(&thing.kind, Kind::Extension(id) if id == extension));
        if self.things.all.len() != before {
            self.keep_things();
        }
    }

    pub(super) fn change_thing(&mut self, id: u32, change: impl FnOnce(&mut Thing)) {
        if id == CLOCK && self.thing(CLOCK).is_none() {
            self.things.all.insert(0, things::usual_clock());
        }
        let Some(thing) = self.things.all.iter_mut().find(|thing| thing.id == id) else { return };
        change(thing);
        self.keep_things();
        if id == CLOCK {
            // The wallpaper can be bright at the new place.
            self.turn_of_paper += 1;
        }
    }

    pub fn set_photo(&mut self, id: u32, path: &str) {
        let path = PathBuf::from(path);
        if path.is_absolute() && !path.to_string_lossy().contains(char::is_control) {
            self.things.photos.remove(&id);
            self.change_thing(id, |thing| {
                if let Kind::Photo(old) = &mut thing.kind {
                    *old = path;
                }
            });
        }
    }

    /// The next screen, for whoever has more than one.
    pub(super) fn put_on_next_screen(&mut self, id: u32) {
        let mut all: Vec<u32> = self.things.rooms.keys().copied().collect();
        all.sort_unstable();
        let now = all.iter().position(|screen| *screen == self.screen_of(id)).unwrap_or(0);
        let Some(next) = all.get((now + 1) % all.len().max(1)).copied() else { return };
        let name = self.things.name_of(next);
        self.change_thing(id, |thing| thing.screen = name);
    }

    /// The cells that things cover. The icons take others, and come back when there is room again. The second
    /// ones are below the large clock while clicks go through it: there the person may put something.
    pub(super) fn covered_cells(
        &self,
        screen: u32,
        grid: (u32, u32),
        cell: impl Fn((u32, u32)) -> Rect,
    ) -> [Vec<(u32, u32)>; 2] {
        let on_it = |thing: &&Thing| match thing.id {
            CLOCK => self.style.clock,
            id => self.things.screens.get(&id) == Some(&screen),
        };
        let place = |thing: &Thing| {
            let (corner, size) = (self.thing_corner(thing.id, screen), self.thing_size(thing.id));
            // The room for the shadow covers nothing.
            rect(corner.x, corner.y, size.0 as f32, size.1 as f32).shrink(MARGIN + 4.0)
        };
        let below = |places: &[Rect]| -> Vec<(u32, u32)> {
            let all = (0..grid.0).flat_map(|column| (0..grid.1).map(move |row| (column, row)));
            all.filter(|at| places.iter().any(|place| place.intersects(cell(*at)))).collect()
        };
        let things: Vec<Rect> =
            self.things.all.iter().filter(|thing| thing.id != CLOCK).filter(on_it).map(place).collect();
        let clock = self.large_clock();
        let mut letters = place(&clock);
        // The view is wider than what is written there.
        let empty = letters.width() * 0.35;
        if clock.place.right {
            letters.min.x += empty
        } else {
            letters.max.x -= empty
        }
        let mut by_hand = if self.style.clock { below(&[letters]) } else { Vec::new() };
        let mut covered = below(&things);
        if !self.is_thing_let_through(CLOCK) {
            covered.append(&mut by_hand);
        }
        // Where hardly anything would be left for the icons, they stay below. On a very small screen each cell
        // counts.
        let all = (grid.0 * grid.1) as usize;
        if covered.len() + 4 > all {
            covered.clear();
        }
        if all < FEW {
            by_hand.clear();
        }
        [covered, by_hand]
    }

    // ---- How they look

    pub(super) fn show_thing(&mut self, ui: &mut Ui, id: u32) {
        let Some(thing) = self.thing(id).cloned() else {
            // The ghost of a large clock that nobody has moved before.
            if id == GHOST {
                self.large_letters(ui)
            }
            return;
        };
        if thing.kind == Kind::Large {
            return self.large_letters(ui);
        }
        let screen = ui.ctx.screen();
        let place = screen.shrink(MARGIN);
        // It is behind this one that the wallpaper shines through, and that can have another size.
        let room = self.room_of(self.screen_of(id));
        let before = std::mem::replace(&mut self.screen, (room.x as u32, (room.y + BAR_ZONE) as u32));
        let glass = self.glass(View::Thing(id), screen.size());
        self.screen = before;
        let padding = match thing.kind {
            Kind::Photo(_) => 0.0,
            Kind::Launcher(_) => 6.0,
            Kind::Note(_) => 8.0,
            _ => 14.0,
        };
        let is_moved = self.things.held.as_ref().is_some_and(|held| held.moves && held.id == id);
        ui.faded(if is_moved { 0.35 } else { 1.0 }, |ui| {
            Panel::new("thing", place).corners(CORNERS).padding(padding).show(ui, |ui| {
                if let Some(glass) = &glass {
                    glass.paint(ui, place, CORNERS);
                }
                let area = ui.area();
                if id & GHOST == 0 {
                    self.hold_thing(ui, id, place, thing.locked);
                }
                // A larger one has larger letters.
                let usual = thing.kind.size(1).0;
                let scale = if matches!(thing.kind, Kind::Note(_) | Kind::Photo(_) | Kind::Extension(_)) {
                    1.0
                } else {
                    place.width() / usual
                };
                let inner = rect(0.0, 0.0, area.width() / scale, area.height() / scale);
                let move_there = Transform::scale(scale).around((0.0, 0.0)).shifted(area.min - Vec2::ZERO);
                if scale == 1.0 {
                    self.draw_thing(ui, area, id, &thing);
                } else {
                    ui.transformed(move_there, |ui| self.draw_thing(ui, inner, id, &thing));
                }
                if id & GHOST == 0 && !thing.locked {
                    self.offer_thing(ui, id, place);
                }
            });
        });
        tidy_images(ui);
    }

    /// Below all that is drawn on it: whoever does not hit a button moves the whole.
    pub(super) fn hold_thing(&mut self, ui: &mut Ui, id: u32, place: Rect, locked: bool) {
        let name = ui.name(("hold", id));
        let r = ui.interact(name, place, Sense::Drag);
        let at = r.pointer.unwrap_or(place.center());
        if r.secondary_clicked {
            self.things.held = None;
            return self.open_popup(Popup::Thing(id), self.thing_corner(id, self.here) + at);
        }
        if locked {
            return;
        }
        if r.pressed {
            self.things.held = Some(Held { id, screen: self.here, from: at, by: Vec2::ZERO, moves: false });
        }
        let is_canceled = ui.ctx.input.canceled;
        let Some(held) = self.things.held.as_mut().filter(|held| (held.id, held.screen) == (id, self.here))
        else {
            return;
        };
        if r.held {
            let by = at - held.from;
            held.moves |= by.length() > REACH;
            if held.moves {
                ui.ctx.set_cursor(Cursor::Grab);
                held.by = by;
            }
            return;
        }
        let was_moved = held.moves && r.released && !is_canceled;
        if was_moved {
            self.drop_thing(id);
        }
        self.things.held = None;
        ui.ctx.request_repaint();
    }

    fn drop_thing(&mut self, id: u32) {
        let screen = self.screen_of(id);
        let (corner, size) = (self.thing_corner(id | GHOST, screen), self.thing_size(id));
        let room = self.room_of(screen);
        let place = Place::of((corner.x, corner.y), (size.0 as f32, size.1 as f32), (room.x, room.y));
        // It stays on the screen on which it was seen, also if another one was away.
        let name = self.things.name_of(screen);
        self.change_thing(id, |thing| {
            thing.place = place;
            if id != CLOCK {
                thing.screen = name;
            }
        });
    }

    /// The dots at the corner, while the pointer is over it.
    fn offer_thing(&mut self, ui: &mut Ui, id: u32, place: Rect) {
        if !ui.ctx.input.pointer.is_some_and(|at| place.contains(at)) || self.moved_thing().is_some() {
            return;
        }
        let button = rect(place.max.x - 34.0, place.min.y + 6.0, 28.0, 28.0);
        let button = self.turn(place, button);
        let ground = ui.surface.strong_fill();
        ui.painter().fill(button, 9.0, ground);
        let r = spot(ui, "offer", button, false);
        let color = ui.surface.text();
        ui.painter().icon(button.center(), 16.0, icons::MORE, color);
        let name = self.say(Word::More).to_string();
        named(ui, &r, &name);
        if r.clicked {
            self.open_popup(Popup::Thing(id), self.thing_corner(id, self.here) + button.center());
        }
    }

    fn draw_thing(&mut self, ui: &mut Ui, area: Rect, id: u32, thing: &Thing) {
        match &thing.kind {
            Kind::Large => {}
            Kind::Clock { zone, name, hands } => self.draw_clock(ui, area, (zone, name), *hands),
            Kind::Photo(path) => self.draw_photo(ui, area, id, path),
            Kind::Note(name) => self.draw_note(ui, area, id, name),
            Kind::Launcher(app) => self.draw_launcher(ui, area, app),
            Kind::Month => {
                let now = Now::read();
                let bold = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
                let color = ui.surface.text();
                let title = rect(area.min.x + 6.0, area.min.y, area.width() - 12.0, 28.0);
                let month = self.language.month(now.year, now.month);
                self.write(ui, title, &month, bold, color);
                told::passage_of(ui, "month", area, &format!("{} {month}", now.day));
                self.days(ui, area, 0);
            }
            Kind::Media => self.draw_media(ui, area),
            Kind::Resources => self.draw_resources(ui, area),
            Kind::Extension(extension) => self.draw_extension(ui, area, extension),
        }
    }

    fn draw_clock(&self, ui: &mut Ui, area: Rect, (zone, name): (&str, &str), hands: bool) {
        let here = Now::read();
        let now = match crate::system::offset_of(zone).filter(|_| !zone.is_empty()) {
            Some(offset) => Now::in_zone(offset),
            None => Now::read(),
        };
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let bold = |size: f32| TextStyle::new(size).weight(Weight::Bold).max_lines(1);
        let mut date = now.date(&self.style.date, &self.language);
        if width_of(ui, &date, &bold(13.5), 600.0) > area.width() {
            date = now.date(crate::dates::SHORT, &self.language);
        }
        // The day only matters where it is another one, or where the clock has no name.
        let of_zone = things::name_of_zone(zone);
        let name = if name.is_empty() { &of_zone } else { name };
        let is_other_day = now.number() != here.number();
        let (first, second) = match (name.is_empty(), is_other_day) {
            (true, _) => (date.as_str(), String::new()),
            (false, true) => (name, self.language.day(now.weekday()).to_string()),
            (false, false) => (name, String::new()),
        };
        let first = if second.is_empty() { first.to_string() } else { format!("{first} · {second}") };
        let time = now.time(self.style.half_days);
        told::passage_of(ui, "time", area, &format!("{first} {time}"));
        if !hands {
            let time = rect(area.min.x, area.min.y, area.width(), 46.0);
            label(ui, time, &now.time(self.style.half_days), bold(38.0), color, 0.5);
            let line = rect(area.min.x, area.min.y + 48.0, area.width(), 24.0);
            return label(ui, line, &first, TextStyle::new(13.5).max_lines(1), quiet, 0.5);
        }
        let radius = area.width().min(area.height() - 28.0) / 2.0;
        let middle = vec2(area.center().x, area.min.y + radius);
        let ground = ui.surface.fill();
        ui.painter().fill(
            Rect::from_center_size(middle, Vec2::splat(radius * 2.0)),
            Corners::Capsule,
            ground,
        );
        let point = |part: f32, far: f32| {
            let (up, right) = (part * std::f32::consts::TAU).sin_cos();
            middle + vec2(up, -right) * far
        };
        for hour in 0..12 {
            let part = hour as f32 / 12.0;
            let is_quarter = hour % 3 == 0;
            let (length, width) = if is_quarter { (9.0, 2.5) } else { (5.0, 1.5) };
            let color = if is_quarter { color } else { quiet };
            ui.painter().line(point(part, radius - 5.0 - length), point(part, radius - 5.0), width, color);
        }
        let hour = now.minutes as f32 / 720.0;
        let minute = (now.minutes % 60) as f32 / 60.0;
        ui.painter().line(middle, point(hour, radius * 0.5), 4.5, color);
        ui.painter().line(middle, point(minute, radius * 0.76), 3.0, accent);
        ui.painter().fill(Rect::from_center_size(middle, Vec2::splat(9.0)), Corners::Capsule, accent);
        let line = rect(area.min.x, area.max.y - 24.0, area.width(), 24.0);
        label(ui, line, &first, bold(13.5), color, 0.5);
    }

    fn draw_launcher(&mut self, ui: &mut Ui, area: Rect, id: &str) {
        let app = self.apps.iter().find(|app| app.id == id).cloned();
        let name = app.as_ref().map_or(id, |app| &app.name).to_string();
        let r = spot(ui, "launch", area, false);
        let icon = rect(area.center().x - 24.0, area.min.y + 8.0, 48.0, 48.0);
        match &app {
            Some(app) => show_icon(ui, icon, app),
            None => show_drawing(ui, icon, "question"),
        }
        let color = ui.surface.text();
        let line = rect(area.min.x + 2.0, icon.max.y + 6.0, area.width() - 4.0, 22.0);
        label(ui, line, &name, TextStyle::new(12.5).max_lines(1), color, 0.5);
        named(ui, &r, &name);
        if let Some(app) = app.filter(|_| r.clicked) {
            self.begin(&app);
        }
    }

    fn draw_media(&mut self, ui: &mut Ui, area: Rect) {
        self.hear_players();
        let top = area.center().y - (media::CARD / 2.0 + media::SPACE);
        if self.has_player() {
            let wide = rect(area.min.x - 6.0, area.min.y, area.width() + 12.0, area.height());
            return self.show_media(ui, wide, top);
        }
        let sign = self.turn(area, rect(area.min.x + 4.0, area.center().y - 18.0, 36.0, 36.0));
        show_drawing(ui, sign, "media");
        let quiet = ui.surface.secondary();
        let line = self.turn(area, rect(area.min.x + 54.0, area.min.y, area.width() - 58.0, area.height()));
        self.label(ui, line, self.say(Word::Music), TextStyle::new(14.0).max_lines(1), quiet);
        told::passage_of(ui, "music", area, self.say(Word::Music));
    }

    /// The players tell it themselves, so nobody has to ask again and again.
    fn hear_players(&mut self) {
        if std::mem::replace(&mut self.things.hears_players, true) {
            return;
        }
        self.ask_players();
        let teller = self.worker.teller();
        std::thread::spawn(move || {
            if let Err(error) = media::hear_changes(&|| teller.tell(Shell::ask_players)) {
                eprintln!("the players: {error}");
            }
        });
    }

    fn draw_extension(&mut self, ui: &mut Ui, area: Rect, id: &str) {
        let board = self.extras.shown.get(id).and_then(|shown| shown.desktop.clone());
        if let Some(board) = board.filter(|_| self.is_extra_on(id)) {
            self.extra_head(ui, rect(area.min.x, area.min.y, area.width(), 34.0), id, &board.title);
            let area = Rect::from_min_max(vec2(area.min.x, area.min.y + 40.0), area.max);
            self.show_extra_rows(ui, area, id, "desktop", &board.rows);
            return;
        }
        let name = self.extra(id).map_or(id, |manifest| &manifest.name).to_string();
        let sign = Rect::from_center_size(vec2(area.center().x, area.center().y - 22.0), Vec2::splat(44.0));
        self.show_face(ui, id, sign);
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let line = rect(area.min.x, sign.max.y + 6.0, area.width(), 22.0);
        label(ui, line, &name, TextStyle::new(13.5).max_lines(1), color, 0.5);
        let state = if self.is_extra_on(id) { self.why_ended(id) } else { self.say(Word::Off).to_string() };
        let line = rect(area.min.x, sign.max.y + 28.0, area.width(), 20.0);
        label(ui, line, &state, TextStyle::new(12.0).max_lines(1), quiet, 0.5);
        told::passage_of(ui, "extension", area, &format!("{name} {state}"));
    }

    // ---- Notes

    fn draw_note(&mut self, ui: &mut Ui, area: Rect, id: u32, name: &str) {
        let is_ghost = id & GHOST != 0;
        let id = id & !GHOST;
        self.read_note(id, name);
        let hint = self.say(Word::WriteHere);
        let label = self.say(Word::Note);
        let Some(note) = self.things.notes.get_mut(&id) else { return };
        // A strip above the text, by which the note can be held.
        let area = Rect::from_min_max(vec2(area.min.x, area.min.y + 26.0), area.max);
        let strip = rect(area.center().x - 18.0, area.min.y - 16.0, 36.0, 4.0);
        let quiet = ui.surface.secondary().fade(0.5);
        ui.painter().fill(strip, 2.0, quiet);
        let before = note.text.len();
        let mut copy = is_ghost.then(|| note.text.clone());
        let text = copy.as_mut().unwrap_or(&mut note.text);
        let mut changed = false;
        ui.at(Id::new(("note", id)), area, |ui| {
            ui.surface.glass = true;
            let rows = ((area.height() - 16.0) / 20.0).max(2.0) as usize;
            let field =
                TextField::new(hint, text).name(label).rows(rows).width(area.width()).max_length(LONGEST);
            changed = ui.add(field).changed;
        });
        if !is_ghost && (changed || note.text.len() != before) {
            note.due = Some(Instant::now() + REST);
        }
    }

    fn read_note(&mut self, id: u32, name: &str) {
        if self.things.notes.contains_key(&id) {
            return;
        }
        let file = things::notes().map(|folder| folder.join(format!("{name}.txt")));
        let Some(file) = file.filter(|file| std::fs::symlink_metadata(file).is_ok()) else {
            self.things.notes.insert(id, Note { text: String::new(), due: None });
            return;
        };
        let is_small = file.metadata().is_ok_and(|about| about.is_file() && about.len() < 1 << 20);
        let text = is_small.then(|| std::fs::read_to_string(&file).ok()).flatten();
        if text.is_none() {
            // Somebody else has put something there that is no note. It stays as it is, and this one gets a
            // file of its own.
            eprintln!("{}: this is no text, and is left alone", file.display());
            self.change_thing(id, |thing| thing.kind = new_note());
        }
        self.things.notes.insert(id, Note { text: text.unwrap_or_default(), due: None });
    }

    /// Writes the notes whose hand rests, or this one at once.
    fn keep_note(&mut self, id: u32) {
        let Some(Kind::Note(name)) = self.thing(id).map(|thing| thing.kind.clone()) else { return };
        let Some(note) = self.things.notes.get_mut(&id) else { return };
        if note.due.take().is_none() {
            return;
        }
        let text = if note.text.is_empty() { String::new() } else { format!("{}\n", note.text.trim_end()) };
        self.worker.tell(&format!("note {id}"), move || {
            let Some(folder) = things::notes() else { return };
            let file = folder.join(format!("{name}.txt"));
            let written = private_folder(&folder)
                .and_then(|()| undora_shared::files::write_whole(&file, text.as_bytes()));
            if let Err(error) = written {
                eprintln!("{}: {error}", file.display());
            }
        });
    }

    /// What has to be done by now: notes that rest. `all` is for the end of the keyboard.
    pub fn follow_notes(&mut self, all: bool) {
        let now = Instant::now();
        let is_due = |note: &Note| note.due.is_some_and(|due| all || due <= now);
        let due: Vec<u32> =
            self.things.notes.iter().filter(|(_, note)| is_due(note)).map(|(id, _)| *id).collect();
        due.into_iter().for_each(|id| self.keep_note(id));
    }

    pub fn notes_due(&self) -> Option<Instant> {
        self.things.notes.values().filter_map(|note| note.due).min()
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Only the person reads what is in it.
fn private_folder(folder: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)
}

/// A note gets the name of the moment in which it came.
fn new_note() -> Kind {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    Kind::Note(format!("note-{seconds}"))
}

pub fn kind_by_name(kind: &str, what: &str) -> Option<Kind> {
    Some(match kind {
        "clock" if what.is_empty() || things::is_zone(what) => {
            Kind::Clock { zone: what.to_string(), name: String::new(), hands: true }
        }
        "photo" if Path::new(what).is_absolute() => Kind::Photo(PathBuf::from(what)),
        "note" if what.is_empty() => new_note(),
        "launcher" if !what.is_empty() => Kind::Launcher(what.to_string()),
        "month" if what.is_empty() => Kind::Month,
        "media" if what.is_empty() => Kind::Media,
        "resources" if what.is_empty() => Kind::Resources,
        "extension" if crate::extensions::manifest::is_id(what) => Kind::Extension(what.to_string()),
        _ => return None,
    })
}

impl Things {
    /// The name of a screen.
    fn name_of(&self, screen: u32) -> String {
        self.names.get(&screen).cloned().unwrap_or_default()
    }
}

/// Takes the pictures out of the interface, which draws something else next.
pub fn forget_thing(ctx: &mut Context) {
    forget_images(ctx);
}

#[cfg(test)]
mod tests;
