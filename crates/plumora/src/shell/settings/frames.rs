//! The pages for the windows, their title bars and the workspaces.

use super::*;
use crate::style::space_name;
use crate::system::frames::{BUTTONS, Sides, moved, read_sides, usual_sides, write_sides};

/// How high the row with the title bar is, and the bar in it.
pub(super) const TITLE_ROW: f32 = 116.0;
const BAR: f32 = 40.0;
const KNOB: f32 = 34.0;

/// How the buttons look here, in the order of `BUTTONS`. The first one is the icon of a program.
const SIGNS: [Icon; BUTTONS.len()] =
    [icons::APPS, icons::MENU, icons::MINUS, icons::SQUARE, icons::CLOSE, icons::CHEVRONS_UP, icons::PIN];

impl Shell {
    pub(super) fn windows_page(&self, card: Add) {
        card(self.rows([Act::Tiling, Act::Gap]), Some(Word::ArrangedNote));
        card([Page::Titles, Page::Spaces, Page::Gestures].map(Row::Below).into(), None);
        card(self.rows([Act::NewPlace, Act::Snap, Act::Follow]), None);
        card(self.rows([Act::KeepFocus]), Some(Word::KeepFocusNote));
        card(self.rows([Act::Switcher, Act::SwitchAll, Act::SwitchHere, Act::SwitchDelay]), None);
        card(self.rows([Act::Others, Act::Frame, Act::Shadows]), None);
        card(self.rows([Act::Games]), Some(Word::GamesNote));
        card(sheet::STAGE.iter().map(Row::Keys).collect(), Some(Word::StageNote));
    }

    pub(super) fn titles_page(&self, card: Add) {
        card(
            self.row(Act::Buttons).into_iter().chain([Row::TitleBar]).collect(),
            Some(Word::ButtonOrderNote),
        );
        let clicks = [Act::DoubleOnTitle, Act::MiddleOnTitle, Act::RightOnTitle, Act::WheelOnTitle];
        card(self.rows(clicks), None);
        card(self.rows([Act::MoveKey]), Some(Word::MoveKeyNote));
        card(self.rows([Act::Grip]), None);
    }

    pub(super) fn spaces_page(&self, card: Add) {
        let names = (0..self.style.spaces as usize).map(Row::SpaceName);
        card(self.row(Act::Spaces).into_iter().chain(names).collect(), None);
        card(self.rows([Act::BarHere, Act::Round]), Some(Word::StashNote));
        card(self.rows([Act::EachScreen]), Some(Word::EachScreenNote));
        card(self.rows([Act::TurnSpace]), Some(Word::TurnNote));
    }

    /// The buttons as they stand on the windows now.
    fn title_sides(&self) -> Sides {
        read_sides(&self.style.title_buttons).unwrap_or_else(|| usual_sides(self.style.buttons_left))
    }

    /// Nothing is written down as long as it is as usual, so that the choice of a side counts.
    fn set_title_sides(&mut self, sides: &Sides) {
        let usual = *sides == usual_sides(self.style.buttons_left);
        self.style.title_buttons = if usual { String::new() } else { write_sides(sides) };
        self.later(Act::TitleButtons);
    }

    /// A title bar with its buttons. One that is chosen can be moved or taken away, and those that are not
    /// there can be added.
    pub(super) fn title_bar(&mut self, ui: &mut Ui, row: Rect) {
        let sides = self.title_sides();
        let color = ui.surface.text();
        let bar = rect(row.min.x + 16.0, row.min.y + 12.0, row.width() - 32.0, BAR);
        let ground = ui.surface.strong_fill();
        ui.painter().fill(bar, 12.0, ground);
        let title = TextStyle::new(13.5).max_lines(1);
        let room = 3.0 * KNOB * sides[0].len().max(sides[1].len()) as f32;
        let middle = Rect::from_center_size(bar.center(), vec2((bar.width() - room).max(60.0), BAR));
        write(ui, middle, self.say(Word::WindowKeys), title, color, 0.5);
        // The two sides are those of the screen, in every language.
        let mut chosen = self.settings.title_button;
        for (side, buttons) in sides.iter().enumerate() {
            let start =
                if side == 0 { bar.min.x + 4.0 } else { bar.max.x - 4.0 - KNOB * buttons.len() as f32 };
            for (index, button) in buttons.iter().enumerate() {
                let place = rect(start + KNOB * index as f32, bar.min.y + 3.0, KNOB, KNOB);
                if self.title_button(ui, place, *button, chosen == Some(*button)) {
                    chosen = Some(*button);
                }
            }
        }
        self.settings.title_button = chosen;

        let line = rect(bar.min.x, bar.max.y + 10.0, bar.width(), KNOB);
        let there = |button: usize| sides.iter().flatten().any(|known| *known == button);
        if let Some(button) = chosen.filter(|button| there(*button)) {
            let ways = [icons::ARROW_LEFT, icons::ARROW_RIGHT, icons::TRASH];
            for (index, icon) in ways.into_iter().enumerate() {
                let place = rect(line.min.x + (KNOB + 6.0) * index as f32, line.min.y, KNOB, KNOB);
                let (r, ink) = tile(ui, ("title way", index), place, false);
                ui.painter().icon(place.center(), 17.0, icon, ink);
                if r.clicked {
                    let mut new = sides.clone();
                    if index == 2 {
                        new.iter_mut().for_each(|side| side.retain(|known| *known != button));
                        self.settings.title_button = None;
                    } else {
                        new = moved(new, button, index == 1);
                    }
                    self.set_title_sides(&new);
                }
            }
            let name = rect(line.min.x + 3.0 * KNOB + 28.0, line.min.y, line.width() * 0.4, KNOB);
            write(ui, name, self.say(BUTTONS[button].1), TextStyle::new(13.5).max_lines(1), color, 0.0);
        }
        let missing: Vec<usize> = (0..BUTTONS.len()).filter(|button| !there(*button)).collect();
        for (index, button) in missing.iter().rev().enumerate() {
            let left = line.max.x - KNOB - (KNOB + 12.0) * index as f32;
            let place = rect(left, line.min.y, KNOB, KNOB);
            if self.title_button(ui, place, *button, false) {
                let mut new = sides.clone();
                // Beside the title, and on the side with fewer others.
                if self.style.buttons_left {
                    new[1].insert(0, *button)
                } else {
                    new[0].push(*button)
                }
                self.settings.title_button = Some(*button);
                self.set_title_sides(&new);
            }
            let plus = vec2(place.max.x - 5.0, place.min.y + 7.0);
            let accent = ui.ctx.theme.accent;
            ui.painter().icon(plus, 11.0, icons::PLUS, accent);
        }
    }

    fn title_button(&self, ui: &mut Ui, place: Rect, button: usize, on: bool) -> bool {
        let place = place.shrink(2.0);
        let (r, ink) = if on {
            tile(ui, ("title button", button), place, true)
        } else {
            (spot(ui, ("title button", button), place, false), ui.surface.text())
        };
        named(ui, &r, self.say(BUTTONS[button].1));
        ui.painter().icon(place.center(), 16.0, SIGNS[button], ink);
        r.clicked
    }

    /// The number of a workspace, and the name that somebody types for it.
    pub(super) fn space_name_row(&mut self, ui: &mut Ui, row: Rect, index: usize) {
        let number = (index + 1).to_string();
        let end = self.name_of(ui, row, &number);
        let names = &mut self.style.space_names;
        if names.len() <= index {
            names.resize(index + 1, String::new());
        }
        let before = names[index].clone();
        ui.at(Id::new(("space name", index)), end, |ui| {
            ui.surface.glass = true;
            ui.add(TextField::new(&number, &mut self.style.space_names[index]).width(end.width()))
        });
        if self.style.space_names[index] != before {
            self.style.space_names[index] = space_name(&self.style.space_names[index]);
            self.later(Act::SpaceName(0));
        }
    }

    /// Another side for all buttons. Those that are not usual come beside the title.
    pub(super) fn change_side(&mut self, left: bool) {
        let now = self.title_sides();
        self.style.buttons_left = left;
        let mut new = usual_sides(left);
        new.iter_mut()
            .for_each(|side| side.retain(|button| now.iter().flatten().any(|known| known == button)));
        let extra =
            now.iter().flatten().filter(|button| !usual_sides(left).iter().flatten().any(|it| it == *button));
        let extra: Vec<usize> = extra.copied().collect();
        if left {
            new[1].splice(0..0, extra)
        } else {
            new[0].splice(new[0].len().., extra)
        };
        self.set_title_sides(&new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_side_keeps_what_the_person_has_added() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        shell.act(Act::Buttons, 0);
        assert!(shell.style.buttons_left && shell.style.title_buttons.is_empty());
        shell.act(Act::Buttons, 1);
        assert_eq!(shell.style, Style::default());
        shell.style.title_buttons = "icon,shade:iconify,close".to_string();
        shell.act(Act::Buttons, 0);
        assert_eq!(shell.style.title_buttons, "close,iconify:shade,icon");
        shell.act(Act::Buttons, 1);
        assert_eq!(shell.style.title_buttons, "icon,shade:iconify,close");
    }
}
