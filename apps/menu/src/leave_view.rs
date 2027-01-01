//! Draws the panel on which somebody leaves.

use std::time::Instant;

use alovira::text::TextAlign;
use alovira::{Color, Corners, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::link::{Block, Leave, Ways, WhyNot};
use plumora_look::surface::Window;
use plumora_look::words::to_say;
use plumora_look::{Desktop, Picture, button, layout, mark, picture, show_icon, show_picture, told_choice, told_text};

use crate::leave::{Does, Leaves, Stage, choices};

pub const CORNERS: f32 = 16.0;
const PAD: f32 = 24.0;
const TILE: (f32, f32) = (124.0, 116.0);
const SPACE: f32 = 8.0;
pub const ICON: f32 = 48.0;
pub const WIDE: f32 = 480.0;
pub const ROW: f32 = 48.0;
const BUTTON: f32 = 38.0;
/// More windows would leave no room for the buttons. The others are counted.
pub const MOST: usize = 5;

pub const TITLE: TextStyle = TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center).max_lines(3);
pub const TEXT: TextStyle = TextStyle::new(14.0).align(TextAlign::Center).max_lines(4);
const LABEL: TextStyle = TextStyle::new(14.0).align(TextAlign::Center).max_lines(2);
const NAME: TextStyle = TextStyle::new(14.0).max_lines(1);
const ABOUT: TextStyle = TextStyle::new(12.0).max_lines(1);
const CHOICE: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).align(TextAlign::Center).max_lines(1);

pub struct Kind {
    pub leave: Leave,
    pub name: &'static str,
    about: &'static str,
    /// What else people call it.
    pub words: &'static str,
    pub picture: Picture,
}

pub const KINDS: [Kind; 6] = [
    Kind {
        leave: Leave::Lock,
        name: to_say("Lock"),
        about: to_say("Everything stays open, and nobody sees it without your password."),
        words: to_say("lock screen away"),
        picture: picture!("states", "lock-screen"),
    },
    Kind {
        leave: Leave::Sleep,
        name: to_say("Sleep"),
        about: to_say("Everything stays open, and hardly any energy is used."),
        words: to_say("suspend standby"),
        picture: picture!("states", "sleep"),
    },
    Kind {
        leave: Leave::Hibernate,
        name: to_say("Hibernate"),
        about: to_say("Everything stays open, and no energy is used. It takes longer to come back."),
        words: to_say("suspend to disk"),
        picture: picture!("states", "hibernate"),
    },
    Kind {
        leave: Leave::LogOut,
        name: to_say("Log out"),
        about: to_say("Your programs are closed, and somebody else can log in."),
        words: to_say("sign out quit leave"),
        picture: picture!("states", "log-out"),
    },
    Kind {
        leave: Leave::Restart,
        name: to_say("Restart"),
        about: to_say("Your programs are closed, and the computer starts anew."),
        words: to_say("reboot"),
        picture: picture!("states", "restart"),
    },
    Kind {
        leave: Leave::Off,
        name: to_say("Shut down"),
        about: to_say("Your programs are closed, and the computer goes off."),
        words: to_say("power off switch off"),
        picture: picture!("states", "shut-down"),
    },
];

fn kind(leave: Leave) -> &'static Kind {
    KINDS.iter().find(|kind| kind.leave == leave).unwrap_or(&KINDS[0])
}

/// How many stand beside each other on a panel of this width.
pub fn columns(wide: f32, count: usize) -> usize {
    let most = ((wide - 2.0 * PAD + SPACE) / (TILE.0 + SPACE)).floor().max(1.0) as usize;
    // One alone in the last row looks forgotten.
    if count > most { count.div_ceil(count.div_ceil(most)) } else { count.max(1) }
}

/// Where the panel is: in the middle, as wide as it needs to be.
pub fn place(all: Rect, high: f32, stage: &Stage, count: usize) -> Rect {
    let wanted = match stage {
        Stage::Choose => (count as f32 * (TILE.0 + SPACE) - SPACE + 2.0 * PAD).max(WIDE),
        _ => WIDE,
    };
    let wide = wanted.min(all.width() - 16.0).max(1.0);
    let top = (all.center().y - 0.5 * high).max(all.min.y + 8.0);
    rect((all.center().x - 0.5 * wide).round(), top.round(), wide.round(), high)
}

/// Everything that can be chosen now. The first one harms nothing.
pub fn all(stage: &Stage, ways: &Ways, windows: &[Window]) -> Vec<Does> {
    match stage {
        Stage::Choose => choices(ways).into_iter().map(Does::Leave).collect(),
        Stage::Blocked(..) => vec![Does::Stay, Does::Anyway],
        Stage::Closes(..) => {
            let stay = stage.stay(windows, Instant::now());
            let mut all = vec![Does::Stay];
            if !stay.is_empty() {
                all.push(Does::Anyway);
                all.extend(stay.iter().take(MOST).map(|window| Does::Window(window.id)));
            }
            all
        }
        Stage::Looks(..) | Stage::Goes(_) | Stage::Failed(_) => vec![Does::Stay],
    }
}

pub struct Sheet<'a, 'b> {
    ui: &'a mut Ui<'b>,
    desktop: &'a Desktop,
    place: Rect,
    /// How far it is drawn.
    y: f32,
}

impl<'a, 'b> Sheet<'a, 'b> {
    pub fn new(ui: &'a mut Ui<'b>, desktop: &'a Desktop, place: Rect) -> Self {
        Self { ui, desktop, place, y: place.min.y + PAD }
    }

    pub fn ui(&mut self) -> &mut Ui<'b> {
        self.ui
    }

    pub fn desktop(&self) -> &'a Desktop {
        self.desktop
    }

    pub fn high(&self) -> f32 {
        self.y + PAD - self.place.min.y
    }

    /// All that follows is drawn below it.
    pub fn line(&mut self, high: f32, space: f32) -> Rect {
        let line = rect(self.place.min.x + PAD, self.y, (self.place.width() - 2.0 * PAD).max(1.0), high);
        self.y += high + space;
        line
    }

    pub fn text(&mut self, text: &str, style: &TextStyle, ink: Color, space: f32) {
        let wide = self.place.width() - 2.0 * PAD;
        let text = layout(self.ui, text, style, Some(wide));
        let line = self.line(text.size.y.ceil(), space);
        told_text(self.ui, ("text", line.min.y as i32), line, text.text());
        self.ui.painter().text(line.min, &text, ink);
    }

    /// Draws all of it, and says what was clicked.
    pub fn show(&mut self, stage: &Stage, all: &[Does], marked: usize) -> Option<Does> {
        let words = &self.desktop.words;
        let (ink, quiet) = (self.ui.surface.text(), self.ui.surface.secondary());
        let marked = all.get(marked).copied();
        match stage {
            Stage::Choose => {
                self.text(words.say("How do you want to leave?"), &TITLE, ink, 18.0);
                self.tiles(all, marked)
            }
            Stage::Looks(leave, _) | Stage::Goes(Leaves { leave, .. }) => {
                self.sign(*leave);
                self.text(words.say("One moment…"), &TITLE, ink, 16.0);
                // Once it was asked for, nobody can promise that the computer stays on.
                let name = if matches!(stage, Stage::Goes(_)) { "Close" } else { "Stay" };
                self.buttons(&[(words.say(name), Does::Stay)], marked)
            }
            Stage::Blocked(leave, blocks) => {
                self.sign(*leave);
                self.text(words.say("Something is still working and asks you to wait."), &TITLE, ink, 14.0);
                blocks.iter().take(MOST).for_each(|block| self.block(block));
                self.y += 10.0;
                self.buttons(&[(words.say("Stay"), Does::Stay), (words.say(kind(*leave).name), Does::Anyway)], marked)
            }
            Stage::Closes(leaves, _) => {
                self.sign(leaves.leave);
                let stay = stage.stay(&self.desktop.windows, Instant::now());
                if stay.is_empty() {
                    self.text(words.say("The programs are closing…"), &TITLE, ink, 16.0);
                    return self.buttons(&[(words.say("Stay"), Does::Stay)], marked);
                }
                self.still_open(&stay, marked, words.say("Do it anyway"))
            }
            Stage::Failed(failed) => {
                self.sign(failed.leave);
                let title = match failed.leave {
                    Leave::Sleep | Leave::Hibernate => words.say("The computer does not go to sleep"),
                    Leave::Lock => words.say("The screens are not locked"),
                    Leave::LogOut => words.say("You are still logged in"),
                    Leave::Restart | Leave::Off => words.say("The computer stays on"),
                };
                self.text(title, &TITLE, ink, 8.0);
                let why = match failed.why {
                    WhyNot::NotAllowed => words.say("It was not allowed."),
                    WhyNot::Blocked => words.say("Something is still working and asks you to wait."),
                    WhyNot::Unable => words.say("This computer cannot do that."),
                    WhyNot::Other => words.say("The part of the system that does it has not answered as it should."),
                };
                self.text(why, &TEXT, quiet, 18.0);
                self.buttons(&[(words.say("Close"), Does::Stay)], marked)
            }
        }
    }

    /// The windows that have not closed, and what can be done about it.
    pub fn still_open(&mut self, stay: &[&Window], marked: Option<Does>, anyway: &str) -> Option<Does> {
        let words = &self.desktop.words;
        let (ink, quiet) = (self.ui.surface.text(), self.ui.surface.secondary());
        self.text(words.say("Not saved?"), &TITLE, ink, 8.0);
        let text = words.say("These are still open. They may have something that is not saved.");
        self.text(text, &TEXT, quiet, 14.0);
        let mut does = None;
        for window in stay.iter().take(MOST) {
            let own = Does::Window(window.id);
            if self.window(window, marked == Some(own)) {
                does = Some(own);
            }
        }
        if let Some(more) = stay.len().checked_sub(MOST).filter(|more| *more > 0) {
            let text = words.fill("and {count} more", &[("count", &more.to_string())]);
            self.text(&text, &TEXT, quiet, 0.0);
        }
        self.y += 14.0;
        does.or(self.buttons(&[(words.say("Stay"), Does::Stay), (anyway, Does::Anyway)], marked))
    }

    fn sign(&mut self, leave: Leave) {
        let line = self.line(ICON, 12.0);
        show_picture(self.ui, Rect::from_center_size(line.center(), vec2(ICON, ICON)), kind(leave).picture);
    }

    fn tiles(&mut self, all: &[Does], marked: Option<Does>) -> Option<Does> {
        let is_mirrored = self.desktop.words.is_from_right();
        let columns = columns(self.place.width(), all.len());
        let mut does = None;
        let mut shown = marked;
        for row in all.chunks(columns) {
            let line = self.line(TILE.1, SPACE);
            let wide = ((line.width() + SPACE) / columns as f32 - SPACE).min(TILE.0);
            let left = line.center().x - 0.5 * (row.len() as f32 * (wide + SPACE) - SPACE);
            for (number, one) in row.iter().enumerate() {
                let Does::Leave(leave) = one else { continue };
                let beside = if is_mirrored { row.len() - 1 - number } else { number };
                let tile = rect((left + beside as f32 * (wide + SPACE)).round(), line.min.y, wide, TILE.1);
                let response = button(self.ui, ("leave", *leave), tile, false);
                if marked == Some(*one) {
                    mark(self.ui, tile);
                }
                told_choice(self.ui, &response, tile, self.desktop.words.say(kind(*leave).name), marked == Some(*one));
                if response.clicked {
                    does = Some(*one);
                }
                if response.hovered {
                    shown = Some(*one);
                }
                let icon = rect(tile.center().x - 0.5 * ICON, tile.min.y + 14.0, ICON, ICON);
                show_picture(self.ui, icon, kind(*leave).picture);
                let text = layout(self.ui, self.desktop.words.say(kind(*leave).name), &LABEL, Some(wide - 8.0));
                let ink = self.ui.surface.text();
                let room = tile.max.y - icon.max.y;
                let top = icon.max.y + 0.5 * (room - text.size.y);
                self.ui.painter().text(vec2(tile.min.x + 4.0, top.round()), &text, ink);
            }
        }
        self.y += 8.0;
        self.about(all, shown);
        does
    }

    /// What it does. It has room for the longest one, so that the panel stays as it is.
    fn about(&mut self, all: &[Does], shown: Option<Does>) {
        let wide = self.place.width() - 2.0 * PAD;
        let quiet = self.ui.surface.secondary();
        let mut high = 0.0_f32;
        let mut own = None;
        for one in all {
            let Does::Leave(leave) = one else { continue };
            let text = layout(self.ui, self.desktop.words.say(kind(*leave).about), &TEXT, Some(wide));
            high = high.max(text.size.y.ceil());
            if shown == Some(*one) {
                own = Some(text);
            }
        }
        let line = self.line(high, 0.0);
        if let Some(text) = own {
            self.ui.painter().text(line.min, &text, quiet);
        }
    }

    fn block(&mut self, block: &Block) {
        let (ink, quiet) = (self.ui.surface.text(), self.ui.surface.secondary());
        // As they are, also in a language that is written from the right.
        let own = |text: &str| format!("\u{2068}{text}\u{2069}");
        self.text(&own(&block.who), &CHOICE, ink, 2.0);
        if !block.why.is_empty() {
            self.text(&own(&block.why), &TEXT.max_lines(2), quiet, 8.0);
        }
    }

    /// A window that has not closed. Says whether somebody wants to go there.
    fn window(&mut self, window: &Window, is_marked: bool) -> bool {
        let programs = &self.desktop.programs;
        let name = programs.of_window(&window.program).map_or(&*window.program, |program| &program.name);
        let title = if window.title.is_empty() { name } else { &window.title };
        self.row(("window", window.id), (title, name), is_marked, |ui, place| {
            let pixels = (place.width() * ui.ctx.pixels_per_point()).round() as u32;
            show_icon(ui, place, &programs.icon_of_window(&window.program, pixels));
        })
    }

    /// Something to choose, with its picture, its name and a few words below that.
    pub fn row(
        &mut self,
        id: impl std::hash::Hash,
        (title, name): (&str, &str),
        is_marked: bool,
        show: impl FnOnce(&mut Ui, Rect),
    ) -> bool {
        const PICTURE: f32 = 32.0;
        let row = self.line(ROW - 2.0, 2.0);
        let response = button(self.ui, id, row, false);
        if is_marked {
            mark(self.ui, row);
        }
        let is_mirrored = self.desktop.words.is_from_right();
        let at = |x: f32, wide: f32| if is_mirrored { row.max.x - x - wide } else { row.min.x + x };
        show(self.ui, rect(at(8.0, PICTURE), row.center().y - 0.5 * PICTURE, PICTURE, PICTURE));
        told_choice(self.ui, &response, row, title, is_marked);
        let wide = row.width() - 58.0;
        let (ink, quiet) = (self.ui.surface.text(), self.ui.surface.secondary());
        // Both lines together are in the middle, however high the letters of a language are.
        let lines = [(title, &NAME, ink), (name, &ABOUT, quiet)]
            .map(|(text, style, ink)| (layout(self.ui, text, style, Some(wide)), ink));
        let mut top = row.center().y - 0.5 * lines.iter().map(|(text, _)| text.size.y).sum::<f32>();
        for (text, ink) in &lines {
            self.ui.painter().text(vec2(at(50.0, text.size.x).round(), top.round()), text, *ink);
            top += text.size.y;
        }
        response.clicked
    }

    /// The marked one has the accent, because Enter means it.
    pub fn buttons(&mut self, all: &[(&str, Does)], marked: Option<Does>) -> Option<Does> {
        let line = self.line(BUTTON, 0.0);
        let wide = 0.5 * (line.width() - SPACE);
        let whole = all.len() as f32 * (wide + SPACE) - SPACE;
        let mut does = None;
        for (number, (name, own)) in all.iter().enumerate() {
            let beside = if self.desktop.words.is_from_right() { all.len() - 1 - number } else { number };
            let left = line.center().x - 0.5 * whole + beside as f32 * (wide + SPACE);
            let place = rect(left.round(), line.min.y, wide, BUTTON);
            let is_marked = marked == Some(*own);
            let ground = if is_marked { self.ui.ctx.theme.accent } else { self.ui.surface.fill() };
            self.ui.painter().fill(place, Corners::Round(12.0), ground);
            let response = button(self.ui, ("button", number), place, false);
            told_choice(self.ui, &response, place, name, is_marked);
            if response.clicked {
                does = Some(*own);
            }
            let text = layout(self.ui, name, &CHOICE, Some(wide - 12.0));
            let ink = if is_marked { Color::WHITE } else { self.ui.surface.text() };
            let top = place.center().y - 0.5 * text.size.y;
            self.ui.painter().text(vec2(place.min.x + 6.0, top.round()), &text, ink);
        }
        does
    }
}

#[cfg(test)]
mod tests {
    use alovira::rect;

    use super::{columns, place};
    use crate::leave::Stage;

    #[test]
    fn the_choices_fit_on_every_screen() {
        for (screen, count, expected) in [(1366.0, 5, 5), (1024.0, 4, 4), (640.0, 5, 3), (320.0, 4, 2), (100.0, 3, 1)] {
            let place = place(rect(0.0, 0.0, screen, 480.0), 260.0, &Stage::Choose, count);
            assert!(place.min.x >= 0.0 && place.max.x <= screen, "{place:?}");
            assert_eq!(columns(place.width(), count), expected, "{screen}");
        }
    }
}
