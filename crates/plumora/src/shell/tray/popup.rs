//! What the signs open above the bar: the list of them, and the menus of their programs, which lie on each
//! other.

use super::menu::Mark;
use super::*;
use crate::bars::Part;
use alovira::input::Key;

/// A line of a menu, one that is only a border, and the title above them.
const LINE: f32 = 38.0;
const BORDER: f32 = 9.0;
const TITLE: f32 = 34.0;
/// How long a program may take to say what is in its menu, before the desktop shows that it waits.
const PATIENCE: Duration = Duration::from_millis(400);

/// What is open above the bar: levels that lie on each other, of which the last one is seen.
#[derive(Default)]
pub(super) struct Popup {
    pub(super) levels: Vec<Level>,
    /// Where the middle of what was clicked is, from the left.
    pub(super) middle: f32,
    /// The line that the keyboard has chosen.
    pub(super) chosen: Option<usize>,
    /// Whether the programs know that nobody sees it any more. It is still drawn while it goes.
    pub(super) is_over: bool,
}

pub(super) enum Level {
    /// The signs behind the arrow, or all of them.
    Signs {
        all: bool,
    },
    Menu(Menu),
}

pub(super) struct Menu {
    /// Its program, and its path there.
    pub(super) place: Place,
    pub(super) name: String,
    /// The line below which it is; 0 is the menu itself.
    pub(super) parent: i32,
    pub(super) lines: Lines,
}

pub(super) enum Lines {
    Awaited,
    There(Vec<Line>),
    /// The program does not answer.
    Missing,
}

pub(super) struct Next {
    /// How many levels stay below it.
    pub(super) keep: usize,
    pub(super) menu: Menu,
    pub(super) middle: f32,
    /// Whether the keyboard opens it, which then goes on in it.
    pub(super) by_key: bool,
}

fn line_style() -> TextStyle {
    TextStyle::new(13.5).max_lines(1)
}

fn height_of(line: &Line) -> f32 {
    if line.is_border { BORDER } else { LINE }
}

impl Shell {
    pub(super) fn shows_menu_of(&self, place: &Place) -> bool {
        let Some(Level::Menu(menu)) = self.tray.popup.levels.first() else { return false };
        let sign = self.tray.signs.iter().find(|(known, _)| known == place);
        let path = sign.and_then(|(_, sign)| sign.menu.as_ref());
        self.open == Some(View::Tray) && menu.place.owner == place.owner && path == Some(&menu.place.path)
    }

    /// Opens the menu of a sign above so many levels, or closes it if it is there.
    pub(super) fn open_menu(&mut self, place: &Place, sign: &Sign, middle: f32, keep: usize, by_key: bool) {
        if keep == 0 && self.shows_menu_of(place) {
            self.open = None;
            return;
        }
        let Some(path) = &sign.menu else {
            // It has one that it draws itself.
            self.open = None;
            if let Some(service) = &self.tray.service {
                let at = self.edge_at(middle);
                service.say(place, sign, "ContextMenu", |call| call.build(&at));
            }
            return;
        };
        let place = Place { owner: place.owner.clone(), path: path.clone() };
        let menu = Menu { place, name: sign.name.clone(), parent: 0, lines: Lines::Awaited };
        self.await_menu(Next { keep, menu, middle, by_key });
    }

    pub(super) fn await_menu(&mut self, next: Next) {
        let Some(service) = self.tray.service.clone() else { return };
        self.tray.turn += 1;
        let (turn, place, parent) = (self.tray.turn, next.menu.place.clone(), next.menu.parent);
        service.follow_menu(Some(place.clone()));
        self.tray.next = Some(next);
        self.tray.is_old = false;
        self.read_lines(service, turn, place, parent, true);
        self.worker.ask(
            "tray waits",
            || std::thread::sleep(PATIENCE),
            move |shell, ()| shell.show_next(turn),
        );
    }

    fn read_lines(&self, service: Arc<Service>, turn: u64, place: Place, parent: i32, opens: bool) {
        self.worker.ask(
            &format!("menu {}{}", place.owner, place.path),
            move || service.menu(&place, parent, opens),
            move |shell, lines| shell.take_lines(turn, lines),
        );
    }

    /// The open menu has changed, or the one that is about to open.
    pub(super) fn read_menu_again(&mut self) {
        self.tray.is_old = self.tray.next.is_some();
        let Some(service) = self.tray.service.clone().filter(|_| !self.tray.is_old) else { return };
        let Some(Level::Menu(menu)) = self.tray.popup.levels.last() else { return };
        self.tray.turn += 1;
        self.read_lines(service, self.tray.turn, menu.place.clone(), menu.parent, false);
    }

    /// Shows the menu that was asked for, whether its lines are there or not.
    fn show_next(&mut self, turn: u64) {
        if self.tray.turn != turn {
            return;
        }
        let Some(next) = self.tray.next.take() else { return };
        // Something else was opened meanwhile, or what it stands on has gone.
        let is_open = self.open == Some(View::Tray);
        if !is_open && (self.open.is_some() || next.keep > 0) {
            // Its lines belong to nothing that is there.
            self.tray.turn += 1;
            return;
        }
        self.tray.elsewhere |= is_open && next.keep == 0;
        self.keep_levels(next.keep);
        self.tray.popup.is_over = false;
        self.tell_menu(&next.menu, "opened");
        self.tray.popup.levels.push(Level::Menu(next.menu));
        (self.tray.popup.middle, self.tray.popup.chosen) = (next.middle, next.by_key.then_some(0));
        (self.open, self.tray.moved) = (Some(View::Tray), true);
    }

    fn take_lines(&mut self, turn: u64, lines: Option<Vec<Line>>) {
        if self.tray.turn != turn {
            return;
        }
        self.show_next(turn);
        if self.tray.turn != turn {
            return;
        }
        self.put_lines(lines);
        // Its program tells a change only once, and waits then until somebody asks again.
        if self.tray.is_old {
            self.read_menu_again();
        }
    }

    fn put_lines(&mut self, lines: Option<Vec<Line>>) {
        let Some(Level::Menu(menu)) = self.tray.popup.levels.last_mut() else { return };
        // One that hangs for a moment keeps what it has said before.
        if lines.is_none() && matches!(menu.lines, Lines::There(_)) {
            return;
        }
        let lines = lines.map_or(Lines::Missing, Lines::There);
        // Where the keyboard begins: not on a border or a line that is off.
        if let (Lines::Awaited, Lines::There(now), Some(chosen)) =
            (&menu.lines, &lines, &mut self.tray.popup.chosen)
        {
            *chosen = now.iter().position(|line| !line.is_border && !line.is_off).unwrap_or(0);
        }
        if let (Lines::There(before), Lines::There(now), Some(chosen)) =
            (&menu.lines, &lines, &mut self.tray.popup.chosen)
        {
            let id = before.get(*chosen).map(|line| line.id);
            *chosen = now.iter().position(|line| Some(line.id) == id).unwrap_or(0);
        }
        menu.lines = lines;
        self.tray.moved = true;
    }

    fn tell_menu(&self, menu: &Menu, what: &str) {
        if let Some(service) = &self.tray.service {
            service.send(menu::event(&menu.place.owner, &menu.place.path, menu.parent, what));
        }
    }

    /// Tells the programs of the levels above so many that they are closed.
    pub(super) fn tell_closed(&self, count: usize) {
        for level in self.tray.popup.levels.iter().skip(count).rev() {
            if let Level::Menu(menu) = level {
                self.tell_menu(menu, "closed");
            }
        }
    }

    /// Lets the levels above so many go.
    fn keep_levels(&mut self, count: usize) {
        if !self.tray.popup.is_over {
            self.tell_closed(count);
        }
        self.tray.popup.levels.truncate(count);
        self.tray.popup.chosen = None;
        self.tray.moved = true;
    }

    /// Goes back to the level below.
    fn go_back(&mut self) {
        let count = self.tray.popup.levels.len();
        let [.., below, Level::Menu(menu)] = &self.tray.popup.levels[..] else { return };
        let from = match below {
            Level::Signs { all } => self.listed(*all).iter().position(|(place, sign)| {
                place.owner == menu.place.owner && sign.menu.as_ref() == Some(&menu.place.path)
            }),
            Level::Menu(Menu { lines: Lines::There(lines), .. }) => {
                lines.iter().position(|line| line.id == menu.parent)
            }
            Level::Menu(_) => None,
        };
        self.tray.turn += 1;
        self.tray.next = None;
        self.keep_levels(count - 1);
        self.tray.popup.chosen = from;
    }

    /// Opens or closes the list of the signs: those behind the arrow, or all.
    pub(super) fn show_signs(&mut self, all: bool, middle: f32) {
        self.tray.turn += 1;
        self.tray.next = None;
        let is_there = matches!(self.tray.popup.levels[..], [Level::Signs { .. }]);
        if self.open == Some(View::Tray) && is_there {
            self.open = None;
            return;
        }
        self.tray.elsewhere |= self.open == Some(View::Tray);
        self.keep_levels(0);
        let chosen = all.then_some(0);
        self.tray.popup = Popup { levels: vec![Level::Signs { all }], middle, chosen, is_over: false };
        (self.open, self.tray.moved) = (Some(View::Tray), true);
    }

    /// The same by a key.
    pub fn toggle_tray(&mut self) {
        if self.style.tray {
            self.use_bar_with(Part::Tray);
            let end = match self.bars.now {
                Edge::Bottom | Edge::Top if self.language.starts_right() => 0.0,
                Edge::Bottom | Edge::Top => self.screen.0 as f32,
                Edge::Left | Edge::Right => self.screen.1 as f32,
            };
            self.show_signs(true, end);
        }
    }

    /// The signs of the open list.
    fn listed(&self, all: bool) -> Vec<(Place, Arc<Sign>)> {
        let on_bar = self.tray.places.get(&self.bar_here());
        let is_on_bar =
            |place: &Place| on_bar.is_some_and(|places| places.iter().any(|(_, known)| known == place));
        self.tray.signs.iter().filter(|(place, _)| all || !is_on_bar(place)).cloned().collect()
    }

    pub(in crate::shell) fn tray_size(&self) -> (f32, f32) {
        let (title, longest, height) = match self.tray.popup.levels.last() {
            Some(Level::Signs { all }) => {
                let signs = self.listed(*all);
                let longest = signs.iter().map(|(_, sign)| room_of(&sign.name)).fold(0.0, f32::max);
                (self.say(Word::Tray), longest + 30.0, LINE * signs.len().max(1) as f32)
            }
            Some(Level::Menu(menu)) => match &menu.lines {
                Lines::There(lines) if !lines.is_empty() => {
                    let longest = lines.iter().map(|line| room_of(&line.label)).fold(0.0, f32::max);
                    (menu.name.as_str(), longest, lines.iter().map(height_of).sum())
                }
                _ => (menu.name.as_str(), 0.0, LINE),
            },
            None => ("", 0.0, LINE),
        };
        let longest = longest.max(room_of(title) - 20.0);
        ((longest + 100.0).clamp(250.0, 400.0), TITLE + height + 16.0)
    }

    #[cfg(test)]
    fn tray_left(&self) -> i32 {
        self.stand(View::Tray, 0).away.left as i32
    }

    /// Where the middle of what was clicked is, along the bar.
    pub(in crate::shell) fn middle_of_tray(&self) -> f32 {
        self.tray.popup.middle
    }

    pub(in crate::shell) fn show_tray_popup(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let can_go_back = self.tray.popup.levels.len() > 1;
        let (title, rows) = match self.tray.popup.levels.last() {
            Some(Level::Signs { all }) => {
                (self.say(Word::Tray).to_string(), self.listed(*all).into_iter().map(Row::Sign).collect())
            }
            Some(Level::Menu(menu)) => (
                menu.name.clone(),
                match &menu.lines {
                    Lines::There(lines) => lines.iter().cloned().map(Row::Line).collect(),
                    Lines::Awaited | Lines::Missing => Vec::new(),
                },
            ),
            // While it goes there is nothing left to show.
            None => return,
        };
        let empty = match self.tray.popup.levels.last() {
            Some(Level::Menu(Menu { lines: Lines::Awaited, .. })) => Word::Checking,
            Some(Level::Menu(Menu { lines: Lines::Missing, .. })) => Word::NoAnswer,
            Some(Level::Menu(_)) => Word::EmptyMenu,
            _ => Word::NoSigns,
        };
        let is_ltr = !self.language.starts_right();
        let (on, back) = if is_ltr { (Key::Right, Key::Left) } else { (Key::Left, Key::Right) };

        let head = rect(area.min.x, area.min.y, area.width(), TITLE - 4.0);
        let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        let mut text = rect(head.min.x + 12.0, head.min.y, head.width() - 24.0, head.height());
        if can_go_back {
            let r = spot(ui, "back", head, false);
            told::tell(ui, (r.id, r.rect), Role::Button, &title, |node| node.expanded(true));
            let way = if is_ltr { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
            let sign = self.turn(head, rect(head.min.x + 8.0, head.min.y, 18.0, head.height()));
            ui.painter().icon(sign.center(), 16.0, way, color);
            text = rect(head.min.x + 34.0, head.min.y, head.width() - 44.0, head.height());
            if r.clicked || ui.ctx.input.take_key(back) || ui.ctx.input.take_key(Key::Backspace) {
                return self.go_back();
            }
        }
        self.write(ui, self.turn(head, text), &title, bold, quiet);

        let body = Rect::from_min_max(vec2(area.min.x, area.min.y + TITLE), area.max);
        if rows.is_empty() {
            let place = rect(body.min.x + 12.0, body.min.y, body.width() - 24.0, LINE);
            self.write(ui, place, self.say(empty), line_style(), quiet);
            return;
        }
        let mut deed = self.choose_by_key(ui, &rows, on);
        let depth = self.tray.popup.levels.len();
        ui.at(Id::new(("tray", depth, self.tray.turn_of_level())), body, |ui| {
            let scroll = Scroll::vertical();
            self.keep_chosen_in_sight(ui, &scroll, &rows, body.height());
            roll(ui, &scroll, body.height(), |ui| {
                let whole: f32 = rows.iter().map(Row::height).sum();
                let all = ui.allocate(vec2(body.width(), whole));
                let seen = ui.clip();
                let mut top = all.min.y;
                for (index, row) in rows.iter().enumerate() {
                    let place = rect(all.min.x, top, all.width(), row.height());
                    top = place.max.y;
                    // A menu can have a thousand lines.
                    if place.max.y >= seen.min.y && place.min.y <= seen.max.y {
                        deed = self.show_tray_row(ui, place, index, row).or(deed.take());
                    }
                }
            });
        });
        sweep(ui);
        if let Some((index, deed)) = deed {
            let by_key = self.tray.popup.chosen == Some(index);
            self.do_with_row(&rows[index], deed, by_key);
        }
    }

    /// The keys of a list: the arrows, the first and the last, a letter that chooses, and Enter.
    fn choose_by_key(&mut self, ui: &mut Ui, rows: &[Row], on: Key) -> Option<(usize, Deed)> {
        let chosen = &mut self.tray.popup.chosen;
        let can = |index: &usize| rows.get(*index).is_some_and(Row::can_be_chosen);
        *chosen = chosen.map(|now| now.min(rows.len() - 1));
        let input = &mut ui.ctx.input;
        let steps = [(Key::Down, true), (Key::Up, false), (Key::Home, true), (Key::End, false)];
        for (key, is_on) in steps {
            while input.take_key(key) {
                let start = if matches!(key, Key::Home | Key::End) { None } else { *chosen };
                let next = match (start, is_on) {
                    (Some(now), true) => (now + 1..rows.len()).chain(0..=now).find(can),
                    (Some(now), false) => (0..now).rev().chain((now..rows.len()).rev()).find(can),
                    (None, true) => (0..rows.len()).find(can),
                    (None, false) => (0..rows.len()).rev().find(can),
                };
                *chosen = next.or(*chosen);
            }
        }
        let is_usable = chosen.filter(can);
        if input.take_key(on)
            && let Some(index) = is_usable.filter(|index| rows[*index].has_more())
        {
            return Some((index, Deed::More));
        }
        if (input.take_key(Key::Enter) || input.take_key(Key::Space))
            && let Some(index) = is_usable
        {
            return Some((index, Deed::Use));
        }
        let typed = input.text.chars().next()?.to_lowercase().next()?;
        let after = chosen.map_or(0, |now| now + 1);
        let order = (after..rows.len()).chain(0..after.min(rows.len())).filter(can);
        let own: Vec<usize> = order.clone().filter(|index| rows[*index].key() == Some(typed)).collect();
        if let [only] = own[..] {
            *chosen = Some(only);
            return Some((only, Deed::Use));
        }
        // Several have it, or none: then the letter with which they begin.
        let begins = |index: &usize| rows[*index].name().to_lowercase().starts_with(typed);
        *chosen = own.first().copied().or_else(|| order.clone().find(begins)).or(*chosen);
        None
    }

    fn keep_chosen_in_sight(&self, ui: &mut Ui, scroll: &Scroll, rows: &[Row], room: f32) {
        let id = Id::new("in sight");
        let chosen = self.tray.popup.chosen;
        if ui.ctx.try_get::<Option<usize>>(id).unwrap_or_default() == chosen {
            return;
        }
        ui.ctx.set(id, chosen);
        let Some(chosen) = chosen else { return };
        let top: f32 = rows[..chosen].iter().map(Row::height).sum();
        let now = scroll.offset(ui).y;
        let wanted = now.min(top).max(top + rows[chosen].height() - room);
        if wanted != now {
            scroll.scroll_to(ui, vec2(0.0, wanted));
        }
    }

    fn show_tray_row(&self, ui: &mut Ui, place: Rect, index: usize, row: &Row) -> Option<(usize, Deed)> {
        let color = ui.surface.text();
        let place = rect(place.min.x, place.min.y, place.width(), place.height() - 2.0);
        let is_chosen = self.tray.popup.chosen == Some(index);
        let at = |left: f32, width: f32| {
            self.turn(place, rect(place.min.x + left, place.min.y, width, place.height()))
        };
        let end = place.width() - 30.0;
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        match row {
            Row::Sign((known, sign)) => {
                let main = if row.has_more() { at(0.0, end - 6.0) } else { place };
                let r = spot(ui, ("sign", &known.owner, &known.path), main, is_chosen);
                self.focus_chosen(ui, &r, is_chosen);
                told::tell(ui, (r.id, r.rect), Role::MenuItem, &said(sign), |node| {
                    if row.has_more() { node.expanded(false) } else { node }
                });
                let drawn = Rect::from_center_size(at(10.0, 22.0).center(), Vec2::splat(DRAWN));
                show_sign(ui, drawn, sign);
                self.write(ui, at(42.0, end - 52.0), &sign.name, line_style(), color);
                let mut deed = r.clicked.then_some((index, Deed::Use));
                if row.has_more() {
                    let more = at(end - 4.0, 34.0);
                    // With the keyboard it is the arrow to the side.
                    let r = pointer_spot(ui, ("more", &known.owner, &known.path), more, false);
                    ui.painter().icon(more.center(), 16.0, way, color);
                    deed = r.clicked.then_some((index, Deed::More)).or(deed);
                }
                r.secondary_clicked.then_some((index, Deed::More)).or(deed)
            }
            Row::Line(line) if line.is_border => {
                let y = place.min.y + BORDER / 2.0;
                let border = ui.surface.separator();
                let (from, to) = (vec2(place.min.x + 10.0, y), vec2(place.max.x - 10.0, y));
                ui.painter().line(from, to, 1.0, border);
                None
            }
            Row::Line(line) => {
                let mut clicked = false;
                if !line.is_off {
                    let r = spot(ui, ("line", index), place, is_chosen);
                    self.focus_chosen(ui, &r, is_chosen);
                    told::tell(ui, (r.id, r.rect), Role::MenuItem, &line.label, |node| {
                        let node = if line.has_more { node.expanded(false) } else { node };
                        match line.mark {
                            Mark::Check(on) | Mark::Radio(on) => node.toggled(on),
                            Mark::None => node,
                        }
                    });
                    clicked = r.clicked;
                }
                let strength = if line.is_off { 0.45 } else { 1.0 };
                let sign = at(10.0, 22.0);
                ui.faded(strength, |ui| {
                    self.show_mark(ui, sign, line);
                    self.write(ui, at(42.0, end - 48.0), &line.label, line_style(), color);
                    if line.has_more {
                        ui.painter().icon(at(end - 2.0, 24.0).center(), 16.0, way, color);
                    }
                });
                let deed = if line.has_more { Deed::More } else { Deed::Use };
                clicked.then_some((index, deed))
            }
        }
    }

    /// What the keyboard has chosen has the focus too, for those who hear it.
    fn focus_chosen(&self, ui: &mut Ui, r: &Response, is_chosen: bool) {
        if is_chosen && ui.ctx.focus() != Some(r.id) {
            ui.ctx.set_focus(Some(r.id));
        }
    }

    /// A check, a circle or a picture before a line. A line that can be on and has a picture shows both by it.
    fn show_mark(&self, ui: &mut Ui, place: Rect, line: &Line) {
        let (accent, quiet) = (ui.ctx.theme.accent, ui.surface.secondary());
        let center = place.center();
        match line.mark {
            Mark::Check(true) => ui.painter().icon(center, 18.0, icons::CHECK, accent),
            Mark::Radio(is_on) => {
                let around = Rect::from_center_size(center, Vec2::splat(15.0));
                ui.painter().stroke(around, Corners::Capsule, 1.6, if is_on { accent } else { quiet });
                if is_on {
                    let dot = Rect::from_center_size(center, Vec2::splat(7.0));
                    ui.painter().fill(dot, Corners::Capsule, accent);
                }
            }
            Mark::Check(false) | Mark::None => {
                if let Some(icon) = &line.icon {
                    show_image(ui, Rect::from_center_size(center, Vec2::splat(18.0)), icon);
                }
            }
        }
    }

    fn do_with_row(&mut self, row: &Row, deed: Deed, by_key: bool) {
        let (keep, middle) = (self.tray.popup.levels.len(), self.tray.popup.middle);
        match row {
            Row::Sign((place, sign)) => match deed {
                Deed::Use if !sign.is_menu => self.use_sign(place, sign, middle),
                _ => self.open_menu(place, sign, middle, keep, by_key),
            },
            Row::Line(line) => {
                let Some(Level::Menu(menu)) = self.tray.popup.levels.last() else { return };
                let place = menu.place.clone();
                if line.has_more {
                    let (name, parent) = (line.label.clone(), line.id);
                    let menu = Menu { place, name, parent, lines: Lines::Awaited };
                    return self.await_menu(Next { keep, menu, middle, by_key });
                }
                self.open = None;
                let id = line.id;
                let click = {
                    let place = place.clone();
                    move |shell: &mut Shell, word: Option<Message>| {
                        if let Some(service) = &shell.tray.service {
                            service.send(word);
                            service.send(menu::event(&place.owner, &place.path, id, "clicked"));
                        }
                    }
                };
                let is_its = |(known, sign): &&(Place, Arc<Sign>)| {
                    known.owner == place.owner && sign.menu.as_ref() == Some(&place.path)
                };
                match self.tray.signs.iter().find(is_its).cloned() {
                    Some((known, sign)) => self.with_front(&known, &sign, Box::new(click)),
                    None => click(self, None),
                }
            }
        }
    }
}

impl Tray {
    /// Two menus after each other do not stand where the other was rolled to.
    fn turn_of_level(&self) -> i32 {
        match self.popup.levels.last() {
            Some(Level::Menu(menu)) => menu.parent,
            _ => -1,
        }
    }
}

/// A line of what is open.
enum Row {
    Sign((Place, Arc<Sign>)),
    Line(Line),
}

#[derive(Clone, Copy)]
enum Deed {
    Use,
    /// Opens what is behind it.
    More,
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Self::Sign(_) => LINE,
            Self::Line(line) => height_of(line),
        }
    }

    fn can_be_chosen(&self) -> bool {
        match self {
            Self::Sign(_) => true,
            Self::Line(line) => !line.is_border && !line.is_off,
        }
    }

    fn has_more(&self) -> bool {
        match self {
            Self::Sign((_, sign)) => sign.menu.is_some(),
            Self::Line(line) => line.has_more,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Sign((_, sign)) => &sign.name,
            Self::Line(line) => &line.label,
        }
    }

    fn key(&self) -> Option<char> {
        match self {
            Self::Sign(_) => None,
            Self::Line(line) => line.key,
        }
    }
}

/// About how wide a text is, before there is anything to measure it with.
fn room_of(text: &str) -> f32 {
    let wide = |c: char| match c {
        // The marks of Thai and Arabic stand above and below.
        '\u{E31}' | '\u{E34}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}' | '\u{64B}'..='\u{65F}' => 0.0,
        '\u{1100}'.. => 14.0,
        _ => 7.6,
    };
    text.chars().map(wide).sum()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use alovira::input::Event;

    pub fn place(path: &str) -> Place {
        Place { owner: ":1.5".to_string(), path: path.to_string() }
    }

    pub fn sign(name: &str) -> Sign {
        Sign {
            id: name.to_string(),
            name: name.to_string(),
            menu: Some("/M".to_string()),
            ..Default::default()
        }
    }

    fn with_menu(lines: Vec<Line>) -> Shell {
        let mut shell = Shell { screen: (1024, 768), ..Default::default() };
        shell.tray.signs = vec![(place("/A"), Arc::new(sign("Chat")))];
        let menu = Menu { place: place("/M"), name: "Chat".into(), parent: 0, lines: Lines::Awaited };
        shell.tray.next = Some(Next { keep: 0, menu, middle: 1000.0, by_key: false });
        shell.take_lines(0, Some(lines));
        shell
    }

    fn line(id: i32, label: &str, key: Option<char>) -> Line {
        Line { id, label: label.to_string(), key, ..Default::default() }
    }

    fn press(shell: &mut Shell, ctx: &mut Context, key: Key) {
        crate::shell::tests::frame(shell, ctx, View::Tray, vec![Event::Key(key)]);
    }

    #[test]
    fn the_keys_go_through_a_menu() {
        let border = Line { is_border: true, ..Default::default() };
        let off = Line { is_off: true, ..line(2, "Off", None) };
        let mut shell = with_menu(vec![
            line(1, "Open", Some('o')),
            border,
            off,
            line(3, "Quit", None),
            line(4, "Quiet", None),
        ]);
        assert_eq!(shell.open, Some(View::Tray));
        assert!(shell.tray_left() as u32 + shell.size(View::Tray).0 <= 1024);
        let mut ctx = Context::default();
        let mut went = |keys: &[Key]| {
            keys.iter().for_each(|key| press(&mut shell, &mut ctx, *key));
            shell.tray.popup.chosen
        };
        assert_eq!(went(&[Key::Down]), Some(0));
        assert_eq!(went(&[Key::Down]), Some(3));
        assert_eq!(went(&[Key::Down, Key::Down]), Some(0));
        assert_eq!(went(&[Key::Up]), Some(4));
        assert_eq!(went(&[Key::Home]), Some(0));
        assert_eq!(went(&[Key::End]), Some(4));
        assert_eq!(went(&[Key::Enter]), Some(4));
        assert_eq!(shell.open, None);
    }

    #[test]
    fn the_way_back_leads_to_where_it_began() {
        let mut shell = with_menu(vec![line(1, "a", None), line(2, "b", None)]);
        let menu = Menu { place: place("/M"), name: "b".into(), parent: 2, lines: Lines::Awaited };
        shell.tray.next = Some(Next { keep: 1, menu, middle: 1000.0, by_key: true });
        let off = Line { is_off: true, ..line(3, "off", None) };
        shell.take_lines(0, Some(vec![off, line(4, "on", None)]));
        assert_eq!(shell.tray.popup.chosen, Some(1));
        press(&mut shell, &mut Context::default(), Key::Left);
        assert_eq!((shell.tray.popup.levels.len(), shell.tray.popup.chosen), (1, Some(1)));
        press(&mut shell, &mut Context::default(), Key::Left);
        assert_eq!(shell.tray.popup.levels.len(), 1);
    }

    #[test]
    fn a_menu_that_changes_keeps_what_is_chosen() {
        let mut shell = with_menu(vec![line(1, "a", None), line(2, "b", None)]);
        shell.tray.popup.chosen = Some(1);
        shell.take_lines(0, Some(vec![line(5, "new", None), line(1, "a", None), line(2, "b", None)]));
        assert_eq!(shell.tray.popup.chosen, Some(2));
        // An answer that never came says nothing about what was there, and an old one is not taken.
        shell.take_lines(0, None);
        shell.take_lines(7, Some(Vec::new()));
        let Some(Level::Menu(menu)) = shell.tray.popup.levels.last() else { panic!("the menu is gone") };
        assert!(matches!(&menu.lines, Lines::There(lines) if lines.len() == 3));
        // It goes with its program.
        shell.take_signs(Vec::new());
        assert_eq!(shell.open, None);
    }

    #[test]
    fn a_menu_of_a_thousand_lines_draws_only_what_is_seen() {
        let lines = (0..1000).map(|id| line(id, "a line", None)).collect();
        let mut shell = with_menu(lines);
        assert!(shell.size(View::Tray).1 <= 768 - BAR_ZONE as u32);
        let mut ctx = Context::default();
        let few = crate::shell::tests::frame(&mut shell, &mut ctx, View::Tray, Vec::new());
        assert!(few.draws.draws.len() < 200, "{}", few.draws.draws.len());
        press(&mut shell, &mut ctx, Key::End);
        assert_eq!(shell.tray.popup.chosen, Some(999));
    }

    #[test]
    fn a_menu_and_the_list_of_signs_can_be_heard() {
        let on = Line { mark: Mark::Check(true), ..line(1, "Loud", None) };
        let mut shell = with_menu(vec![on, line(2, "Quit", None)]);
        shell.language = Language::new(0);
        let parts = told::tests::go_through(&mut shell, View::Tray);
        assert!(told::tests::has(&parts, Role::MenuItem, "Quit"));
        let loud = parts.iter().find(|part| part.node.name == "Loud").unwrap();
        assert_eq!(loud.node.toggled, Some(true));
        shell.open = None;
        shell.toggle_tray();
        let parts = told::tests::go_through(&mut shell, View::Tray);
        assert!(told::tests::has(&parts, Role::MenuItem, "Chat"));
    }

    #[test]
    fn a_change_before_a_menu_opens_is_not_lost() {
        let mut shell = with_menu(vec![line(1, "a", None)]);
        let menu = Menu { place: place("/M"), name: "Chat".into(), parent: 0, lines: Lines::Awaited };
        shell.tray.next = Some(Next { keep: 0, menu, middle: 1000.0, by_key: false });
        shell.read_menu_again();
        assert!(shell.tray.is_old && shell.tray.next.is_some());
        shell.take_lines(0, Some(vec![line(1, "old", None)]));
        assert!(!shell.tray.is_old && shell.tray.next.is_none());
    }

    #[test]
    fn the_lines_of_a_menu_that_does_not_open_stand_in_no_other() {
        let mut shell = with_menu(vec![line(1, "mine", None)]);
        let menu = Menu { place: place("/N"), name: "b".into(), parent: 0, lines: Lines::Awaited };
        shell.tray.next = Some(Next { keep: 0, menu, middle: 1000.0, by_key: false });
        // Something else was opened meanwhile.
        shell.open = Some(View::Start);
        shell.take_lines(0, Some(vec![line(7, "not mine", None)]));
        let Some(Level::Menu(menu)) = shell.tray.popup.levels.last() else { panic!("the menu is gone") };
        assert!(matches!(&menu.lines, Lines::There(lines) if lines[0].label == "mine"));
    }
}
