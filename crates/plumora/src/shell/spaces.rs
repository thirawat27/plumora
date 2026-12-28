//! The workspaces in the overview: to go to one, to name one, and to have more or fewer of them.

use super::*;
use crate::style::space_name;

/// One rail holds them all, with an edge around what stands in it.
const HEIGHT: f32 = 54.0;
const EDGE: f32 = 6.0;
const ROUND: f32 = 18.0;
const LEAST: f32 = 72.0;
const WIDEST: f32 = 230.0;
/// How wide one is while its name is written.
const FIELD: f32 = 280.0;
const BETWEEN: f32 = 4.0;
/// The room for a button beside a name.
const SIDE: f32 = 30.0;
const MOST: u32 = 9;

/// How long labwc has to take a workspace away before it hears how many there are.
const MOMENT: Duration = Duration::from_millis(300);

impl Shell {
    /// Shows them in the middle, and tells where what is below them begins.
    pub(super) fn space_tiles(&mut self, ui: &mut Ui, top: f32, ground: Color) -> f32 {
        let screen = ui.ctx.screen();
        let spaces: Vec<Space> = self.spaces_here().cloned().collect();
        // Without a compositor that has them.
        if spaces.is_empty() {
            return top;
        }
        let count = self.style.spaces;
        let bold = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
        let named = self.naming.as_ref().map(|naming| naming.0);
        let mut needs = Vec::new();
        for space in &spaces {
            let sides = if space.active { 2.0 * SIDE + 8.0 } else { 32.0 };
            let need = width_of(ui, &space.name, &bold, WIDEST) + sides;
            needs.push(if named == Some(space.number) { FIELD } else { need.clamp(LEAST, WIDEST) });
        }
        let inside = HEIGHT - 2.0 * EDGE;
        let more = if count < MOST { inside + 2.0 * BETWEEN + 1.0 } else { 0.0 };
        let around = BETWEEN * (spaces.len() - 1) as f32 + more + 2.0 * EDGE;
        let free = screen.width() - 48.0 - around;
        if needs.iter().sum::<f32>() > free {
            needs = share_width(&needs, free / spaces.len() as f32);
        }
        let width = needs.iter().sum::<f32>() + around;
        let row = rect(screen.center().x - width / 2.0, top, width, HEIGHT);
        ui.painter().fill(row, ROUND, ground);
        rim(ui, row, ROUND, self.dark);
        group(ui, row, self.say(Word::SpacesPage));
        let mut left = row.min.x + EDGE;
        let places = needs.iter().map(|width| {
            let place = rect(left, top + EDGE, *width, inside);
            left += width + BETWEEN;
            place
        });
        let places: Vec<Rect> = places.map(|place| self.turn(row, place)).collect();
        // The accent glides to the one that is chosen.
        if let Some(at) = spaces.iter().position(|space| space.active && named != Some(space.number)) {
            let id = Id::new("space seen").with(spaces[at].screen);
            let place =
                if self.still { places[at] } else { ui.ctx.animate_rect(id, places[at], Motion::SMOOTH) };
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(place, ROUND - EDGE, accent);
        }
        for (space, place) in spaces.iter().zip(places) {
            self.space_tile(ui, place, space, bold, spaces.len() > 1);
        }
        if more > 0.0 {
            let color = ui.surface.text();
            let line = self.turn(row, rect(left, top + 17.0, 1.0, HEIGHT - 34.0));
            ui.painter().fill(line, 0.0, color.fade(0.18));
            let place = self.turn(row, rect(left + 1.0 + BETWEEN, top + EDGE, inside, inside));
            let r = spot(ui, "more spaces", place, false);
            ui.painter().icon(place.center(), 18.0, icons::PLUS, color);
            self.explain(ui, &r, place, Word::AddSpace);
            if r.clicked {
                self.style.spaces = count + 1;
                self.keep_spaces(Duration::ZERO);
            }
        }
        top + HEIGHT + 24.0
    }

    fn space_tile(&mut self, ui: &mut Ui, place: Rect, space: &Space, bold: TextStyle, can_go: bool) {
        if self.naming.as_ref().is_some_and(|naming| naming.0 == space.number) {
            return self.name_space(ui, place, space, can_go);
        }
        let r = spot(ui, ("space", space.number), place, false);
        is_a(ui, &r, Role::Tab, |node| node.selected(space.active));
        if !space.active {
            let color = ui.surface.text();
            write(ui, place.shrink(8.0), &space.name, bold.weight(Weight::Medium), color, 0.5);
            if r.clicked {
                self.wishes.push(Wish::Go(space.screen, space.number));
            }
            return;
        }
        // The one that is seen can be named and taken away. Its signs come with the pointer; without one, a
        // touch or Enter opens the field, which has both too.
        let ink = ui.ctx.theme.accent.contrasting();
        let middle = rect(place.min.x + SIDE, place.min.y, place.width() - 2.0 * SIDE, place.height());
        write(ui, middle, &space.name, bold, ink, 0.5);
        let mut rename = r.clicked;
        if ui.ctx.input.pointer.is_some_and(|pointer| place.contains(pointer)) {
            let button = |left: f32| rect(place.min.x + left, place.center().y - 13.0, 26.0, 26.0);
            let pencil = self.turn(place, button(place.width() - 30.0));
            let pen = pointer_spot(ui, ("name space", space.number), pencil, false);
            ui.painter().icon(pencil.center(), 14.0, icons::PENCIL, ink);
            self.explain(ui, &pen, pencil, Word::Rename);
            rename |= pen.clicked;
            if can_go {
                let cross = self.turn(place, button(4.0));
                let gone = pointer_spot(ui, ("remove space", space.number), cross, false);
                ui.painter().icon(cross.center(), 14.0, icons::CLOSE, ink);
                self.explain(ui, &gone, cross, Word::RemoveSpace);
                if gone.clicked {
                    return self.remove_space(space);
                }
            }
        }
        if rename {
            let name = self.style.space_names.get(space.number as usize - 1).cloned();
            self.naming = Some((space.number, name.unwrap_or_default(), true));
        }
    }

    /// What a sign does, below it while the pointer is there.
    fn explain(&self, ui: &mut Ui, r: &Response, place: Rect, word: Word) {
        named(ui, r, self.say(word));
        if r.hovered {
            let quiet = ui.surface.secondary();
            // The signs differ in height, but all stand in the middle of the rail.
            let below = vec2(place.center().x, place.center().y + HEIGHT / 2.0 + 14.0);
            let below = Rect::from_center_size(below, vec2(320.0, 20.0));
            write(ui, below, self.say(word), TextStyle::new(12.5).max_lines(1), quiet, 0.5);
        }
    }

    /// The field for a new name, until Enter or the check. Beside it the workspace can be taken away.
    fn name_space(&mut self, ui: &mut Ui, place: Rect, space: &Space, can_go: bool) {
        let (accent, color) = (ui.ctx.theme.accent, ui.surface.text());
        let number = space.number.to_string();
        let signs = if can_go { 76.0 } else { 40.0 };
        let field = rect(place.min.x + 2.0, place.center().y - 18.0, place.width() - signs, 36.0);
        let field = self.turn(place, field);
        let Some((_, name, is_new)) = &mut self.naming else { return };
        let mut done = false;
        ui.at(Id::new(("space field", space.number)), field, |ui| {
            ui.surface.glass = true;
            let field = ui.add(TextField::new(&number, name).width(field.width()));
            if std::mem::take(is_new) {
                ui.ctx.set_focus(Some(field.id));
            }
            done = field.submitted(ui);
        });
        let sign = |left: f32| rect(place.max.x - left, place.center().y - 16.0, 32.0, 32.0);
        if can_go {
            let bin = self.turn(place, sign(34.0));
            let gone = spot(ui, ("remove space", space.number), bin, false);
            ui.painter().icon(bin.center(), 17.0, icons::TRASH, color);
            self.explain(ui, &gone, bin, Word::RemoveSpace);
            if gone.clicked {
                self.naming = None;
                return self.remove_space(space);
            }
        }
        let check = self.turn(place, sign(signs - 6.0));
        let r = spot(ui, ("name done", space.number), check, false);
        named(ui, &r, self.say(Word::Save));
        ui.painter().icon(check.center(), 18.0, icons::CHECK, accent);
        if done || r.clicked {
            let Some((number, name, _)) = self.naming.take() else { return };
            let index = number as usize - 1;
            let names = &mut self.style.space_names;
            if names.len() <= index {
                names.resize(index + 1, String::new());
            }
            names[index] = space_name(name.trim());
            self.keep_spaces(Duration::ZERO);
        }
    }

    fn remove_space(&mut self, space: &Space) {
        self.wishes.push(Wish::RemoveSpace(space.number));
        let index = space.number as usize - 1;
        if index < self.style.space_names.len() {
            self.style.space_names.remove(index);
        }
        self.style.spaces = self.style.spaces.saturating_sub(1).max(1);
        self.keep_spaces(MOMENT);
    }

    fn keep_spaces(&self, wait: Duration) {
        self.style.keep();
        let (style, dark) = (self.style.clone(), self.dark);
        self.worker.tell("spaces", move || {
            std::thread::sleep(wait);
            style.tell_windows(dark);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_workspace_goes_with_its_name() {
        let mut shell = Shell::default();
        shell.style.space_names = ["a", "b", "c"].map(str::to_string).to_vec();
        shell.remove_space(&Space { number: 2, ..Default::default() });
        assert_eq!((shell.style.spaces, &shell.style.space_names[..]), (3, &["a".into(), "c".into()][..]));
        assert!(matches!(shell.wishes[..], [Wish::RemoveSpace(2)]));
        // Nobody can be without one.
        for _ in 0..5 {
            shell.remove_space(&Space { number: 1, ..Default::default() });
        }
        assert_eq!((shell.style.spaces, shell.style.space_names.len()), (1, 0));
    }
}
