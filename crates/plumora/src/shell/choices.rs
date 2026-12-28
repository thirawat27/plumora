//! What a program on the bar or something on the desktop offers after a click with the other button, and
//! which programs are always there.

use super::desk::{FIELD, List, Naming};
use super::roll::roll;
use super::*;
use crate::desk::{Item, Kind};
use alovira::input::Key;

#[derive(Clone)]
pub enum Choices {
    /// Those of a program, above its place on the bar.
    App {
        app: App,
        /// Its windows, or the one that was clicked.
        windows: Vec<u32>,
        /// Where the middle of its place is, along the bar.
        middle: f32,
    },
    /// Those of the bar itself.
    Bar { middle: f32 },
    /// Those of something on the desktop, where the pointer is in the room that the bar leaves.
    Item { item: Item, at: Vec2 },
    /// Those of the free desktop.
    Desk { list: List, at: Vec2 },
    /// The field for another name of an icon.
    Name(Naming),
}

/// Its picture, its name and what it does.
pub(super) type Line = (Icon, Word, Choice);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Choice {
    Open,
    OtherCard,
    Pin,
    Unpin,
    ToLeft,
    ToRight,
    Close,
    OpenIt,
    OpenWith,
    Trust,
    Rename,
    ToTrash,
    EmptyTrash,
    Eject,
    Properties,
    Cut,
    Copy,
    Paste,
    /// More about a line, and back to all of them.
    Show(List),
    NewFolder,
    /// An empty one, or a copy of a template.
    Document(usize),
    Undo,
    SelectAll,
    Sort(usize),
    KeepSorted,
    LineUp,
    Size(usize),
    DeskSettings,
    ArrangeBar,
    BarSettings,
    /// What extensions can do with it.
    Extensions,
}

const LINES_OF_BAR: [Line; 2] = [
    (icons::LAYOUT, Word::ArrangeBar, Choice::ArrangeBar),
    (icons::GEAR, Word::BarSettings, Choice::BarSettings),
];

const WIDTH: f32 = 250.0;
const LINE: f32 = 40.0;

impl Shell {
    pub(super) fn offer(&mut self, app: &App, window: Option<&Window>, middle: f32) {
        let windows = window.iter().map(|window| window.number).collect();
        self.show_these(Choices::App { app: app.clone(), windows, middle });
    }

    pub(super) fn show_these(&mut self, choices: Choices) {
        (self.choices, self.desk.named) = (Some(choices), None);
        self.choice_lines.clear();
        self.open = Some(View::Choices);
        self.moved = true;
    }

    fn choices_of(&self, choices: &Choices) -> Vec<Line> {
        let (app, windows) = match choices {
            Choices::App { app, windows, .. } => (app, windows),
            Choices::Item { item, .. } => return self.lines_of_item(item),
            Choices::Desk { list, .. } => return self.lines_of_desk(*list),
            Choices::Name(_) => return Vec::new(),
            Choices::Bar { .. } => return LINES_OF_BAR.to_vec(),
        };
        // A window whose program has no file can only be closed.
        let known = !app.command.is_empty();
        let pinned = self.pins.contains(&app.id);
        let pin = if pinned {
            (icons::PIN, Word::Unpin, Choice::Unpin)
        } else {
            (icons::PIN, Word::Pin, Choice::Pin)
        };
        let step = |to_right| self.can_step(app, windows.first().copied(), to_right);
        let all = [
            (known, (icons::WINDOW_PLUS, Word::NewWindow, Choice::Open)),
            (known && self.fast_card().is_some(), (icons::PROCESSOR, Word::OtherCard, Choice::OtherCard)),
            (known, pin),
            (step(false), (icons::ARROW_LEFT, Word::ToLeft, Choice::ToLeft)),
            (step(true), (icons::ARROW_RIGHT, Word::ToRight, Choice::ToRight)),
            (!windows.is_empty(), (icons::CLOSE, Word::Close, Choice::Close)),
        ];
        all.into_iter().filter(|(there, _)| *there).map(|(_, choice)| choice).collect()
    }

    pub(super) fn choices_size(&self) -> (f32, f32) {
        if let Some(Choices::Name(naming)) = &self.choices {
            return (FIELD.0 + 16.0, naming.height() + 16.0);
        }
        let lines = self.choices.as_ref().map_or(0, |choices| self.choices_of(choices).len());
        (WIDTH, 34.0 + LINE * lines as f32 + 16.0)
    }

    /// How far from the left edge the choices stand, so that they are above what was clicked.
    pub fn choices_left(&self) -> i32 {
        let width = self.choices_size().0 + 2.0 * MARGIN;
        let left = match &self.choices {
            Some(Choices::App { .. } | Choices::Bar { .. }) => {
                return self.stand(View::Choices, self.bars.used).away.left as i32;
            }
            // From the pointer to where the language goes.
            Some(Choices::Item { at, .. } | Choices::Desk { at, .. }) => {
                if self.language.starts_right() {
                    at.x + MARGIN - width
                } else {
                    at.x - MARGIN
                }
            }
            Some(Choices::Name(naming)) => naming.at.x - (FIELD.0 + 16.0) / 2.0 - MARGIN,
            None => 0.0,
        };
        left.clamp(0.0, (self.icons_room().x - width).max(0.0)) as i32
    }

    /// Where the middle of what was clicked is on the bar, along it.
    pub(super) fn middle_of_choices(&self) -> f32 {
        match &self.choices {
            Some(Choices::App { middle, .. } | Choices::Bar { middle }) => *middle,
            _ => 0.0,
        }
    }

    /// Where the choices for something on the desktop stand in the room that the bars leave.
    pub(super) fn choices_at(&self) -> Option<(f32, f32)> {
        self.choices_top().map(|top| (self.choices_left() as f32, top as f32))
    }

    /// The same from above, for something on the desktop. The bar offers next to itself.
    pub fn choices_top(&self) -> Option<i32> {
        let at = match &self.choices {
            Some(Choices::Item { at, .. } | Choices::Desk { at, .. }) => *at,
            Some(Choices::Name(naming)) => naming.at - vec2(0.0, 12.0),
            _ => return None,
        };
        let height = self.size(View::Choices).1 as f32;
        Some((at.y - MARGIN).clamp(0.0, (self.icons_room().y - height).max(0.0)) as i32)
    }

    pub(super) fn name_of_choices(&self) -> String {
        match &self.choices {
            Some(Choices::App { app, .. }) => app.name.clone(),
            Some(Choices::Bar { .. }) => self.name(Word::BarPage),
            Some(Choices::Item { item, .. }) => self.name_of_items(item),
            Some(Choices::Desk { list, .. }) => self.title_of_desk(*list).to_string(),
            Some(Choices::Name(_)) => self.say(Word::Rename).to_string(),
            None => String::new(),
        }
    }

    pub(super) fn show_choices(&mut self, ui: &mut Ui) {
        // While the field for a name goes away it looks as it was.
        if self.choices.is_none()
            && let Some(named) = self.desk.named.take()
        {
            self.choices = Some(Choices::Name(named));
            self.show_naming(ui);
            if let Some(Choices::Name(named)) = self.choices.take() {
                self.desk.named = Some(named);
            }
            return;
        }
        let Some(choices) = &self.choices else { return };
        let area = ui.area();
        let quiet = ui.surface.secondary();
        let mut chosen = None;
        let name = match choices {
            Choices::Name(_) => return self.show_naming(ui),
            _ => self.name_of_choices(),
        };
        let mut title = rect(area.min.x + 12.0, area.min.y, area.width() - 24.0, 32.0);
        let is_below = matches!(choices, Choices::Desk { list, .. } if *list != List::All);
        if is_below {
            let r = spot(ui, "back", rect(area.min.x, area.min.y, area.width(), 32.0), false);
            let icon = if self.language.starts_right() { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT };
            let sign = self.turn(area, rect(area.min.x + 12.0, area.min.y, 18.0, 32.0));
            ui.painter().icon(sign.center(), 16.0, icon, quiet);
            named(ui, &r, &name);
            let back = if self.language.starts_right() { Key::Right } else { Key::Left };
            if r.clicked || ui.ctx.input.take_key(back) {
                chosen = Some(Choice::Show(List::All));
            }
            title = self.turn(area, rect(area.min.x + 42.0, area.min.y, area.width() - 54.0, 32.0));
        }
        let bold = TextStyle::new(13.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, &name, bold, quiet);
        // What was chosen can change what they would offer.
        if self.open == Some(View::Choices) || self.choice_lines.is_empty() {
            self.choice_lines = self.choices_of(choices);
        }
        let lines = self.choice_lines.clone();
        let room = rect(area.min.x, area.min.y + 34.0, area.width(), area.height() - 34.0);
        let high = LINE * lines.len() as f32;
        if high > room.height() + 1.0 {
            // A long list on a small screen.
            let of_list = ui.at(Id::new("choices"), room, |ui| {
                roll(ui, &Scroll::vertical(), room.height(), |ui| {
                    let all = ui.allocate(vec2(room.width() - 10.0, high));
                    self.show_lines(ui, all, lines)
                })
            });
            chosen = chosen.or(of_list.inner);
        } else {
            chosen = chosen.or(self.show_lines(ui, room, lines));
        }
        for (key, by) in [(Key::Up, -1), (Key::Down, 1)] {
            while ui.ctx.input.take_key(key) {
                ui.ctx.move_focus(by);
            }
        }
        // Without a focus the way begins at one of the ends.
        for (key, by) in [(Key::Home, 1), (Key::End, -1)] {
            if ui.ctx.input.take_key(key) {
                ui.ctx.set_focus(None);
                ui.ctx.move_focus(by);
            }
        }
        // A second click can still be on its way when they go.
        let Some(choice) = chosen.filter(|_| self.open == Some(View::Choices)) else { return };
        self.open = None;
        // They stay as they are while they go.
        match self.choices.clone() {
            Some(Choices::App { app, windows, .. }) => match choice {
                Choice::Open => self.begin(&app),
                Choice::OtherCard => self.begin_on(&app, true),
                Choice::Pin | Choice::Unpin => self.pin(&app.id, choice == Choice::Pin),
                Choice::ToLeft | Choice::ToRight => {
                    self.step_on_bar(&app, windows.first().copied(), choice == Choice::ToRight)
                }
                _ => self.wishes.extend(windows.into_iter().map(Wish::Close)),
            },
            Some(Choices::Item { item, at }) => self.use_item(&item, choice, at),
            Some(Choices::Desk { at, .. }) => self.use_desk(choice, at),
            Some(Choices::Bar { .. }) => {
                self.show_settings(if choice == Choice::ArrangeBar { Page::BarParts } else { Page::Bar })
            }
            Some(Choices::Name(_)) | None => {}
        }
    }

    /// The one that was clicked.
    fn show_lines(&self, ui: &mut Ui, area: Rect, lines: Vec<Line>) -> Option<Choice> {
        let color = ui.surface.text();
        let mut chosen = None;
        for (index, (icon, word, choice)) in lines.into_iter().enumerate() {
            let place = rect(area.min.x, area.min.y + LINE * index as f32, area.width(), LINE - 2.0);
            // The clipboard is known only while the keyboard is here, so that the line stays.
            let can = self.is_possible(choice);
            let color = if can { color } else { ui.surface.tertiary() };
            let r = spot(ui, ("choice", index), place, false);
            let name = match choice {
                Choice::Document(index) => self.name_of_document(index),
                _ => None,
            };
            let name = name.unwrap_or_else(|| self.say(word).to_string());
            self.line(ui, place, icon, &name, color);
            let (is_on, leads) = (self.is_on(choice), matches!(choice, Choice::Show(_)));
            let sign = match self.language.starts_right() {
                _ if is_on => Some(icons::CHECK),
                _ if !leads => None,
                true => Some(icons::CHEVRON_LEFT),
                false => Some(icons::CHEVRON_RIGHT),
            };
            if let Some(sign) = sign {
                let end = self.turn(place, rect(place.max.x - 28.0, place.min.y, 18.0, place.height()));
                ui.painter().icon(end.center(), 16.0, sign, color);
            }
            told::tell(ui, (r.id, place), Role::MenuItem, &name, |node| node.selected(is_on).disabled(!can));
            if r.clicked && can {
                chosen = Some(choice);
            }
        }
        chosen
    }

    /// A picture and a word, from the side where the language starts.
    pub(super) fn line(&self, ui: &mut Ui, place: Rect, icon: Icon, text: &str, color: Color) {
        let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 18.0, place.height()));
        ui.painter().icon(sign.center(), 18.0, icon, color);
        let text_place = rect(place.min.x + 42.0, place.min.y, place.width() - 50.0, place.height());
        self.write(ui, self.turn(place, text_place), text, TextStyle::new(13.5).max_lines(1), color);
    }

    /// Keeps a program on the bar, or no longer.
    pub(super) fn pin(&mut self, id: &str, on: bool) {
        self.pins.retain(|known| known != id);
        if on {
            self.pins.push(id.to_string());
        }
        self.keep_pins();
    }

    pub(super) fn keep_pins(&self) {
        let text: String = self.pins.iter().map(|id| format!("{id}\n")).collect();
        keep("bar", &text);
    }
}

/// What can be done with something on the desktop.
pub(super) fn choices_of_item(item: &Item, has_trash: fn() -> bool) -> Vec<Line> {
    let open = (icons::OPEN_OUTSIDE, Word::OpenIt, Choice::OpenIt);
    let of_file = [
        (icons::PENCIL, Word::Rename, Choice::Rename),
        (icons::TRASH, Word::ToTrash, Choice::ToTrash),
        (icons::INFO, Word::Properties, Choice::Properties),
    ];
    let mut all = match item.kind {
        Kind::Stranger => vec![(icons::SHIELD, Word::TrustAndOpen, Choice::Trust)],
        Kind::File => vec![open, (icons::APPS, Word::OpenWith, Choice::OpenWith)],
        Kind::Drive => vec![open, (icons::EJECT, Word::Eject, Choice::Eject)],
        Kind::Trash if has_trash() => vec![open, (icons::TRASH, Word::EmptyTrash, Choice::EmptyTrash)],
        _ => vec![open],
    };
    if item.is_file() {
        all.extend(of_file);
    }
    all
}

/// The programs of the bar: those that the person chose, or those of Undora.
pub fn pins() -> Vec<String> {
    read_pins(kept("bar"))
}

fn read_pins(text: Option<String>) -> Vec<String> {
    let Some(text) = text else { return PINNED.map(str::to_string).to_vec() };
    let mut pins: Vec<String> = Vec::new();
    for id in text.lines().map(str::trim).filter(|id| !id.is_empty()) {
        // One that is there twice would be two things in the same place.
        if !pins.iter().any(|known| known == id) {
            pins.push(id.to_string());
        }
    }
    pins
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_bar_stays_empty() {
        assert_eq!(read_pins(None), PINNED);
        assert!(read_pins(Some(String::new())).is_empty());
        assert_eq!(read_pins(Some("foot\n\n thunar \nfoot\n".to_string())), ["foot", "thunar"]);
    }

    #[test]
    fn choices_fit_the_program() {
        let app = |command: &[&str]| {
            let mut app = App::unknown("foot", "Foot", None);
            app.command = command.iter().map(|word| word.to_string()).collect();
            app
        };
        let mut shell = Shell { pins: vec!["foot".to_string()], screen: (800, 600), ..Default::default() };
        let words = |shell: &Shell| -> Vec<Word> {
            let choices = shell.choices.as_ref().unwrap();
            shell.choices_of(choices).into_iter().map(|(_, word, _)| word).collect()
        };
        shell.offer(&app(&["foot"]), None, 10.0);
        assert_eq!(words(&shell), [Word::NewWindow, Word::Unpin]);
        assert_eq!(shell.choices_left(), 0);
        shell.pins.clear();
        shell.offer(&app(&["foot"]), Some(&Window { number: 3, ..Default::default() }), 795.0);
        assert_eq!(words(&shell), [Word::NewWindow, Word::Pin, Word::Close]);
        assert_eq!(shell.choices_left(), 800 - 270);
        shell.offer(&app(&[]), Some(&Window::default()), 400.0);
        assert_eq!(words(&shell), [Word::Close]);
    }

    #[test]
    fn choices_fit_what_is_on_the_desktop() {
        let item = |key: &str, kind: Kind| {
            Item::new(key.to_string(), Some("name".to_string()), PathBuf::new(), kind)
        };
        let words = |item: Item, has_trash: fn() -> bool| -> Vec<Word> {
            choices_of_item(&item, has_trash).into_iter().map(|(_, word, _)| word).collect()
        };
        let of_file = [Word::Rename, Word::ToTrash, Word::Properties];
        assert_eq!(words(item("/home", Kind::Home), || true), [Word::OpenIt]);
        assert_eq!(words(item("/trash", Kind::Trash), || false), [Word::OpenIt]);
        assert_eq!(words(item("/trash", Kind::Trash), || true), [Word::OpenIt, Word::EmptyTrash]);
        assert_eq!(words(item("/drive/a", Kind::Drive), || true), [Word::OpenIt, Word::Eject]);
        assert_eq!(words(item("a", Kind::File), || true)[..2], [Word::OpenIt, Word::OpenWith]);
        assert_eq!(words(item("a", Kind::Folder), || true)[1..], of_file);
        // Nothing opens it without saying what that means.
        assert_eq!(words(item("a.desktop", Kind::Stranger), || true)[0], Word::TrustAndOpen);
        assert!(!words(item("a.desktop", Kind::Stranger), || true).contains(&Word::OpenIt));

        // They stay on the screen, wherever the pointer was.
        let mut shell = Shell { screen: (800, 600), ..Default::default() };
        shell.give_icons_room(800, 540);
        for at in [Vec2::ZERO, vec2(400.0, 200.0), vec2(799.0, 539.0)] {
            shell.show_these(Choices::Item { item: item("a", Kind::File), at });
            let (width, height) = shell.size(View::Choices);
            let (left, top) = (shell.choices_left(), shell.choices_top().unwrap());
            assert!(left >= 0 && left + width as i32 <= 800, "{left}");
            assert!(top >= 0 && top + height as i32 <= 540, "{top}");
        }
    }
}
