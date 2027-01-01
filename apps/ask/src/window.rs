//! The window that asks. It lies over everything, and the rest of the screens is dim.

use std::collections::VecDeque;
use std::os::fd::BorrowedFd;

use alovira::input::Key;
use alovira::text::TextAlign;
use alovira::{Button, Color, Rect, ResponseExt, TextField, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_base::{Bell, Heard, User, complain};
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Desktop, Program, around, arrives, button, layout, panel, rise, told_choice, told_text};

use crate::asked::{Asked, Next, Stand};
use crate::helper;
use crate::request::Event;

const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.45);
const CORNERS: f32 = 16.0;
const WIDE: f32 = 400.0;
const PAD: f32 = 24.0;
const SIGN: f32 = 40.0;
const FIELD: f32 = 36.0;
const USER: f32 = 34.0;

const TITLE: TextStyle = TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center);
const TEXT: TextStyle = TextStyle::new(14.0).align(TextAlign::Center).max_lines(6);
const ABOUT: TextStyle = TextStyle::new(12.0).align(TextAlign::Center).max_lines(3);
const NAME: TextStyle = TextStyle::new(14.0).max_lines(1);

pub struct Asking {
    bell: Bell<Event>,
    heard: Heard<Event>,
    asked: Option<Asked>,
    /// Those that came while another one was asked.
    waiting: VecDeque<Asked>,
    /// Of the last helper.
    number: u32,
    /// Where the window is, or nothing where no screen is known to be used.
    screen: Option<ScreenId>,
    /// The helper for which the field has got the keys.
    focused: u32,
    high: f32,
}

/// What somebody does in the window.
enum Does {
    Answer,
    Again,
    Cancel,
    User(usize),
}

impl Asking {
    pub fn new(bell: Bell<Event>, heard: Heard<Event>) -> Self {
        Self { bell, heard, asked: None, waiting: VecDeque::new(), number: 0, screen: None, focused: 0, high: 0.0 }
    }

    /// Asks the first one that waits, if nobody is asked now.
    fn go_on(&mut self, desktop: &Desktop) {
        if self.asked.is_some() {
            return;
        }
        self.asked = self.waiting.pop_front();
        self.screen = desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id);
        self.begin();
    }

    fn begin(&mut self) {
        let Some(asked) = &mut self.asked else { return };
        self.number += 1;
        let (number, bell) = (self.number, self.bell.clone());
        let tell = move |word| {
            bell.send(Event::Says(number, word));
        };
        let helper = helper::begin(&asked.user().login, &asked.request.cookie, tell);
        let helper = helper.map_err(|error| complain!("plumora-ask: nobody can check a password: {error}")).ok();
        asked.begin(number, helper);
    }

    fn end(&mut self, desktop: &Desktop) {
        self.asked = None;
        self.go_on(desktop);
    }

    fn hear(&mut self, event: Event, desktop: &Desktop) {
        match event {
            Event::Begins(request) => {
                self.waiting.push_back(Asked::new(request));
                self.go_on(desktop);
            }
            Event::Ends(cookie) => {
                self.waiting.retain(|asked| asked.request.cookie != cookie);
                if self.asked.as_ref().is_some_and(|asked| asked.request.cookie == cookie) {
                    self.end(desktop);
                }
            }
            Event::AllEnd => {
                self.waiting.clear();
                self.asked = None;
            }
            Event::Says(number, word) => {
                let Some(asked) = self.asked.as_mut().filter(|asked| asked.number == number) else { return };
                match asked.hear(word) {
                    Next::Nothing => {}
                    Next::Again => self.begin(),
                    Next::Allowed => self.end(desktop),
                }
            }
        }
    }
}

impl Program for Asking {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        if self.asked.is_none() {
            return Vec::new();
        }
        let mut screens: Vec<ScreenId> = desktop.screens.iter().map(|screen| screen.id).collect();
        // The one with the window may have been unplugged.
        let chosen = self.screen.filter(|chosen| screens.contains(chosen)).or(screens.first().copied());
        if screens.is_empty() {
            screens.push(ScreenId::default());
        }
        let layer = |screen| Layer {
            name: "plumora-ask",
            screen,
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: 0,
            keys: if chosen.is_none_or(|chosen| chosen == screen) { Keys::Always } else { Keys::Never },
        };
        screens.into_iter().map(layer).collect()
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.heard.file())
    }

    fn listen(&mut self, desktop: &mut Desktop) -> bool {
        let events = self.heard.take();
        let is_new = !events.is_empty();
        for event in events {
            self.hear(event, desktop);
        }
        is_new
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let (all, there) = (ui.area(), arrives(ui, "dim"));
        ui.painter().fill(all, 0.0, DIM.fade(there));
        rise(ui, |ui| self.draw_panel(layer, ui, desktop))
    }
}

impl Asking {
    fn draw_panel(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        let Some(asked) = self.asked.as_mut().filter(|_| layer.keys == Keys::Always) else { return Look::default() };
        let does = ui.ctx.input.take_key(Key::Escape).then_some(Does::Cancel);
        let wide = WIDE.min(all.width() - 16.0);
        let (left, top) = (all.center().x - 0.5 * wide, all.center().y - 0.5 * self.high);
        let place = rect(left.round(), top.max(all.min.y + 8.0).round(), wide, self.high);
        panel(ui, place, CORNERS);
        let mut sheet = Sheet { ui, desktop, place, y: place.min.y + PAD };
        let does = does.or(sheet.show(asked, &mut self.focused));
        let high = sheet.y + PAD - place.min.y;
        if (high - self.high).abs() > 0.5 {
            self.high = high;
            ui.ctx.request_relayout();
        }
        match does {
            None => {}
            Some(Does::Answer) => asked.answer(),
            Some(Does::Again) => self.begin(),
            Some(Does::Cancel) => self.end(desktop),
            Some(Does::User(user)) => {
                (asked.user, asked.stand) = (user, Stand::Waits);
                self.begin();
            }
        }
        let blurred = Area::new(place.min.x as i32, place.min.y as i32, place.width() as i32, place.height() as i32);
        Look { input: None, blurred: blurred.rounded(CORNERS as i32) }
    }
}

struct Sheet<'a, 'b> {
    ui: &'a mut Ui<'b>,
    desktop: &'a Desktop,
    place: Rect,
    /// How far it is drawn.
    y: f32,
}

impl Sheet<'_, '_> {
    /// All that follows is drawn below it.
    fn line(&mut self, high: f32, space: f32) -> Rect {
        let line = rect(self.place.min.x + PAD, self.y, self.place.width() - 2.0 * PAD, high);
        self.y += high + space;
        line
    }

    fn text(&mut self, text: &str, style: &TextStyle, ink: Color, space: f32) {
        let wide = self.place.width() - 2.0 * PAD;
        let text = layout(self.ui, text, style, Some(wide));
        let line = self.line(text.size.y.ceil(), space);
        told_text(self.ui, ("text", line.min.y as i32), line, text.text());
        self.ui.painter().text(line.min, &text, ink);
    }

    fn show(&mut self, asked: &mut Asked, focused: &mut u32) -> Option<Does> {
        let words = &self.desktop.words;
        let (ink, quiet) = (self.ui.surface.text(), self.ui.surface.secondary());
        let sign = self.line(SIGN, 10.0);
        let accent = self.ui.ctx.theme.accent;
        self.ui.painter().icon(sign.center(), SIGN, icons::SHIELD, accent);
        let is_own = asked.user().number == User::own_number();
        let title = if is_own {
            words.say("Your password is needed").to_string()
        } else {
            words.fill("The password of {name} is needed", &[("name", &asked.user().name)])
        };
        self.text(&title, &TITLE, ink, 8.0);
        self.text(&asked.request.message, &TEXT, ink, 8.0);
        if let Some(program) = &asked.request.program {
            // As it is, also in a language that is written from the right.
            let program = format!("\u{2066}{program}\u{2069}");
            self.text(&words.fill("Asked by {program}", &[("program", &program)]), &ABOUT, quiet, 2.0);
        }
        self.text(&asked.request.action, &ABOUT, quiet, 14.0);
        let mut does = self.users(asked);
        if let Some(prompt) = &asked.prompt {
            let name = match prompt.text.as_str() {
                "" | "Password" => words.say("Password").to_string(),
                other => other.to_string(),
            };
            let (line, is_checked) = (self.line(FIELD, 10.0), asked.is_checked());
            let id = self.ui.name("field");
            let typed = &mut asked.typed;
            let is_secret = prompt.is_secret;
            let response = self.ui.at(id, line, |ui| {
                let field = TextField::new(name.as_str(), typed).width(line.width()).max_length(500);
                let field = if is_secret { field.password() } else { field };
                ui.add(if is_checked { field.read_only() } else { field })
            });
            let response = response.inner;
            if *focused != asked.number {
                *focused = asked.number;
                self.ui.ctx.set_focus(Some(response.id));
            }
            if response.submitted(self.ui) {
                does = Some(Does::Answer);
            }
        }
        if !asked.told.is_empty() {
            self.text(&asked.told, &ABOUT, ink, 8.0);
        }
        let problem = match asked.stand {
            Stand::Wrong if asked.told.is_empty() => Some(words.say("That was not right. Try again.")),
            Stand::Broken => Some(words.say("This computer cannot check a password: polkit is not complete.")),
            _ => None,
        };
        if let Some(problem) = problem {
            let ink = self.ui.ctx.theme.danger;
            self.text(problem, &TEXT, ink, 8.0);
        }
        self.buttons(asked).or(does)
    }

    /// Whose password it is to be, where there is more than one.
    fn users(&mut self, asked: &Asked) -> Option<Does> {
        let mut does = None;
        if asked.request.users.len() < 2 {
            return None;
        }
        for (number, user) in asked.request.users.iter().enumerate() {
            let line = self.line(USER, 2.0);
            let is = number == asked.user;
            let response = button(self.ui, ("user", number), line, is);
            told_choice(self.ui, &response, line, &user.name, is);
            if response.clicked && !is {
                does = Some(Does::User(number));
            }
            let ink = self.ui.surface.text();
            let text = layout(self.ui, &user.name, &NAME, Some(line.width() - 48.0));
            let is_mirrored = self.desktop.words.is_from_right();
            let left = if is_mirrored { line.max.x - 38.0 - text.size.x } else { line.min.x + 38.0 };
            let icon = if is_mirrored { line.max.x - 20.0 } else { line.min.x + 20.0 };
            self.ui.painter().icon(vec2(icon, line.center().y), 18.0, icons::USER, ink);
            self.ui.painter().text(vec2(left, (line.center().y - 0.5 * text.size.y).round()), &text, ink);
        }
        self.y += 10.0;
        does
    }

    fn buttons(&mut self, asked: &Asked) -> Option<Does> {
        const SPACE: f32 = 10.0;
        self.y += 6.0;
        let line = self.line(FIELD, 0.0);
        let half = 0.5 * (line.width() - SPACE);
        let mut parts = [rect(line.min.x, line.min.y, half, FIELD), rect(line.max.x - half, line.min.y, half, FIELD)];
        if self.desktop.words.is_from_right() {
            parts.reverse();
        }
        let words = &self.desktop.words;
        let mut does = None;
        let id = self.ui.name("cancel");
        let cancel = Button::new(words.say("Cancel")).width(half);
        around(self.ui, parts[0]);
        if self.ui.at(id, parts[0], |ui| ui.add(cancel)).inner.clicked {
            does = Some(Does::Cancel);
        }
        let (name, then) = match (&asked.helper, &asked.prompt) {
            (Some(_), Some(_)) => (words.say("Allow"), Does::Answer),
            // It waits for a finger or a card.
            (Some(_), None) => return does,
            (None, _) => (words.say("Try again"), Does::Again),
        };
        let id = self.ui.name("allow");
        if self.ui.at(id, parts[1], |ui| ui.add(Button::new(name).width(half).prominent())).inner.clicked {
            does = Some(then);
        }
        does
    }
}
