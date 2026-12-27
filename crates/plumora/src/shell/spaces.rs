//! The workspaces in the overview: to go to one, to name one, and to have more or fewer of them.

use super::*;
use crate::style::space_name;

const HEIGHT: f32 = 56.0;
const LEAST: f32 = 92.0;
const WIDEST: f32 = 230.0;
const BETWEEN: f32 = 10.0;
/// The room for a button on a tile.
const SIDE: f32 = 32.0;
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
        let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
        let mut needs = Vec::new();
        for space in &spaces {
            let sides = if space.active { 2.0 * SIDE } else { 0.0 };
            let is_named = self.naming.as_ref().is_some_and(|naming| naming.0 == space.number);
            let need = width_of(ui, &space.name, &bold, WIDEST) + 28.0 + sides;
            needs.push(if is_named { WIDEST } else { need.clamp(LEAST, WIDEST) });
        }
        let more = if count < MOST { HEIGHT + BETWEEN } else { 0.0 };
        let gaps = BETWEEN * (spaces.len() - 1) as f32;
        let free = screen.width() - 48.0 - more - gaps;
        if needs.iter().sum::<f32>() > free {
            needs = share_width(&needs, free / spaces.len() as f32);
        }
        let width = needs.iter().sum::<f32>() + gaps + more;
        let row = rect(screen.center().x - width / 2.0, top, width, HEIGHT);
        group(ui, row, self.say(Word::SpacesPage));
        let mut left = row.min.x;
        for (space, width) in spaces.iter().zip(needs) {
            let place = self.turn(row, rect(left, top, width, HEIGHT));
            left += width + BETWEEN;
            self.space_tile(ui, place, space, (bold, ground), spaces.len() > 1);
        }
        if more > 0.0 {
            let place = self.turn(row, rect(left, top, HEIGHT, HEIGHT));
            ui.painter().fill(place, 12.0, ground);
            let r = spot(ui, "more spaces", place, false);
            let color = ui.surface.text();
            ui.painter().icon(place.center(), 20.0, icons::PLUS, color);
            self.explain(ui, &r, place, Word::AddSpace);
            if r.clicked {
                self.style.spaces = count + 1;
                self.keep_spaces(Duration::ZERO);
            }
        }
        top + HEIGHT + 24.0
    }

    fn space_tile(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        space: &Space,
        (bold, ground): (TextStyle, Color),
        can_go: bool,
    ) {
        if self.naming.as_ref().is_some_and(|naming| naming.0 == space.number) {
            return self.name_space(ui, place, space, ground);
        }
        let accent = ui.ctx.theme.accent;
        ui.painter().fill(place, 12.0, if space.active { accent } else { ground });
        let r = spot(ui, ("space", space.number), place, false);
        is_a(ui, &r, Role::Tab, |node| node.selected(space.active));
        let ink = if space.active { accent.contrasting() } else { ui.surface.text() };
        if !space.active {
            write(ui, place.shrink(6.0), &space.name, bold, ink, 0.5);
            if r.clicked {
                self.wishes.push(Wish::Go(space.screen, space.number));
            }
            return;
        }
        // The one that is seen can be named and taken away.
        let middle = rect(place.min.x + SIDE, place.min.y, place.width() - 2.0 * SIDE, HEIGHT);
        write(ui, middle, &space.name, bold, ink, 0.5);
        let button = |left: f32| rect(place.min.x + left, place.center().y - 14.0, 28.0, 28.0);
        let pencil = self.turn(place, button(3.0));
        let pen = spot(ui, ("name space", space.number), pencil, false);
        named(ui, &pen, self.say(Word::Rename));
        ui.painter().icon(pencil.center(), 15.0, icons::PENCIL, ink);
        if pen.clicked || r.clicked {
            let name = self.style.space_names.get(space.number as usize - 1).cloned();
            self.naming = Some((space.number, name.unwrap_or_default(), true));
        }
        if can_go {
            let cross = self.turn(place, button(place.width() - 31.0));
            let gone = spot(ui, ("remove space", space.number), cross, false);
            ui.painter().icon(cross.center(), 15.0, icons::CLOSE, ink);
            self.explain(ui, &gone, cross, Word::RemoveSpace);
            if gone.clicked {
                self.remove_space(space);
            }
        }
    }

    /// What a sign does, below it while the pointer is there.
    fn explain(&self, ui: &mut Ui, r: &Response, place: Rect, word: Word) {
        named(ui, r, self.say(word));
        if r.hovered {
            let quiet = ui.surface.secondary();
            let below = Rect::from_center_size(vec2(place.center().x, place.max.y + 24.0), vec2(320.0, 20.0));
            let below = if place.height() < HEIGHT { below } else { below.translate(vec2(0.0, -14.0)) };
            write(ui, below, self.say(word), TextStyle::new(12.5).max_lines(1), quiet, 0.5);
        }
    }

    /// The field for a new name, until Enter or the check.
    fn name_space(&mut self, ui: &mut Ui, place: Rect, space: &Space, ground: Color) {
        let accent = ui.ctx.theme.accent;
        ui.painter().fill(place, 12.0, ground);
        ui.painter().stroke(place, 12.0, 2.0, accent);
        let number = space.number.to_string();
        let field = rect(place.min.x + 8.0, place.min.y + 10.0, place.width() - 52.0, 36.0);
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
        let check = self.turn(place, rect(place.max.x - 40.0, place.center().y - 16.0, 32.0, 32.0));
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
