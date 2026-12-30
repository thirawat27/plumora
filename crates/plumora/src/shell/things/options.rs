//! What can be changed about a thing: in the menu at the thing itself, and on the page of the settings.

use super::*;
use crate::shell::column::{Column, ROW, Sign};
use alovira::access::Role;

/// What the page shows in the place of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Open {
    One(u32),
    /// The zones for this clock.
    Zones(u32),
    /// The programs of which one goes to the desktop.
    Apps,
}

const LINE: f32 = 40.0;
/// So many kinds stand side by side.
const BESIDE: usize = 4;

/// The picture and the name of a kind.
fn about(kind: &Kind) -> (&'static str, Word) {
    match kind {
        Kind::Large => ("clock", Word::DeskClock),
        Kind::Clock { .. } => ("clock", Word::Clock),
        Kind::Photo(_) => ("pictures", Word::PhotoFrame),
        Kind::Note(_) => ("note", Word::Note),
        Kind::Launcher(_) => ("program", Word::Launcher),
        Kind::Month => ("calendar", Word::Calendar),
        Kind::Media => ("media", Word::Music),
        Kind::Resources => ("monitor", Word::Resources),
        Kind::Extension(_) => ("extensions", Word::Extensions),
    }
}

impl Shell {
    /// How one is called, and what tells it from others of its kind.
    fn names_of_thing(&self, thing: &Thing) -> (String, String) {
        let kind = self.say(about(&thing.kind).1).to_string();
        let detail = match &thing.kind {
            Kind::Clock { zone, name, .. } if name.is_empty() => things::name_of_zone(zone),
            Kind::Clock { name, .. } => name.clone(),
            Kind::Photo(path) => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Kind::Note(_) => {
                let note = self.things.notes.get(&thing.id);
                let first = note.and_then(|note| note.text.lines().find(|line| !line.trim().is_empty()));
                first.map_or_else(String::new, |line| line.trim().chars().take(60).collect())
            }
            Kind::Launcher(app) => return (self.app_name(app), kind),
            Kind::Extension(id) => return (self.extra(id).map_or(id, |one| &one.name).to_string(), kind),
            _ => String::new(),
        };
        (kind, detail)
    }

    /// Both, for somebody who hears them.
    pub(in crate::shell) fn name_of_thing(&self, id: u32) -> String {
        let (name, detail) =
            self.thing_or_clock(id).map(|thing| self.names_of_thing(&thing)).unwrap_or_default();
        if detail.is_empty() { name } else { format!("{name}, {detail}") }
    }

    fn sizes(&self, thing: &Thing) -> Vec<(String, bool)> {
        let sizes = [Word::Small, Word::Medium, Word::Large].into_iter().enumerate();
        sizes.map(|(index, word)| (self.say(word).to_string(), index == thing.size)).collect()
    }

    fn thing_or_clock(&self, id: u32) -> Option<Thing> {
        if id == CLOCK { Some(self.large_clock()) } else { self.thing(id).cloned() }
    }

    /// The menu at the thing. Tells how high it is.
    pub(in crate::shell) fn show_thing_menu(&mut self, ui: &mut Ui, area: Rect, id: u32) -> f32 {
        let Some(thing) = self.thing_or_clock(id) else {
            self.open = None;
            return 100.0;
        };
        let (name, _) = self.names_of_thing(&thing);
        self.popup_head(ui, area, &name, None);
        let mut top = area.min.y + 40.0;
        let sizes = rect(area.min.x, top, area.width(), 34.0);
        if let Some(size) = self.one_of(ui, sizes, "size", &self.sizes(&thing)) {
            self.change_thing(id, |thing| thing.size = size);
        }
        top += 42.0;
        let mut row = || {
            top += LINE;
            rect(area.min.x, top - LINE, area.width(), LINE - 2.0)
        };
        if self.menu_switch(ui, row(), icons::LOCK, Word::Locked, thing.locked) {
            self.change_thing(id, |thing| thing.locked = !thing.locked);
        }
        if let Kind::Clock { hands, .. } = thing.kind
            && self.menu_switch(ui, row(), icons::CLOCK, Word::WithHands, hands)
        {
            self.turn_hands(id);
        }
        if self.things.rooms.len() > 1
            && id != CLOCK
            && self.menu_line(ui, row(), icons::MOVE, Word::NextScreen)
        {
            self.put_on_next_screen(id);
            self.open = None;
        }
        if self.menu_line(ui, row(), icons::GEAR, Word::More) {
            self.show_things_page(Some(Open::One(id)));
        }
        if self.menu_line(ui, row(), icons::TRASH, Word::Remove) {
            self.open = None;
            self.remove_thing(id);
        }
        top - area.min.y
    }

    fn menu_line(&self, ui: &mut Ui, place: Rect, icon: Icon, word: Word) -> bool {
        let r = spot(ui, ("menu", word as usize), place, false);
        let color = ui.surface.text();
        self.line(ui, place, icon, self.say(word), color);
        is_a(ui, &r, Role::MenuItem, |node| node);
        r.clicked
    }

    fn menu_switch(&self, ui: &mut Ui, place: Rect, icon: Icon, word: Word, on: bool) -> bool {
        let r = spot(ui, ("menu", word as usize), place, false);
        let color = ui.surface.text();
        self.line(
            ui,
            self.turn(place, rect(place.min.x, place.min.y, place.width() - 56.0, place.height())),
            icon,
            self.say(word),
            color,
        );
        let end = self.turn(place, rect(place.max.x - 54.0, place.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, end, on);
        is_a(ui, &r, Role::Switch, |node| node.toggled(on));
        r.clicked
    }

    fn turn_hands(&mut self, id: u32) {
        self.change_thing(id, |thing| {
            if let Kind::Clock { hands, .. } = &mut thing.kind {
                *hands = !*hands;
            }
        });
    }

    // ---- The page

    pub fn show_things_page(&mut self, open: Option<Open>) {
        self.show_settings(Page::Things);
        self.things.page = open;
        self.things.filter.clear();
    }

    /// Goes back to the list of the page. Whether it was not there already.
    pub(in crate::shell) fn leave_thing(&mut self) -> bool {
        self.things.filter.clear();
        let above = match self.things.page.take() {
            Some(Open::Zones(id)) => Some(Open::One(id)),
            Some(_) => None,
            None => return false,
        };
        self.things.page = above;
        true
    }

    pub(in crate::shell) fn name_of_open_thing(&self) -> Option<String> {
        Some(match self.things.page? {
            Open::One(id) => self.names_of_thing(&self.thing_or_clock(id)?).0,
            Open::Zones(_) => self.say(Word::TimeZone).to_string(),
            Open::Apps => self.say(Word::Launcher).to_string(),
        })
    }

    pub(in crate::shell) fn things_page(&mut self, ui: &mut Ui) {
        let area = Rect::from_min_size(ui.cursor(), vec2(ui.available_width(), 10.0));
        let mut column = Column::new(area);
        match self.things.page {
            Some(Open::One(id)) if self.thing_or_clock(id).is_some() => self.one_thing(ui, &mut column, id),
            Some(Open::Zones(id)) => self.zones_page(ui, &mut column, id),
            Some(Open::Apps) => self.apps_to_add(ui, &mut column),
            _ => self.all_things(ui, &mut column),
        }
        column.end(ui);
    }

    fn all_things(&mut self, ui: &mut Ui, column: &mut Column) {
        let quiet = ui.surface.secondary();
        column.title(self, ui, self.say(Word::Add));
        let mut kinds = vec![
            Kind::Clock { zone: String::new(), name: String::new(), hands: true },
            Kind::Photo(PathBuf::new()),
            Kind::Note(String::new()),
            Kind::Month,
            Kind::Media,
            Kind::Resources,
            Kind::Launcher(String::new()),
        ];
        for one in &self.extras.all {
            let has_one = one.manifest.as_ref().is_ok_and(|manifest| manifest.shows.desktop);
            if has_one && self.is_extra_on(&one.id) {
                kinds.push(Kind::Extension(one.id.clone()));
            }
        }
        for line in kinds.chunks(BESIDE) {
            let row = column.place(84.0);
            let width = (row.width() + 8.0) / BESIDE as f32 - 8.0;
            for (index, kind) in line.iter().enumerate() {
                let place = rect(row.min.x + (width + 8.0) * index as f32, row.min.y, width, 76.0);
                let place = self.turn(row, place);
                let (r, color) = tile(ui, ("add", format!("{kind:?}")), place, false);
                let sign = rect(place.center().x - 16.0, place.min.y + 9.0, 32.0, 32.0);
                let (drawing, word) = about(kind);
                let name = if let Kind::Extension(id) = kind {
                    self.show_face(ui, id, sign);
                    self.extra(id).map(|manifest| manifest.name.clone()).unwrap_or_default()
                } else {
                    show_drawing(ui, sign, drawing);
                    self.say(word).to_string()
                };
                let text = rect(place.min.x + 6.0, sign.max.y + 5.0, place.width() - 12.0, 24.0);
                label(ui, text, &name, TextStyle::new(12.5).max_lines(1), color, 0.5);
                named(ui, &r, &name);
                if r.clicked {
                    self.add_from_page(kind.clone());
                }
            }
        }
        let all: Vec<Thing> = self.things.all.iter().filter(|thing| thing.id != CLOCK).cloned().collect();
        column.card(ui, ROW * (all.len() + 1) as f32);
        let large = self.large_clock();
        for thing in std::iter::once(&large).chain(&all) {
            let row = column.row(ui, ROW);
            let (name, detail) = self.names_of_thing(thing);
            let app = match &thing.kind {
                Kind::Launcher(id) => self.apps.iter().find(|app| app.id == *id).cloned(),
                _ => None,
            };
            let sign = match (&thing.kind, &app) {
                (Kind::Extension(id), _) => Sign::Extension(id),
                (_, Some(app)) => Sign::App(app),
                _ => Sign::Drawing(about(&thing.kind).0),
            };
            let state = match thing.id {
                CLOCK if !self.style.clock => self.say(Word::Off),
                _ => "",
            };
            if self.way_row(ui, row, ("thing", thing.id), &sign, (&name, &detail, state)) {
                self.things.page = Some(Open::One(thing.id));
            }
        }
        column.text(self, ui, self.say(Word::ThingsNote), quiet);
    }

    fn add_from_page(&mut self, kind: Kind) {
        let kind = match kind {
            Kind::Launcher(_) => {
                self.things.page = Some(Open::Apps);
                return;
            }
            Kind::Note(_) => new_note(),
            // The folder with the pictures of the person, until they choose another.
            Kind::Photo(_) => {
                let find = || crate::extensions::run::folder_of("pictures");
                self.worker.ask("folder of pictures", find, |shell, own| {
                    let folder = own.or_else(crate::folders::home).unwrap_or_default();
                    shell.open_new_thing(Kind::Photo(folder));
                });
                return;
            }
            other => other,
        };
        self.open_new_thing(kind);
    }

    fn open_new_thing(&mut self, kind: Kind) {
        if let Some(id) = self.add_thing(kind) {
            self.things.page = Some(Open::One(id));
        }
    }

    fn one_thing(&mut self, ui: &mut Ui, column: &mut Column, id: u32) {
        let Some(thing) = self.thing_or_clock(id) else { return };
        let own = match thing.kind {
            Kind::Clock { .. } => 3,
            Kind::Photo(_) => 2,
            Kind::Large => 1,
            _ => 0,
        };
        if own > 0 {
            column.card(ui, ROW * own as f32);
        }
        match &thing.kind {
            Kind::Large => {
                let row = column.row(ui, ROW);
                let about = (self.say(Word::DeskClock), "", self.style.clock);
                if self.switch_row(ui, row, "there", &Sign::None, about) {
                    self.style.clock = !self.style.clock;
                    self.later(settings::Act::DeskClock);
                }
            }
            Kind::Clock { zone, name, hands } => self.clock_rows(ui, column, id, (zone, name, *hands)),
            Kind::Photo(_) => {
                let row = column.row(ui, ROW);
                if self.deed_row(ui, row, "picture", icons::PHOTO, self.say(Word::OwnPicture)) {
                    self.choose_photo(id, false);
                }
                let row = column.row(ui, ROW);
                if self.deed_row(ui, row, "folder", icons::FOLDER, self.say(Word::ChooseFolder)) {
                    self.choose_photo(id, true);
                }
            }
            _ => {}
        }
        let has_screens = self.things.rooms.len() > 1 && id != CLOCK;
        column.card(ui, ROW * if has_screens { 3.0 } else { 2.0 });
        let row = column.row(ui, ROW);
        if let Some(size) = self.pick_row(ui, row, "size", self.say(Word::SortSize), &self.sizes(&thing)) {
            self.change_thing(id, |thing| thing.size = size);
        }
        let row = column.row(ui, ROW);
        if self.switch_row(ui, row, "locked", &Sign::None, (self.say(Word::Locked), "", thing.locked)) {
            self.change_thing(id, |thing| thing.locked = !thing.locked);
        }
        if has_screens {
            let row = column.row(ui, ROW);
            let here = self.things.name_of(self.screen_of_thing(id));
            if self.way_row(ui, row, "screen", &Sign::None, (self.say(Word::NextScreen), "", &here)) {
                self.put_on_next_screen(id);
            }
        }
        if id != CLOCK {
            column.card(ui, ROW);
            let row = column.row(ui, ROW);
            if self.deed_row(ui, row, "remove", icons::TRASH, self.say(Word::Remove)) {
                self.things.page = None;
                self.remove_thing(id);
            }
        }
        if let (Kind::Note(name), Some(folder)) = (&thing.kind, things::notes()) {
            let quiet = ui.surface.secondary();
            // Whoever wants to keep one finds it there.
            column.text(self, ui, &folder.join(format!("{name}.txt")).to_string_lossy(), quiet);
        }
    }

    /// Where the time of a clock comes from, what it is called, and whether it has hands.
    fn clock_rows(
        &mut self,
        ui: &mut Ui,
        column: &mut Column,
        id: u32,
        (zone, name, hands): (&str, &str, bool),
    ) {
        let row = column.row(ui, ROW);
        let own = things::name_of_zone(zone);
        let now = if zone.is_empty() { self.say(Word::Automatic).to_string() } else { own.clone() };
        if self.way_row(ui, row, "zone", &Sign::None, (self.say(Word::TimeZone), "", &now)) {
            self.things.page = Some(Open::Zones(id));
        }
        if self.things.named.0 != id {
            self.things.named = (id, name.to_string());
        }
        let mut typed = std::mem::take(&mut self.things.named.1);
        let row = column.row(ui, ROW);
        if self.field_row(ui, row, ("name", id), self.say(Word::SortName), &own, &mut typed) {
            let new: String = typed.chars().filter(|letter| !letter.is_control()).take(40).collect();
            self.change_thing(id, |thing| {
                if let Kind::Clock { name, .. } = &mut thing.kind {
                    *name = new;
                }
            });
        }
        self.things.named.1 = typed;
        let row = column.row(ui, ROW);
        if self.switch_row(ui, row, "hands", &Sign::None, (self.say(Word::WithHands), "", hands)) {
            self.turn_hands(id);
        }
    }

    /// Its window would be behind this one.
    fn choose_photo(&mut self, id: u32, is_folder: bool) {
        self.open = None;
        let word = if is_folder { Word::ChooseFolder } else { Word::OwnPicture };
        let title = format!("--title={}", self.say(word));
        let words = "number=$1; shift; file=$(zenity --file-selection \"$@\") && exec plumora things photo \"$number\" \"$file\"";
        let kind = if is_folder {
            "--directory"
        } else {
            "--file-filter=PNG, JPEG, WebP, GIF | *.png *.jpg *.jpeg *.webp *.gif *.PNG *.JPG *.JPEG"
        };
        run(&["sh", "-c", words, "sh", &id.to_string(), &title, kind]);
    }

    /// What is typed above a long list. In small letters.
    fn search_row(&mut self, ui: &mut Ui, column: &mut Column) -> String {
        let place = column.place(48.0);
        let place = rect(place.min.x, place.min.y, place.width(), 36.0);
        let hint = self.say(Word::Find);
        ui.at(Id::new("filter things"), place, |ui| {
            ui.surface.glass = true;
            ui.add(TextField::new(hint, &mut self.things.filter).search().width(place.width()));
        });
        self.things.filter.trim().to_lowercase()
    }

    fn zones_page(&mut self, ui: &mut Ui, column: &mut Column, id: u32) {
        let wanted = self.search_row(ui, column);
        let fits =
            |zone: &String| wanted.is_empty() || zone.replace('_', " ").to_lowercase().contains(&wanted);
        // They are read once for the page, and not again with every move of the hand.
        let known = Id::new("zones");
        let all = ui.ctx.get::<Option<Rc<Vec<(String, Option<i64>)>>>>(known).unwrap_or_else(|| {
            let zones = crate::system::zones().into_iter();
            Rc::new(
                zones
                    .map(|zone| (crate::system::offset_of(&zone), zone))
                    .map(|(offset, zone)| (zone, offset))
                    .collect(),
            )
        });
        ui.ctx.set(known, Some(all.clone()));
        let zones = all.iter().filter(|(zone, _)| fits(zone)).cloned();
        let is_now = |zone: &str| matches!(self.thing(id).map(|thing| &thing.kind), Some(Kind::Clock { zone: now, .. }) if now == zone);
        let mut chosen = None;
        // The first one is that of the computer.
        let here = self.say(Word::Automatic).to_string();
        let all = std::iter::once((String::new(), None)).filter(|_| wanted.is_empty()).chain(zones);
        for (zone, offset) in all {
            let row = column.place(44.0);
            if row.max.y < ui.clip().min.y || row.min.y > ui.clip().max.y {
                continue;
            }
            let r = spot(ui, ("zone", &zone), row, is_now(&zone));
            let name = if zone.is_empty() { here.clone() } else { things::name_of_zone(&zone) };
            let region = zone.split_once('/').map_or("", |(region, _)| region);
            let time =
                offset.map(|offset| Now::in_zone(offset).time(self.style.half_days)).unwrap_or_default();
            self.row_text(ui, row, &Sign::None, (&name, region), 90.0);
            let place = self.turn(row, rect(row.max.x - 96.0, row.min.y, 84.0, row.height()));
            let quiet = ui.surface.secondary();
            write(ui, place, &time, TextStyle::new(13.0).max_lines(1), quiet, 0.5);
            is_a(ui, &r, Role::ListItem, |node| node);
            if r.clicked {
                chosen = Some(zone);
            }
        }
        if let Some(new) = chosen {
            self.change_thing(id, |thing| {
                if let Kind::Clock { zone, .. } = &mut thing.kind {
                    *zone = new;
                }
            });
            self.leave_thing();
        }
    }

    fn apps_to_add(&mut self, ui: &mut Ui, column: &mut Column) {
        let wanted = self.search_row(ui, column);
        let fits = |app: &&App| wanted.is_empty() || app.name.to_lowercase().contains(&wanted);
        let apps: Vec<App> = self.apps.iter().filter(fits).cloned().collect();
        let mut chosen = None;
        for app in &apps {
            let row = column.place(44.0);
            if row.max.y < ui.clip().min.y || row.min.y > ui.clip().max.y {
                continue;
            }
            let r = spot(ui, ("app", &app.id), row, false);
            self.row_text(ui, row, &Sign::App(app), (&app.name, ""), 0.0);
            is_a(ui, &r, Role::ListItem, |node| node);
            if r.clicked {
                chosen = Some(app.id.clone());
            }
        }
        if let Some(id) = chosen {
            self.things.page = None;
            self.add_thing(Kind::Launcher(id));
        }
    }
}
