//! The window itself. It is as high as what it asks, and its buttons are at its foot.

use std::os::fd::BorrowedFd;

use alovira::access::{AccessNode, Role};
use alovira::input::Key;
use alovira::text::{TextEngine, TextLayout};
use alovira::{Button, Icon, Progress, Rect, ResponseExt, Spinner, TextField, TextStyle, Ui, Weight, rect, vec2};
use plumora_base::Heard;
use plumora_look::surface::OwnWindow;
use plumora_look::words::to_say;
use plumora_look::{
    Buttons, Desktop, Field, Program, around, button, follow_arrows, layout, rolls, told_heading, told_text,
};

use crate::wanted::{Kind, Step, Wanted, shown};

const NAME: &str = "plumora-page";
const WIDE: f32 = 460.0;
const PAD: f32 = 22.0;
const TOP: f32 = 20.0;
const GAP: f32 = 14.0;
const FIELD: f32 = 36.0;
const ROW: f32 = 36.0;
const FOOT: f32 = 76.0;
/// A longer text scrolls.
const MOST_TEXT: f32 = 300.0;
const MOST_ROWS: usize = 8;
/// Of what somebody writes, in letters.
const LONGEST: usize = 2000;

const TITLE: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold).max_lines(4);
const TEXT: TextStyle = TextStyle::new(14.0);
const LINE: TextStyle = TextStyle::new(14.0).max_lines(1);
const NOTE: TextStyle = TextStyle::new(12.0).max_lines(1);

/// What comes in while the window is open.
pub enum Event {
    Line(String),
    End,
}

#[derive(PartialEq, Eq)]
enum End {
    Yes,
    No,
}

pub struct Page {
    wanted: Wanted,
    heard: Heard<Event>,
    asker: String,
    size: (u32, u32),
    /// What is written, with all of it chosen at first.
    field: Field,
    /// The same where nobody may see it.
    secret: String,
    /// Which of the choices are chosen.
    chosen: Vec<bool>,
    far: Option<f32>,
    now: String,
    end: Option<End>,
    is_ready: bool,
    /// Whether one of the buttons at the foot has the keyboard.
    on_button: bool,
}

impl Page {
    pub fn new(wanted: Wanted, heard: Heard<Event>, asker: String) -> Self {
        let (start, count) = match &wanted.kind {
            Kind::Write { start, .. } => (start.as_str(), 0),
            Kind::Choose { choices, .. } => ("", choices.len()),
            _ => ("", 0),
        };
        let field = Field::new(None, LONGEST).with(start, start.len());
        let mut chosen = vec![false; count];
        if let (Some(first), Kind::Choose { many: false, .. }) = (chosen.first_mut(), &wanted.kind) {
            *first = true;
        }
        let size = (WIDE as u32, high(&wanted).ceil() as u32);
        Self {
            wanted,
            heard,
            asker,
            size,
            field,
            secret: String::new(),
            chosen,
            far: None,
            now: String::new(),
            end: None,
            is_ready: false,
            on_button: false,
        }
    }

    pub fn answer(self) -> Option<Vec<String>> {
        if self.end != Some(End::Yes) {
            return None;
        }
        Some(match self.wanted.kind {
            Kind::Write { is_secret: true, .. } => vec![self.secret],
            Kind::Write { .. } => vec![self.field.text().to_string()],
            Kind::Choose { choices, .. } => {
                choices.into_iter().zip(self.chosen).filter(|(_, is)| *is).map(|(choice, _)| choice).collect()
            }
            Kind::Tell | Kind::Ask | Kind::Wait => Vec::new(),
        })
    }
}

/// How high the window has to be, before there is one.
fn high(wanted: &Wanted) -> f32 {
    let mut engine = TextEngine::new();
    let mut of = |text: &str, style: &TextStyle, wide: f32| match text {
        "" => 0.0,
        text => engine.layout(text, style, Some(wide)).size.y + GAP,
    };
    let title = of(&wanted.title, &TITLE, WIDE - 2.0 * PAD - 60.0).max(44.0);
    let text = of(&wanted.text, &TEXT, WIDE - 2.0 * PAD).min(MOST_TEXT);
    let rest = match &wanted.kind {
        Kind::Tell | Kind::Ask => 0.0,
        Kind::Write { .. } => FIELD + GAP,
        Kind::Choose { choices, .. } => choices.len().min(MOST_ROWS) as f32 * ROW + GAP,
        Kind::Wait => 50.0,
    };
    TOP + title + text + rest + FOOT
}

impl Program for Page {
    fn window(&self, _: &Desktop) -> Option<OwnWindow> {
        let least = (360, self.size.1.min(240));
        Some(OwnWindow { program: NAME, title: self.wanted.title.clone(), size: self.size, least })
    }

    fn is_done(&self) -> bool {
        self.end.is_some()
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.heard.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        let events = self.heard.take();
        let is_new = !events.is_empty();
        for event in events {
            match event {
                Event::End => self.end = Some(End::Yes),
                Event::Line(line) => match Step::read(&line) {
                    Step::Far(far) => self.far = Some(far),
                    Step::Now(now) => self.now = now,
                },
            }
        }
        is_new
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        let can = self.chosen.is_empty() || self.chosen.contains(&true);
        // Before a field or one of the choices takes them.
        let is_secret = matches!(self.wanted.kind, Kind::Write { is_secret: true, .. });
        let is_entered = can && !is_secret && self.wanted.kind != Kind::Wait && !self.on_button;
        let mut end = (is_entered && ui.ctx.input.take_key(Key::Enter)).then_some(End::Yes);
        if ui.ctx.input.take_key(Key::Escape) {
            end = Some(if self.wanted.kind == Kind::Tell { End::Yes } else { End::No });
        }
        let whole = ui.area();
        let mut sheet = Sheet { ui, desktop, whole, y: whole.min.y + TOP };
        sheet.title(&self.wanted.title);
        let foot = whole.max.y - FOOT;
        sheet.text(&self.wanted.text, foot);
        match &self.wanted.kind {
            Kind::Tell | Kind::Ask => {}
            Kind::Write { is_secret, .. } => {
                let name = if self.wanted.text.is_empty() { &self.wanted.title } else { &self.wanted.text };
                let line = sheet.line(FIELD);
                if !is_secret {
                    let is_mirrored = sheet.desktop.words.is_from_right();
                    self.field.show(sheet.ui, line, name, is_mirrored);
                } else if sheet.secret(line, name, &mut self.secret, !self.is_ready) {
                    end = Some(End::Yes);
                }
            }
            Kind::Choose { choices, many } => sheet.choices(choices, &mut self.chosen, *many, foot),
            Kind::Wait => sheet.far(self.far, &self.now),
        }
        self.is_ready = true;
        end = sheet.foot(&self.wanted, &self.asker, can, &mut self.on_button).or(end);
        if end.is_some() {
            self.end = end;
        }
    }
}

struct Sheet<'a, 'b> {
    ui: &'a mut Ui<'b>,
    desktop: &'a Desktop,
    whole: Rect,
    /// How far it is drawn.
    y: f32,
}

impl Sheet<'_, '_> {
    /// All that follows is drawn below it.
    fn line(&mut self, high: f32) -> Rect {
        let line = rect(self.whole.min.x + PAD, self.y, self.whole.width() - 2.0 * PAD, high);
        self.y += high + GAP;
        line
    }

    /// Where a text begins in a line, which depends on its language.
    fn start(&self, line: Rect, text: &TextLayout) -> f32 {
        if self.desktop.words.is_from_right() { line.max.x - text.size.x } else { line.min.x }
    }

    fn title(&mut self, title: &str) {
        let (left, right) = Buttons::of(&self.desktop.settings, &self.desktop.words).room();
        let place = rect(self.whole.min.x + PAD.max(left + GAP), self.y, 0.0, 0.0);
        let wide = self.whole.max.x - PAD.max(right + GAP) - place.min.x;
        let text = layout(self.ui, title, &TITLE, Some(wide));
        let line = rect(place.min.x, self.y, wide, text.size.y);
        let (at, ink) = (vec2(self.start(line, &text), line.min.y), self.ui.surface.text());
        told_heading(self.ui, "title", line, title);
        self.ui.painter().text(at, &text, ink);
        self.y += (text.size.y + GAP).max(44.0);
    }

    fn text(&mut self, text: &str, foot: f32) {
        if text.is_empty() {
            return;
        }
        let wide = self.whole.width() - 2.0 * PAD;
        let laid = layout(self.ui, text, &TEXT, Some(wide));
        let line = self.line(laid.size.y.ceil().min(MOST_TEXT - GAP).min((foot - self.y).max(40.0)));
        told_text(self.ui, "text", line, text);
        let (at, ink) = (self.start(line, &laid), self.ui.surface.secondary());
        if laid.size.y <= line.height() + 0.5 {
            self.ui.painter().text(vec2(at, line.min.y), &laid, ink);
            return;
        }
        let name = self.ui.name("long");
        let (area, scroll) = rolls(line, 0.75 * PAD);
        self.ui.at(name, area, |ui| {
            scroll.show(ui, |ui| {
                let place = ui.allocate(vec2(wide, laid.size.y));
                ui.painter().text(vec2(at, place.min.y), &laid, ink);
            });
        });
    }

    /// Says whether Enter was pressed in it.
    fn secret(&mut self, line: Rect, name: &str, typed: &mut String, is_first: bool) -> bool {
        around(self.ui, line);
        let id = self.ui.name("field");
        let response = self
            .ui
            .at(id, line, |ui| ui.add(TextField::new(name, typed).width(line.width()).max_length(LONGEST).password()));
        if is_first {
            self.ui.ctx.set_focus(Some(response.inner.id));
        }
        response.inner.submitted(self.ui)
    }

    fn choices(&mut self, choices: &[String], chosen: &mut [bool], many: bool, foot: f32) {
        let place = rect(
            self.whole.min.x + PAD,
            self.y,
            self.whole.width() - 2.0 * PAD,
            ((foot - self.y) / ROW).floor().max(1.0) * ROW,
        );
        let moved = if many { None } else { arrows(self.ui, chosen) };
        if many {
            follow_arrows(self.ui);
        }
        let is_mirrored = self.desktop.words.is_from_right();
        let (id, mut clicked) = (self.ui.name("choices"), None);
        let (area, scroll) = rolls(place, 0.75 * PAD);
        let scroll = || scroll.clone();
        self.ui.at(id, area, |ui| {
            ui.spacing = 0.0;
            if let Some(at) = moved {
                let (now, top) = (scroll().offset(ui), at as f32 * ROW);
                scroll().scroll_to(ui, vec2(now.x, now.y.clamp((top + ROW - place.height()).max(0.0), top)));
            }
            scroll().show_rows(ui, ROW, choices.len(), |ui, seen| {
                for at in seen {
                    if row(ui, at, &choices[at], chosen[at], many, is_mirrored) {
                        clicked = Some(at);
                    }
                }
            });
        });
        if let Some(at) = clicked {
            if many {
                chosen[at] = !chosen[at];
            } else {
                chosen.fill(false);
                chosen[at] = true;
            }
            self.ui.ctx.request_repaint();
        }
    }

    fn far(&mut self, far: Option<f32>, now: &str) {
        let line = self.line(20.0);
        let (words, quiet) = (&self.desktop.words, self.ui.surface.secondary());
        let now = if now.is_empty() { words.say("One moment …") } else { now };
        let (id, name) = (self.ui.name("far"), now.to_string());
        let mut from = line;
        if let Some(far) = far {
            let bar = self.line(6.0);
            self.ui.at(id, bar, |ui| ui.add(Progress::new(name.as_str(), far).width(bar.width())));
        } else {
            let is_mirrored = words.is_from_right();
            let left = if is_mirrored { line.max.x - 18.0 } else { line.min.x };
            self.ui.at(id, rect(left, line.min.y, 18.0, 18.0), |ui| ui.add(Spinner::default().diameter(18.0)));
            from = if is_mirrored {
                rect(line.min.x, line.min.y, line.width() - 28.0, line.height())
            } else {
                rect(line.min.x + 28.0, line.min.y, line.width() - 28.0, line.height())
            };
        }
        let text = layout(self.ui, now, &LINE, Some(from.width()));
        told_text(self.ui, "now", from, now);
        let at = vec2(self.start(from, &text), from.center().y - 0.5 * text.size.y);
        self.ui.painter().text(at, &text, quiet);
    }

    /// The buttons, and who asks.
    fn foot(&mut self, wanted: &Wanted, asker: &str, can: bool, on_button: &mut bool) -> Option<End> {
        let words = &self.desktop.words;
        let (yes, no) = match wanted.kind {
            Kind::Tell => (Some(to_say("OK")), None),
            Kind::Ask => (Some(to_say("Yes")), Some(to_say("No"))),
            Kind::Write { .. } | Kind::Choose { .. } => (Some(to_say("OK")), Some(to_say("Cancel"))),
            Kind::Wait => (None, Some(to_say("Cancel"))),
        };
        let name = |own: &Option<String>, usual: &'static str| own.clone().unwrap_or_else(|| words.say(usual).into());
        let (yes, no) = (yes.map(|usual| name(&wanted.yes, usual)), no.map(|usual| name(&wanted.no, usual)));
        let top = self.whole.max.y - PAD - FIELD;
        let is_mirrored = words.is_from_right();
        let (mut from, mut end) = (PAD, None);
        *on_button = false;
        for (is, name) in [(End::Yes, yes), (End::No, no)].into_iter().filter_map(|(is, name)| Some((is, name?))) {
            let most = 0.5 * (self.whole.width() - 2.0 * PAD - 10.0);
            let wide = (layout(self.ui, &name, &LINE, None).size.x + 36.0).clamp(96.0, most);
            let left = if is_mirrored { self.whole.min.x + from } else { self.whole.max.x - from - wide };
            from += wide + 10.0;
            let (id, place) = (self.ui.name(("button", is == End::Yes)), rect(left, top, wide, FIELD));
            let button = Button::new(name.as_str()).width(wide);
            let button = if is == End::Yes { button.prominent() } else { button };
            let can = can || is == End::No;
            let response = self.ui.at(id, place, |ui| ui.enabled(can, |ui| ui.add(button))).inner;
            *on_button |= response.focused;
            if response.clicked {
                end = Some(is);
            }
        }
        let room = self.whole.width() - from - PAD - 8.0;
        if !asker.is_empty() && room > 60.0 {
            let asker = format!("\u{2068}{asker}\u{2069}");
            let note = self.desktop.words.fill("Asked by {program}", &[("program", &asker)]);
            let text = layout(self.ui, &note, &NOTE, Some(room));
            let line = rect(self.whole.min.x + if is_mirrored { from + 8.0 } else { PAD }, top, room, FIELD);
            told_text(self.ui, "asker", line, &note);
            let (at, quiet) = (self.start(line, &text), self.ui.surface.secondary());
            self.ui.painter().text(vec2(at, line.center().y - 0.5 * text.size.y), &text, quiet);
        }
        end
    }
}

/// Goes to those above or below, and says which the last one is.
fn arrows(ui: &mut Ui, chosen: &mut [bool]) -> Option<usize> {
    let from = chosen.iter().position(|is| *is).unwrap_or(0);
    let mut at = from;
    while ui.ctx.input.take_key(Key::Up) {
        at = at.saturating_sub(1);
    }
    while ui.ctx.input.take_key(Key::Down) {
        at = (at + 1).min(chosen.len().saturating_sub(1));
    }
    if at == from {
        return None;
    }
    chosen.fill(false);
    chosen[at] = true;
    Some(at)
}

fn row(ui: &mut Ui, at: usize, choice: &str, is: bool, many: bool, is_mirrored: bool) -> bool {
    let place = ui.allocate(vec2(ui.available_width(), ROW)).expand2(vec2(0.0, -1.0));
    if is {
        let color = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.45 } else { 0.14 });
        ui.painter().fill(place, 10.0, color);
    }
    let response = button(ui, ("choice", at), place, false);
    let choice = shown(choice, 1, 300);
    let room = place.width() - if many { 54.0 } else { 24.0 };
    let text = layout(ui, &choice, &LINE, Some(room));
    let ink = ui.surface.text();
    let left = if is_mirrored { place.max.x - 12.0 - text.size.x } else { place.min.x + 12.0 };
    ui.painter().text(vec2(left, place.center().y - 0.5 * text.size.y), &text, ink);
    if many && is {
        let (x, accent) = (if is_mirrored { place.min.x + 20.0 } else { place.max.x - 20.0 }, ui.ctx.theme.accent);
        ui.painter().icon(vec2(x, place.center().y), 16.0, Icon::Check, accent);
    }
    let role = if many { Role::CheckBox } else { Role::ListItem };
    ui.describe(|| {
        let node = AccessNode::new(response.id, role, place, &choice);
        if many { node.toggled(is) } else { node.selected(is) }
    });
    response.clicked
}
