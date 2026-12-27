//! Rows of the pages for extensions and for things on the desktop, which look like those of the settings but
//! are not known before.

use super::*;
use alovira::access::{AccessNode, Role};

pub(super) const ROW: f32 = 52.0;
const GAP: f32 = 12.0;

/// What a screen reader says about something that is drawn here.
pub(super) fn told(ui: &mut Ui, id: Id, role: Role, place: Rect, name: &str) {
    ui.describe(|| AccessNode::new(id, role, place, name));
}

/// Goes down a page, row by row.
pub(super) struct Column {
    /// All of it, as wide as the rows.
    area: Rect,
    top: f32,
    /// Whether a line stands before the next row.
    is_first: bool,
}

/// What a row begins with.
pub(super) enum Sign<'a> {
    None,
    Icon(Icon),
    Drawing(&'static str),
    App(&'a App),
    /// The picture of this extension.
    Extension(&'a str),
}

impl Column {
    /// The bar for scrolling stands beside it.
    pub fn new(area: Rect) -> Self {
        let area = rect(area.min.x, area.min.y, area.width() - 10.0, area.height());
        Self { area, top: area.min.y, is_first: true }
    }

    /// The ground of the next rows, which are so high together.
    pub fn card(&mut self, ui: &mut Ui, high: f32) {
        if self.top > self.area.min.y {
            self.top += GAP;
        }
        let ground = ui.surface.fill().fade(0.5);
        ui.painter().fill(rect(self.area.min.x, self.top, self.area.width(), high), 14.0, ground);
        self.is_first = true;
    }

    pub fn row(&mut self, ui: &mut Ui, high: f32) -> Rect {
        if !std::mem::replace(&mut self.is_first, false) {
            let line = ui.surface.separator();
            let (left, right) = (self.area.min.x + 16.0, self.area.max.x - 16.0);
            ui.painter().line(vec2(left, self.top), vec2(right, self.top), 1.0, line);
        }
        self.place(high)
    }

    /// The next room without anything in it.
    pub fn place(&mut self, high: f32) -> Rect {
        let place = rect(self.area.min.x, self.top, self.area.width(), high);
        self.top += high;
        place
    }

    pub fn space(&mut self, high: f32) {
        self.top += high;
    }

    /// Text below a card, as high as it needs.
    pub fn text(&mut self, shell: &Shell, ui: &mut Ui, text: &str, color: Color) {
        let style = TextStyle::new(12.5);
        let width = self.area.width() - 32.0;
        let high = ui.ctx.text.layout(text, &style, Some(width)).size.y.ceil();
        let place = self.place(high + 12.0);
        let place = rect(place.min.x + 16.0, place.min.y + 6.0, width, high);
        shell.write(ui, place, text, style, color);
    }

    pub fn title(&mut self, shell: &Shell, ui: &mut Ui, text: &str) {
        self.space(if self.top > self.area.min.y { 10.0 } else { 0.0 });
        let place = self.place(28.0);
        let color = ui.surface.secondary();
        let bold = TextStyle::new(12.5).weight(Weight::Bold).max_lines(1);
        shell.write(ui, rect(place.min.x + 6.0, place.min.y, place.width() - 12.0, 24.0), text, bold, color);
    }

    /// Tells the page how high it is.
    pub fn end(self, ui: &mut Ui) {
        ui.reserve(vec2(self.area.width() + 10.0, self.top - self.area.min.y + 4.0));
    }
}

impl Shell {
    fn show_row_sign(&self, ui: &mut Ui, row: Rect, sign: &Sign) -> f32 {
        let place = self.turn(row, rect(row.min.x + 14.0, row.center().y - 15.0, 30.0, 30.0));
        let color = ui.surface.text();
        match sign {
            Sign::None => return 16.0,
            Sign::Icon(icon) => ui.painter().icon(place.center(), 20.0, *icon, color),
            Sign::Drawing(name) => show_drawing(ui, place, name),
            Sign::App(app) => show_icon(ui, place, app),
            Sign::Extension(id) => self.show_face(ui, id, place),
        }
        58.0
    }

    /// The name of a row and what there is to say about it below, up to the room at its end.
    pub(super) fn row_text(&self, ui: &mut Ui, row: Rect, sign: &Sign, (name, note): (&str, &str), end: f32) {
        let left = self.show_row_sign(ui, row, sign);
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let line = |top: f32, high: f32| {
            self.turn(row, rect(row.min.x + left, row.min.y + top, row.width() - left - end - 8.0, high))
        };
        let usual = TextStyle::new(13.5);
        if note.is_empty() {
            self.write(ui, line(0.0, row.height()), name, usual.max_lines(2), color);
        } else {
            self.label(ui, line(row.height() / 2.0 - 20.0, 20.0), name, usual.max_lines(1), color);
            let small = TextStyle::new(12.0).max_lines(1);
            self.write(ui, line(row.height() / 2.0, 18.0), note, small, quiet);
        }
    }

    /// A row that leads somewhere.
    pub(super) fn way_row(
        &self,
        ui: &mut Ui,
        row: Rect,
        id: impl std::hash::Hash,
        sign: &Sign,
        (name, note, state): (&str, &str, &str),
    ) -> bool {
        let r = spot(ui, id, row, false);
        let quiet = ui.surface.secondary();
        let style = TextStyle::new(13.0).max_lines(1);
        let wide = if state.is_empty() { 0.0 } else { width_of(ui, state, &style, row.width() * 0.4) };
        self.row_text(ui, row, sign, (name, note), wide + 40.0);
        let place = self.turn(row, rect(row.max.x - 40.0 - wide, row.min.y, wide, row.height()));
        write(ui, place, state, style, quiet, 0.5);
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        let place = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height()));
        let color = ui.surface.text();
        ui.painter().icon(place.center(), 16.0, way, color);
        ui.describe(|| AccessNode::new(r.id, Role::Button, row, name));
        r.clicked
    }

    pub(super) fn switch_row(
        &self,
        ui: &mut Ui,
        row: Rect,
        id: impl std::hash::Hash,
        sign: &Sign,
        (name, note, on): (&str, &str, bool),
    ) -> bool {
        let r = spot(ui, id, row, false);
        self.row_text(ui, row, sign, (name, note), 60.0);
        let place = self.turn(row, rect(row.max.x - 58.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, place, on);
        ui.describe(|| AccessNode::new(r.id, Role::Switch, row, name).toggled(on));
        r.clicked
    }

    /// A few words side by side at the end of a row, of which one is on.
    pub(super) fn pick_row(
        &self,
        ui: &mut Ui,
        row: Rect,
        id: impl std::hash::Hash + Copy,
        name: &str,
        choices: &[(String, bool)],
    ) -> Option<usize> {
        let end = self.name_of(ui, row, name);
        self.one_of(ui, end, id, choices)
    }

    /// A button across a row, for something that is done at once.
    pub(super) fn deed_row(
        &self,
        ui: &mut Ui,
        row: Rect,
        id: impl std::hash::Hash,
        icon: Icon,
        name: &str,
    ) -> bool {
        let r = spot(ui, id, row, false);
        self.row_text(ui, row, &Sign::Icon(icon), (name, ""), 0.0);
        ui.describe(|| AccessNode::new(r.id, Role::Button, row, name));
        r.clicked
    }

    /// A line to type in at the end of a row. Whether it was changed.
    pub(super) fn field_row(
        &self,
        ui: &mut Ui,
        row: Rect,
        id: impl std::hash::Hash,
        name: &str,
        hint: &str,
        text: &mut String,
    ) -> bool {
        let end = self.name_of(ui, row, name);
        let place = rect(end.min.x, row.center().y - 17.0, end.width(), 34.0);
        let mut changed = false;
        ui.at(Id::new(id), place, |ui| {
            ui.surface.glass = true;
            changed =
                ui.add(TextField::new(hint, text).name(name).max_length(200).width(place.width())).changed;
        });
        changed
    }
}
