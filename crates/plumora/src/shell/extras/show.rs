//! How extensions look: on the bar, in the panel, in the search, and the rows of a view of their own.

use super::super::bars::Rail;
use super::*;
use crate::extensions::talk::{Button, Ink};
use alovira::access::Role;
use std::f32::consts::TAU;

/// What a view of extensions shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Popup {
    /// The view of this one.
    Of(String),
    /// What can be done with these files.
    Files(Vec<PathBuf>),
    /// What can be done with a thing on the desktop.
    Thing(u32),
}

impl Popup {
    pub(super) fn is_of(&self, id: &str) -> bool {
        *self == Self::Of(id.to_string())
    }
}

/// Under this name an interface remembers the pictures of extensions and of things on the desktop.
const IMAGES: &str = "extra pictures";
const VIEW: f32 = 340.0;
const MENU: f32 = 280.0;
const HEAD: f32 = 42.0;
/// A view is never higher than that.
const HIGHEST: f32 = 560.0;
const GAP: f32 = 6.0;
const LINE: f32 = 40.0;
/// The longest text on the bar.
const TEXT: f32 = 150.0;
const TILE: f32 = 60.0;
/// So many switches fit into the panel.
const TILES: usize = 6;

/// A picture that an interface has: its name, its bytes, and whether the last frame used it. They are held, because
/// others would stand in the same place of the memory later.
type Image = (String, Rc<(u32, u32, Vec<u8>)>, ImageId, bool);

/// The picture for this interface. Each has its own memory.
pub(in crate::shell) fn image_of(
    ui: &mut Ui,
    name: &str,
    pixels: &Rc<(u32, u32, Vec<u8>)>,
) -> Option<ImageId> {
    let mut all: Vec<Image> = ui.ctx.get(Id::new(IMAGES));
    let known = all.iter_mut().find(|(known, of, ..)| known == name && Rc::ptr_eq(of, pixels));
    let image = match known {
        Some(known) => {
            known.3 = true;
            known.2
        }
        None => {
            let image = ui.ctx.add_image(pixels.0, pixels.1, pixels.2.clone())?;
            all.push((name.to_string(), pixels.clone(), image, true));
            image
        }
    };
    ui.ctx.set(Id::new(IMAGES), all);
    Some(image)
}

/// Lets go what the frame before did not use.
pub(in crate::shell) fn tidy_images(ui: &mut Ui) {
    let all: Vec<Image> = ui.ctx.get(Id::new(IMAGES));
    if all.is_empty() {
        return;
    }
    let (used, old): (Vec<Image>, Vec<Image>) = all.into_iter().partition(|image| image.3);
    old.into_iter().for_each(|(_, _, image, _)| ui.ctx.remove_image(image));
    let used: Vec<Image> = used.into_iter().map(|(name, of, image, _)| (name, of, image, false)).collect();
    ui.ctx.set(Id::new(IMAGES), used);
}

/// Before the interface draws something else.
pub fn forget_images(ctx: &mut Context) {
    let all: Vec<Image> = ctx.get(Id::new(IMAGES));
    all.into_iter().for_each(|(_, _, image, _)| ctx.remove_image(image));
    ctx.set(Id::new(IMAGES), Vec::<Image>::new());
}

/// An icon of Alovira by a name such as `cloud-rain`.
fn icon_named(name: &str) -> Option<Icon> {
    let name = name.to_uppercase().replace('-', "_");
    icons::ALL.iter().find(|(known, _)| *known == name).map(|(_, icon)| *icon)
}

/// As large as it can be within a place, without another shape.
pub(in crate::shell) fn within(place: Rect, (width, height): (u32, u32)) -> Rect {
    let scale = (place.width() / width.max(1) as f32).min(place.height() / height.max(1) as f32);
    Rect::from_center_size(place.center(), vec2(width as f32, height as f32) * scale)
}

impl Shell {
    /// A sign or a small picture of an extension. Whether there is one.
    pub(in crate::shell) fn show_extra_sign(
        &self,
        ui: &mut Ui,
        id: &str,
        place: Rect,
        name: &str,
        color: Color,
    ) -> bool {
        if let Some(icon) = icon_named(name) {
            ui.painter().icon(place.center(), place.height(), icon, color);
            return true;
        }
        let picture = self.extras.shown.get(id).and_then(|shown| shown.pictures.get(name)?.clone());
        let Some(pixels) = picture else { return false };
        if let Some(image) = image_of(ui, &format!("{id}/{name}"), &pixels) {
            ui.painter().image(within(place, (pixels.0, pixels.1)), 0.0, image);
        }
        true
    }

    /// The picture of an extension in a list: its icon on a ground, or ours for all of them.
    pub(in crate::shell) fn show_face(&self, ui: &mut Ui, id: &str, place: Rect) {
        if let Some(icon) = self.extra(id).and_then(|manifest| icon_named(&manifest.icon)) {
            // As calm as the other icons, whatever the accent is.
            ui.painter().fill(place, place.height() * 0.28, Color::hex(0x66718C));
            ui.painter().icon(place.center(), place.height() * 0.6, icon, Color::WHITE);
        } else if let Some(pixels) = self.extras.faces.get(id).cloned() {
            if let Some(image) = image_of(ui, &format!("face of {id}"), &pixels) {
                ui.painter().image(within(place, (pixels.0, pixels.1)), 0.0, image);
            }
        } else {
            show_drawing(ui, place, "extensions");
        }
    }

    /// Above all that an extension shows by itself: its own picture and name, whatever title it says. So nobody
    /// takes it for a question of the desktop.
    pub(in crate::shell) fn extra_head(&self, ui: &mut Ui, area: Rect, id: &str, title: &str) {
        let name = self.extra(id).map(|manifest| manifest.name.clone()).unwrap_or_default();
        let title = if title == name { "" } else { title };
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        self.show_face(ui, id, self.turn(area, rect(area.min.x + 2.0, area.min.y + 1.0, 32.0, 32.0)));
        let line = |top: f32, high: f32| {
            self.turn(area, rect(area.min.x + 44.0, area.min.y + top, area.width() - 88.0, high))
        };
        let bold = TextStyle::new(14.5).weight(Weight::Bold).max_lines(1);
        self.write(ui, if title.is_empty() { line(1.0, 32.0) } else { line(-2.0, 20.0) }, &name, bold, color);
        self.write(ui, line(18.0, 17.0), title, TextStyle::new(12.5).max_lines(1), quiet);
        let own = ui.name(("head", id));
        told::tell(ui, (own, area), Role::Heading, format!("{name} {title}").trim(), |node| node);
    }

    // ---- On the bar

    /// Which stand on a bar that is so long, by their places in the list, with their widths. A small bar shows only
    /// their icons, and not all of them. One at the side gives each no more than a button.
    pub(in crate::shell) fn extras_on_bar(&self, ui: &mut Ui, bar: f32, upright: bool) -> Vec<(usize, f32)> {
        let mut free = bar * 0.3;
        let mut all = Vec::new();
        for (index, one) in self.extras.all.iter().enumerate() {
            let Some(sign) = self.extras.shown.get(&one.id).and_then(|shown| shown.bar.as_ref()) else {
                continue;
            };
            let has_text = !upright && !sign.text.is_empty() && (bar >= 1000.0 || sign.icon.is_empty());
            let text = if has_text { width_of(ui, &sign.text, &text_style(), TEXT) } else { 0.0 };
            let width = match (sign.icon.is_empty(), has_text) {
                (_, false) => BUTTON,
                (true, true) => text + 20.0,
                (false, true) => 40.0 + text + 10.0,
            };
            free -= width + 4.0;
            if free < 0.0 {
                break;
            }
            all.push((index, width));
        }
        all
    }

    /// Draws one of them there.
    pub(in crate::shell) fn show_extra_on_bar(&mut self, ui: &mut Ui, rail: Rail, place: Rect, index: usize) {
        let Some(id) = self.extras.all.get(index).map(|one| one.id.clone()) else { return };
        self.extras.places.entry(self.bar_here()).or_default().push((place, id.clone()));
        let Some(sign) = self.extras.shown.get(&id).and_then(|shown| shown.bar.clone()) else { return };
        let is_open = self.is_open_here(View::Extra) && self.extras.popup == Some(Popup::Of(id.clone()));
        let r = spot(ui, ("extra", &id), place, is_open);
        let name = self.extra(&id).map(|manifest| &manifest.name[..]).unwrap_or_default();
        let hint = if sign.hint.is_empty() { name } else { &sign.hint };
        named(ui, &r, format!("{hint} {}", sign.text).trim());
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let has_icon = !sign.icon.is_empty() || sign.text.is_empty();
        if has_icon {
            let whole = if rail.upright {
                place
            } else {
                self.turn(place, rect(place.min.x, place.min.y, BUTTON, BUTTON))
            };
            let icon = Rect::from_center_size(whole.center(), Vec2::splat(19.0));
            if !self.show_extra_sign(ui, &id, icon, &sign.icon, color) {
                show_drawing(ui, icon.expand(3.0), "extensions");
            }
            if let Some(part) = sign.progress {
                ui.painter().arc(whole.center(), 16.0, 2.5, 0.0, TAU, [accent.alpha(0.3); 2]);
                ui.painter().arc(whole.center(), 16.0, 2.5, 0.0, TAU * part, [accent; 2]);
            }
            if let Some(number) = sign.number.filter(|number| *number > 0) {
                let number = if number > 99 { "99+".to_string() } else { number.to_string() };
                let wide = 9.0 + 6.5 * number.len() as f32;
                let mark =
                    Rect::from_center_size(whole.center() + vec2(11.0, -10.0), vec2(wide.max(16.0), 16.0));
                ui.painter().fill(mark, Corners::Capsule, accent);
                let bold = TextStyle::new(10.5).weight(Weight::Bold).max_lines(1);
                write(ui, mark, &number, bold, accent.contrasting(), 0.5);
            }
        }
        if rail.upright && !has_icon {
            write(ui, place.shrink(1.0), &sign.text, TextStyle::new(12.0).max_lines(1), color, 0.5);
        } else if !has_icon {
            self.write(ui, place.shrink(10.0), &sign.text, text_style(), color);
        } else if !rail.upright && place.width() > BUTTON + 4.0 {
            let text = rect(place.min.x + 40.0, place.min.y, place.width() - 48.0, BUTTON);
            self.write(ui, self.turn(place, text), &sign.text, text_style(), color);
        }
        if r.clicked || r.secondary_clicked {
            let middle = self.middle_on_bar(rail.area, place);
            self.press_extra(&id, if r.clicked { "left" } else { "right" }, middle);
        }
    }

    /// A click on the bar. The view opens at once with what it has shown last.
    fn press_extra(&mut self, id: &str, button: &str, middle: f32) {
        let own = Popup::Of(id.to_string());
        let is_open = self.open == Some(View::Extra) && self.extras.popup.as_ref() == Some(&own);
        let has_view = self.extras.shown.get(id).is_some_and(|shown| shown.view.is_some());
        self.use_extra(id, &json!({ "type": "click", "place": "bar", "id": "", "button": button }));
        if is_open {
            self.open = None;
        } else if has_view && button == "left" {
            self.open_popup(own, vec2(middle, -1.0));
        }
    }

    /// The wheel or its button over the bar. Whether an extension stands there.
    pub(in crate::shell) fn turn_over_extra(&mut self, at: Vec2, steps: Option<i32>) -> bool {
        let places = self.extras.places.get(&self.bar_here());
        let place = places.and_then(|places| places.iter().find(|(place, _)| place.contains(at)));
        let Some((_, id)) = place.cloned() else { return false };
        let event = match steps {
            Some(steps) => json!({ "type": "scroll", "place": "bar", "steps": steps }),
            None => json!({ "type": "click", "place": "bar", "id": "", "button": "middle" }),
        };
        self.use_extra(&id, &event);
        true
    }

    // ---- In the panel

    fn tiles_of_extras(&self) -> Vec<(String, Sign)> {
        let sign = |one: &Installed| Some((one.id.clone(), self.extras.shown.get(&one.id)?.tile.clone()?));
        self.extras.all.iter().filter_map(sign).take(TILES).collect()
    }

    pub(in crate::shell) fn extra_tiles_height(&self) -> f32 {
        TILE * self.tiles_of_extras().len().div_ceil(2) as f32
    }

    /// Their switches, below `top`. They look like the four large ones above them.
    pub(in crate::shell) fn extra_tiles(&mut self, ui: &mut Ui, area: Rect, top: f32) {
        let width = (area.width() - 8.0) / 2.0;
        for (index, (id, sign)) in self.tiles_of_extras().into_iter().enumerate() {
            let corner = vec2((width + 8.0) * (index % 2) as f32, 8.0 + TILE * (index / 2) as f32);
            let place = self.turn(area, rect(area.min.x + corner.x, top + corner.y, width, 52.0));
            let (r, color) = tile(ui, ("extra", &id), place, sign.on);
            is_a(ui, &r, Role::Switch, |node| node.toggled(sign.on));
            let icon = self.turn(place, rect(place.min.x + 12.0, place.min.y + 17.0, 18.0, 18.0));
            if !self.show_extra_sign(ui, &id, icon, &sign.icon, color) {
                show_drawing(ui, icon.expand(3.0), "extensions");
            }
            let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
            let text = |top: f32, high: f32| rect(place.min.x + 42.0, place.min.y + top, width - 50.0, high);
            if sign.state.is_empty() {
                self.label(ui, self.turn(place, text(0.0, 52.0)), &sign.text, bold, color);
            } else {
                self.label(ui, self.turn(place, text(7.0, 19.0)), &sign.text, bold, color);
                let small = TextStyle::new(12.0).max_lines(1);
                self.label(ui, self.turn(place, text(26.0, 19.0)), &sign.state, small, color);
            }
            if r.clicked {
                self.use_extra(&id, &json!({ "type": "click", "place": "tile", "id": "", "button": "left" }));
            }
        }
    }

    // ---- The view that opens

    /// Opens at a place of the desktop, or beside the bar: then the height is below 0, and the other number says
    /// where along it.
    pub(in crate::shell) fn open_popup(&mut self, popup: Popup, at: Vec2) {
        // One takes the place of another.
        if let Some(Popup::Of(old)) = self.extras.popup.clone().filter(|_| self.open == Some(View::Extra))
            && self.extras.running.contains_key(&old)
        {
            self.tell_extra(&old, &json!({ "type": "closed" }));
        }
        if let Popup::Of(id) = &popup {
            let id = id.clone();
            self.tell_extra(&id, &json!({ "type": "opened" }));
        }
        self.extras.popup = Some(popup);
        self.extras.at = at;
        self.extras.height = 0.0;
        self.open = Some(View::Extra);
        self.moved = true;
    }

    /// It was closed, in whatever way: the extension hears of it once.
    pub(super) fn follow_popup(&mut self) {
        if self.open == Some(View::Extra) {
            self.extras.was_open = self.extras.popup.clone();
            if self.extras.popup.is_none() {
                self.open = None;
            }
        } else if let Some(Popup::Of(id)) = self.extras.was_open.take()
            && self.extras.running.contains_key(&id)
        {
            self.tell_extra(&id, &json!({ "type": "closed" }));
        }
    }

    pub(in crate::shell) fn popup_size(&self) -> (f32, f32) {
        let width = if let Some(Popup::Of(_)) = self.extras.popup { VIEW } else { MENU };
        let height = if self.extras.height > 0.0 { self.extras.height } else { 220.0 };
        (width, height.min(HIGHEST))
    }

    /// Where it stands in the room that the bars leave, for what was opened on the desktop.
    pub(in crate::shell) fn popup_at(&self) -> Option<(f32, f32)> {
        if self.extras.at.y < 0.0 {
            return None;
        }
        let (width, height) = self.size(View::Extra);
        let most = self.room_of(self.bars.used) - vec2(width as f32, height as f32);
        let at = self.extras.at - Vec2::splat(MARGIN);
        Some((at.x.clamp(0.0, most.x.max(0.0)), at.y.clamp(0.0, most.y.max(0.0))))
    }

    pub(in crate::shell) fn name_of_popup(&self) -> String {
        match &self.extras.popup {
            Some(Popup::Of(id)) => self.extra(id).map_or(id, |manifest| &manifest.name).to_string(),
            Some(Popup::Thing(id)) => self.name_of_thing(*id),
            Some(Popup::Files(_)) => self.say(Word::Extensions).to_string(),
            None => String::new(),
        }
    }

    pub(in crate::shell) fn show_extra(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let height = match self.extras.popup.clone() {
            None => return,
            Some(Popup::Of(id)) => self.show_view(ui, area, &id),
            Some(Popup::Files(files)) => self.show_file_actions(ui, area, files),
            Some(Popup::Thing(id)) => self.show_thing_menu(ui, area, id),
        };
        tidy_images(ui);
        // The surface is as high as what stands in it, up to a point.
        let height = (height + 32.0).min(HIGHEST).round();
        if self.extras.height != height {
            self.extras.height = height;
            self.extras.resized = true;
        }
    }

    /// The name of a view, and a button at its end, with the name of that.
    pub(in crate::shell) fn popup_head(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        title: &str,
        button: Option<(Icon, Word)>,
    ) -> bool {
        let color = ui.surface.text();
        let end = if button.is_some() { 44.0 } else { 0.0 };
        let place = rect(area.min.x + 4.0, area.min.y, area.width() - end - 4.0, 32.0);
        let bold = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, self.turn(area, place), title, bold, color);
        let Some((icon, word)) = button else { return false };
        let place = self.turn(area, rect(area.max.x - 34.0, area.min.y - 1.0, 34.0, 34.0));
        let r = spot(ui, "head", place, false);
        named(ui, &r, self.say(word));
        ui.painter().icon(place.center(), 18.0, icon, color);
        r.clicked
    }

    fn show_view(&mut self, ui: &mut Ui, area: Rect, id: &str) -> f32 {
        let board = self.extras.shown.get(id).and_then(|shown| shown.view.clone()).unwrap_or_default();
        self.extra_head(ui, rect(area.min.x, area.min.y, area.width(), 34.0), id, &board.title);
        if self.popup_head(ui, area, "", Some((icons::GEAR, Word::Settings))) {
            self.show_settings(Page::Extensions);
            self.extras.page = Some(id.to_string());
            return self.extras.height - 32.0;
        }
        let body = Rect::from_min_max(vec2(area.min.x, area.min.y + HEAD), area.max);
        HEAD + self.show_extra_rows(ui, body, id, "view", &board.rows)
    }

    fn show_file_actions(&mut self, ui: &mut Ui, area: Rect, files: Vec<PathBuf>) -> f32 {
        let first = files.first().and_then(|file| file.file_name()).unwrap_or_default().to_string_lossy();
        let name = match files.len() {
            0 | 1 => first.into_owned(),
            count => desk::filled(self.say(Word::AndMore), &[&first, &(count - 1).to_string()]),
        };
        self.popup_head(ui, area, &name, None);
        let color = ui.surface.text();
        let actions = self.actions_for(&files);
        let mut top = area.min.y + HEAD - 6.0;
        for (index, (id, action)) in actions.iter().enumerate() {
            let place = rect(area.min.x, top, area.width(), LINE - 2.0);
            let r = spot(ui, ("action", index), place, false);
            is_a(ui, &r, Role::MenuItem, |node| node);
            let icon = self.turn(place, rect(place.min.x + 10.0, place.min.y + 9.0, 20.0, 20.0));
            if !self.show_extra_sign(ui, id, icon, &action.icon, color) {
                show_drawing(ui, icon, "extensions");
            }
            let text = rect(place.min.x + 42.0, place.min.y, place.width() - 50.0, place.height());
            self.label(ui, self.turn(place, text), &action.name, TextStyle::new(13.5).max_lines(1), color);
            if r.clicked {
                self.open = None;
                self.do_with_files(id, &action.id, files.clone());
            }
            top += LINE;
        }
        top - area.min.y
    }

    /// Rows of an extension in this place, which are rolled if they are higher. Tells how high all of them are.
    pub(in crate::shell) fn show_extra_rows(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        id: &str,
        place: &'static str,
        rows: &[Line],
    ) -> f32 {
        let width = area.width();
        let is_long = heights(ui, rows, width) > area.height() + 1.0;
        // The bar for scrolling stands beside them.
        let width = if is_long { width - 10.0 } else { width };
        let height = heights(ui, rows, width);
        let mut events = Vec::new();
        ui.at(Id::new(("rows", id)), area, |ui| {
            let mut show = |ui: &mut Ui| {
                let all = ui.allocate(vec2(ui.available_width(), height));
                let all = rect(all.min.x, all.min.y, width, height);
                self.show_extra_lines(ui, all, id, rows, &mut events, "");
            };
            if is_long { roll(ui, &Scroll::vertical(), area.height(), show) } else { show(ui) }
        });
        for (row, value) in events {
            self.change_line(id, place, &row, value);
        }
        height
    }

    /// Something was clicked, if there is no value, or has another value now.
    fn change_line(&mut self, id: &str, place: &str, row: &str, value: Option<(Value, bool)>) {
        let Some((value, is_slow)) = value else {
            let event = json!({ "type": "click", "place": place, "id": row, "button": "left" });
            return self.use_extra(id, &event);
        };
        let event = json!({ "type": "change", "place": place, "id": row, "value": value });
        let Some(shown) = self.extras.shown.get_mut(id) else { return };
        // It stands there at once, and not only when the extension has answered.
        for board in [&mut shown.view, &mut shown.desktop].into_iter().flatten() {
            set_line(&mut board.rows, row, &value);
        }
        if is_slow {
            // A slider moves with every frame.
            let due = shown
                .waiting
                .take()
                .map_or_else(|| Instant::now() + Duration::from_millis(100), |(due, _)| due);
            shown.waiting = Some((due, event));
            shown.use_now();
        } else {
            self.use_extra(id, &event);
        }
    }

    fn show_extra_lines(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        id: &str,
        rows: &[Line],
        events: &mut Events,
        above: &str,
    ) {
        let mut top = area.min.y;
        for (index, row) in rows.iter().enumerate() {
            let high = height_of(ui, row, area.width());
            let place = rect(area.min.x, top, area.width(), high);
            top += high + GAP;
            // What nobody sees costs nothing.
            if place.max.y < ui.clip().min.y - 50.0 || place.min.y > ui.clip().max.y + 50.0 {
                continue;
            }
            let name = format!("{above}{index}");
            if let Line::List(rows) = row {
                let ground = ui.surface.fill().fade(0.5);
                ui.painter().fill(place, 12.0, ground);
                self.show_extra_lines(ui, place.shrink(6.0), id, rows, events, &format!("{name}."));
            } else {
                self.show_extra_line(ui, place, id, row, &name, events);
            }
        }
    }

    fn show_extra_line(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        id: &str,
        row: &Line,
        name: &str,
        events: &mut Events,
    ) {
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let usual = TextStyle::new(13.5).max_lines(1);
        let bold = usual.weight(Weight::Bold);
        let inner = inner_of(place);
        if let Some(words) = words_of(row) {
            let own = ui.name(("words", name));
            if matches!(row, Line::Title(_)) {
                told::tell(ui, (own, place), Role::Heading, &words, |node| node);
            } else {
                told::passage_of(ui, own, place, &words);
            }
        }
        match row {
            Line::Title(text) => self.write(ui, inner, text, bold, color),
            Line::Text(text, ink, is_bold) => {
                let color = match ink {
                    Ink::Usual => color,
                    Ink::Quiet => quiet,
                    Ink::Accent => accent,
                    Ink::Danger => ui.ctx.theme.danger,
                };
                self.write(ui, inner, text, long_style(*is_bold), color);
            }
            Line::Value { icon, text, note } => self.show_large_value(ui, place, id, (icon, text, note)),
            Line::Item { .. } => self.show_item(ui, place, id, row, name, events),
            Line::Buttons(buttons) => self.show_button_row(ui, place, id, buttons, name, events),
            Line::Switch { .. } | Line::Slider { .. } | Line::Choice { .. } | Line::Field { .. } => {
                self.show_control(ui, place, id, row, name, events);
            }
            Line::Picture { file, .. } => {
                let picture = self.extras.shown.get(id).and_then(|shown| shown.pictures.get(file)?.clone());
                if let Some(pixels) = picture
                    && let Some(image) = image_of(ui, &format!("{id}/{file}"), &pixels)
                {
                    ui.painter().image(within(place, (pixels.0, pixels.1)), 8.0, image);
                }
            }
            Line::Progress { text, value } => {
                self.write(ui, rect(inner.min.x, inner.min.y, inner.width(), 20.0), text, usual, color);
                let top = if text.is_empty() { place.center().y - 4.0 } else { place.min.y + 26.0 };
                let bar = rect(inner.min.x, top, inner.width(), 8.0);
                let ground = ui.surface.strong_fill();
                ui.painter().fill(bar, 4.0, ground);
                let full = rect(bar.min.x, bar.min.y, (bar.width() * value).max(8.0), 8.0);
                ui.painter().fill(self.turn(bar, full), 4.0, accent);
            }
            Line::Divider => {
                let line = ui.surface.separator();
                ui.painter().line(
                    vec2(inner.min.x, place.center().y),
                    vec2(inner.max.x, place.center().y),
                    1.0,
                    line,
                );
            }
            Line::List(_) => {}
        }
    }

    /// A line with which the person chooses or types something.
    fn show_control(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        id: &str,
        row: &Line,
        name: &str,
        events: &mut Events,
    ) {
        let color = ui.surface.text();
        let usual = TextStyle::new(13.5).max_lines(1);
        let inner = inner_of(place);
        match row {
            Line::Switch { id: own, text, on } => {
                let r = spot(ui, ("switch", name), place, false);
                let line = rect(place.min.x + 10.0, place.min.y, place.width() - 74.0, place.height());
                self.write(ui, self.turn(place, line), text, usual, color);
                let end = self.turn(place, rect(place.max.x - 54.0, place.center().y - 12.0, 44.0, 24.0));
                self.show_switch(ui, r.id, end, *on);
                is_a(ui, &r, Role::Switch, |node| node.toggled(*on));
                if r.clicked {
                    events.push((own.clone(), Some((Value::from(!on), false))));
                }
            }
            Line::Slider { id: own, text, least, most, value } => {
                let top = if text.is_empty() { 0.0 } else { 22.0 };
                self.write(ui, rect(inner.min.x, inner.min.y, inner.width(), 22.0), text, usual, color);
                let before = ((value - least) / (most - least)) as f32;
                let mut now = before;
                let line = rect(inner.min.x + 4.0, inner.min.y + top, inner.width() - 8.0, 32.0);
                let id = Id::new(("slider", id, name));
                ui.at(id, line, |ui| ui.add(Slider::new(text.as_str(), &mut now, 0.0..=1.0)));
                if now != before {
                    let value = least + (most - least) * f64::from(now);
                    events.push((own.clone(), Some((Value::from(value), true))));
                }
            }
            Line::Choice { id: own, text, choices, value } => {
                let mut top = inner.min.y;
                if !text.is_empty() {
                    self.write(ui, rect(inner.min.x, top, inner.width(), 24.0), text, usual, color);
                    top += 26.0;
                }
                for (line, part) in choices.chunks(BESIDE).enumerate() {
                    let words: Vec<_> =
                        part.iter().map(|(known, label)| (label.clone(), known == value)).collect();
                    let line_place = rect(place.min.x, top, place.width(), 34.0);
                    if let Some(index) = self.one_of(ui, line_place, (name, line), &words) {
                        events.push((own.clone(), Some((Value::from(part[index].0.clone()), false))));
                    }
                    top += 40.0;
                }
            }
            Line::Field { id: own, hint, .. } => {
                let fields = self.extras.shown.get_mut(id).map(|shown| &mut shown.fields);
                let Some((_, typed)) = fields.and_then(|fields| fields.get_mut(own)) else { return };
                let mut entered = false;
                ui.at(Id::new(("field", id, own)), place, |ui| {
                    ui.surface.glass = true;
                    // Its sign, and letters that everybody can read, are never those of our question for a password.
                    let field = TextField::new(hint, typed).icon(icons::PENCIL).max_length(200);
                    let field = ui.add(field.width(place.width()));
                    entered = field.submitted(ui);
                });
                if entered {
                    events.push((own.clone(), Some((Value::from(typed.clone()), false))));
                }
            }
            _ => {}
        }
    }

    /// A line with a sign, two texts and something at its end, which can be a button as a whole.
    fn show_item(&mut self, ui: &mut Ui, place: Rect, id: &str, row: &Line, name: &str, events: &mut Events) {
        let Line::Item { id: own, icon, title, text, end, on } = row else { return };
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let usual = TextStyle::new(13.5).max_lines(1);
        if !own.is_empty() {
            let r = spot(ui, ("item", name), place, *on);
            named(ui, &r, &[&title[..], text, end].join(" "));
            if r.clicked {
                events.push((own.clone(), None));
            }
        } else if *on {
            ui.painter().fill(place, 10.0, self.tint());
        }
        let mut left = place.min.x + 10.0;
        if !icon.is_empty() {
            let sign = rect(left, place.center().y - 11.0, 22.0, 22.0);
            self.show_extra_sign(ui, id, self.turn(place, sign), icon, color);
            left += 34.0;
        }
        let small = TextStyle::new(12.0).max_lines(1);
        let wide = if end.is_empty() { 0.0 } else { width_of(ui, end, &usual, place.width() * 0.45) };
        let line = rect(place.max.x - 10.0 - wide, place.min.y, wide, place.height());
        write(ui, self.turn(place, line), end, usual, if title.is_empty() { color } else { quiet }, 0.5);
        let room = place.max.x - 18.0 - wide - left;
        let line = |top: f32, high: f32| self.turn(place, rect(left, place.min.y + top, room, high));
        if text.is_empty() || title.is_empty() {
            let text = if title.is_empty() { text } else { title };
            self.write(ui, line(0.0, place.height()), text, usual, color);
        } else {
            self.write(ui, line(5.0, 19.0), title, usual, color);
            self.write(ui, line(24.0, 18.0), text, small, quiet);
        }
    }

    /// Buttons beside each other, each as wide as it needs to be if there is room.
    fn show_button_row(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        id: &str,
        buttons: &[Button],
        name: &str,
        events: &mut Events,
    ) {
        let part = (place.width() + 6.0) / buttons.len().max(1) as f32 - 6.0;
        let needs: Vec<f32> = buttons.iter().map(|button| need_of(ui, button)).collect();
        let mut left = place.min.x;
        for (index, (button, width)) in buttons.iter().zip(share_width(&needs, part)).enumerate() {
            let own = self.turn(place, rect(left, place.min.y, width, place.height()));
            left += width + 6.0;
            let (r, ink) = tile(ui, ("button", name, index), own, button.strong);
            let text = need_of(ui, button) - 24.0;
            let sign = if button.icon.is_empty() { 0.0 } else { 18.0 };
            let gap = if sign > 0.0 && !button.text.is_empty() { 8.0 } else { 0.0 };
            let start = own.min.x + ((width - text) / 2.0).max(8.0);
            let place = self.turn(own, rect(start, own.center().y - 9.0, sign, sign));
            self.show_extra_sign(ui, id, place, &button.icon, ink);
            let room = own.max.x - 6.0 - (start + sign + gap);
            let line = rect(start + sign + gap, own.min.y, room, own.height());
            self.label(ui, self.turn(own, line), &button.text, TextStyle::new(13.0).max_lines(1), ink);
            let words = if button.text.is_empty() { &button.icon } else { &button.text };
            named(ui, &r, words);
            if r.clicked {
                events.push((button.id.clone(), None));
            }
        }
    }

    /// One large number or word in the middle, with a sign before it and a note below.
    fn show_large_value(&self, ui: &mut Ui, place: Rect, id: &str, (icon, text, note): (&str, &str, &str)) {
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let large = TextStyle::new(30.0).weight(Weight::Bold).max_lines(1);
        let wide = width_of(ui, text, &large, place.width() - 60.0);
        let sign = if icon.is_empty() { 0.0 } else { 50.0 };
        let left = place.min.x + (place.width() - wide - sign) / 2.0;
        let high = if note.is_empty() { place.height() } else { 44.0 };
        let icon_place = rect(left, place.min.y + high / 2.0 - 19.0, 38.0, 38.0);
        self.show_extra_sign(ui, id, self.turn(place, icon_place), icon, accent);
        let line = self.turn(place, rect(left + sign, place.min.y, wide, high));
        write(ui, line, text, large, color, 0.5);
        let line = rect(place.min.x, place.min.y + 46.0, place.width(), 20.0);
        write(ui, line, note, TextStyle::new(13.0).max_lines(1), quiet, 0.5);
    }
}

/// The identifier of a row, and its new value, with whether it comes many times in a second.
type Events = Vec<(String, Option<(Value, bool)>)>;

/// So many choices stand beside each other.
const BESIDE: usize = 3;

/// A little away from the edge, where the ground of a button begins.
fn inner_of(place: Rect) -> Rect {
    rect(place.min.x + 4.0, place.min.y, place.width() - 8.0, place.height())
}

fn text_style() -> TextStyle {
    TextStyle::new(13.5).max_lines(1)
}

fn long_style(is_bold: bool) -> TextStyle {
    let style = TextStyle::new(13.5);
    if is_bold { style.weight(Weight::Bold) } else { style }
}

/// How wide a button is with all that stands on it.
fn need_of(ui: &mut Ui, button: &Button) -> f32 {
    let text = width_of(ui, &button.text, &TextStyle::new(13.0).max_lines(1), 400.0);
    let sign = if button.icon.is_empty() { 0.0 } else { 18.0 };
    text + sign + if sign > 0.0 && text > 0.0 { 8.0 } else { 0.0 } + 24.0
}

/// What a reader says about a row that is only read.
fn words_of(row: &Line) -> Option<String> {
    Some(match row {
        Line::Title(text) | Line::Text(text, ..) => text.clone(),
        Line::Value { text, note, .. } => format!("{text} {note}"),
        Line::Item { id, title, text, end, .. } if id.is_empty() => format!("{title} {text} {end}"),
        Line::Progress { text, value } => format!("{text} {:.0} %", value * 100.0),
        _ => return None,
    })
}

fn heights(ui: &mut Ui, rows: &[Line], width: f32) -> f32 {
    let all: f32 = rows.iter().map(|row| height_of(ui, row, width) + GAP).sum();
    (all - GAP).max(0.0)
}

fn height_of(ui: &mut Ui, row: &Line, width: f32) -> f32 {
    match row {
        Line::Title(_) => 28.0,
        Line::Text(text, _, is_bold) => {
            let text = with_its_number(text);
            ui.ctx.text.layout(&text, &long_style(*is_bold), Some((width - 8.0).max(10.0))).size.y.max(18.0)
                + 4.0
        }
        Line::Value { note, .. } => {
            if note.is_empty() {
                46.0
            } else {
                68.0
            }
        }
        Line::Item { title, text, .. } => {
            if title.is_empty() || text.is_empty() {
                38.0
            } else {
                48.0
            }
        }
        Line::Buttons(_) => 36.0,
        Line::Switch { .. } => LINE,
        Line::Slider { text, .. } => {
            if text.is_empty() {
                32.0
            } else {
                54.0
            }
        }
        Line::Choice { text, choices, .. } => {
            let lines = choices.len().div_ceil(BESIDE) as f32;
            lines * 40.0 - 6.0 + if text.is_empty() { 0.0 } else { 26.0 }
        }
        Line::Field { .. } => 36.0,
        Line::Picture { height, .. } => *height,
        Line::Progress { text, .. } => {
            if text.is_empty() {
                20.0
            } else {
                40.0
            }
        }
        Line::Divider => 9.0,
        Line::List(rows) => heights(ui, rows, width - 12.0) + 12.0,
    }
}

fn set_line(rows: &mut [Line], wanted: &str, new: &Value) {
    for row in rows {
        match row {
            Line::Switch { id, on, .. } if id == wanted => *on = new == true,
            Line::Slider { id, value, .. } if id == wanted => *value = new.as_f64().unwrap_or(*value),
            Line::Choice { id, value, .. } if id == wanted => {
                *value = new.as_str().unwrap_or_default().to_string()
            }
            Line::List(rows) => set_line(rows, wanted, new),
            _ => {}
        }
    }
}
