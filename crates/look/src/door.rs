//! What the locked screens and the login screen share: a clock, and a card with whoever is to show who they are.

use crate::told::told_text;
use std::path::Path;
use std::time::Duration;

use alovira::input::Key;
use alovira::text::TextAlign;
use alovira::{Color, Id, Rect, ResponseExt, TextField, TextStyle, Ui, Weight, icons, rect, vec2};

use crate::arrows::spot;
use crate::desktop::{Desktop, hours};
use crate::parts::{button, panel};
use crate::pictures::{Icon, show_face};
use crate::text::layout;

/// So that white can be read on every wallpaper.
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.32);
/// The clock gives way where there is no more room than this.
const LEAST: f32 = 92.0;
const CORNERS: f32 = 16.0;
const WIDE: f32 = 340.0;
const PAD: f32 = 20.0;
const FIELD: f32 = 38.0;
const FACE: f32 = 56.0;

const DATE: TextStyle = TextStyle::new(20.0).weight(Weight::Medium).align(TextAlign::Center).max_lines(1);
const NAME: TextStyle = TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center).max_lines(1);
const NEWS: TextStyle = TextStyle::new(15.0).align(TextAlign::Center).max_lines(1);
const TEXT: TextStyle = TextStyle::new(13.0).align(TextAlign::Center).max_lines(4);

/// Makes the wallpaper dark enough for white letters.
pub fn dim(ui: &mut Ui) {
    let all = ui.area();
    ui.painter().fill(all, 0.0, DIM);
}

/// The time and the date in the middle of the room, and lines below them.
pub fn clock(ui: &mut Ui, desktop: &Desktop, room: Rect, news: &[String]) {
    let now = plumora_words::now();
    let gone = Duration::new(now.second().unsigned_abs().into(), now.subsec_nanosecond().unsigned_abs());
    ui.ctx.request_repaint_after(Duration::from_secs(60).saturating_sub(gone).max(Duration::from_millis(1)));
    if room.height() < LEAST {
        return;
    }
    let words = &desktop.words;
    let time = words.time(now.time(), hours(&desktop.settings, words), false);
    let size = (0.34 * room.height()).clamp(40.0, 104.0);
    let style = TextStyle::new(size).weight(Weight::Semibold).align(TextAlign::Center).max_lines(1);
    let time = layout(ui, &time, &style, Some(room.width()));
    let date = layout(ui, &words.long_date(now.date()), &DATE, Some(room.width()));
    let news: Vec<_> =
        news.iter().map(|line| layout(ui, line, &NEWS, Some((room.width() - 48.0).min(560.0)))).collect();
    let under: f32 = news.iter().map(|line| line.size.y + 6.0).sum();
    let top = (room.center().y - 0.5 * (time.size.y + date.size.y + under)).max(room.min.y + 4.0).round();
    told_text(ui, "time", room, &format!("{}, {}", time.text(), date.text()));
    ui.painter().text(vec2(room.min.x, top), &time, Color::WHITE);
    ui.painter().text(vec2(room.min.x, top + time.size.y), &date, Color::WHITE.fade(0.9));
    let mut y = top + time.size.y + date.size.y + 10.0;
    for (number, line) in news.into_iter().enumerate() {
        told_text(ui, ("news", number), room, line.text());
        ui.painter().text(vec2((room.center().x - 0.5 * line.size.x).round(), y), &line, Color::WHITE.fade(0.9));
        y += line.size.y + 6.0;
    }
}

/// The picture that a person has chosen, or a sign for a person.
pub fn face(ui: &mut Ui, place: Rect, own: Option<&Path>) {
    let round = 0.5 * place.width();
    let own = own.filter(|own| own.is_file()).map(|own| Icon::File(own.into(), 0));
    if own.is_some_and(|own| show_face(ui, place, round, &own)) {
        return;
    }
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, round, accent.fade(0.18));
    ui.painter().icon(place.center(), round, icons::USER, accent);
}

pub struct Card<'a, 'b> {
    pub ui: &'a mut Ui<'b>,
    pub desktop: &'a Desktop,
    place: Rect,
    /// How far it is drawn.
    y: f32,
}

/// What somebody is asked for.
pub struct Question<'a> {
    pub name: &'a str,
    pub is_secret: bool,
    /// Nobody can type while it is looked at.
    pub is_checked: bool,
    /// Nothing else on the screen wants the keys.
    pub is_alone: bool,
    /// Whether somebody wants to see what they type. Nothing if they are not asked.
    pub sees: Option<&'a mut bool>,
}

impl<'a, 'b> Card<'a, 'b> {
    /// Draws a card in this room, as high as what is on it, and says where it lies. On a small screen what lies above it
    /// gives way.
    pub fn show<R>(
        ui: &'a mut Ui<'b>,
        desktop: &'a Desktop,
        room: Rect,
        what: impl FnOnce(&mut Card<'_, 'b>) -> R,
    ) -> (R, Rect) {
        // Known from the last picture.
        let id = ui.name("high");
        let high: f32 = ui.ctx.get::<f32>(id).max(FACE);
        let free = room.height() - high;
        let top = room.min.y + (0.62 * free).max(free - 140.0).min(free - 24.0).max(0.0);
        let wide = WIDE.min(room.width() - 24.0);
        let place = rect((room.center().x - 0.5 * wide).round(), top.round(), wide, high);
        panel(ui, place, CORNERS);
        let mut card = Card { ui, desktop, place, y: place.min.y + PAD };
        let is = what(&mut card);
        let drawn = card.y + PAD - place.min.y;
        if (drawn - high).abs() > 0.5 {
            card.ui.ctx.set(id, drawn);
            card.ui.ctx.request_relayout();
        }
        (is, place)
    }

    /// The picture and the name of a person.
    pub fn person(&mut self, own: Option<&Path>, name: &str) {
        let place = rect(self.place.center().x - 0.5 * FACE, self.y, FACE, FACE);
        face(self.ui, place, own);
        self.y += FACE + 8.0;
        let ink = self.ui.surface.text();
        self.text(name, &NAME, ink);
        self.y += 12.0;
    }

    pub fn note(&mut self, note: &str, is_wrong: bool) {
        self.y += 10.0;
        let ink = if is_wrong { self.ui.ctx.theme.danger } else { self.ui.surface.secondary() };
        self.text(note, &TEXT, ink);
    }

    /// Caps Lock, and in which layout somebody types.
    pub fn typing(&mut self) {
        if self.desktop.typing.caps {
            self.note(self.desktop.words.say("Caps Lock is on."), true);
        }
        if let Some(layout) = &self.desktop.typing.layout {
            // As XKB writes it, also in a language that is written from the right.
            self.note(&format!("\u{2066}{layout}\u{2069}"), false);
        }
    }

    fn text(&mut self, text: &str, style: &TextStyle, ink: Color) {
        let wide = self.place.width() - 2.0 * PAD;
        let text = layout(self.ui, text, style, Some(wide));
        told_text(self.ui, ("text", self.y as i32), self.place, text.text());
        self.ui.painter().text(vec2(self.place.min.x + PAD, self.y), &text, ink);
        self.y += text.size.y.ceil();
    }

    /// The field for the answer, and whether somebody gives it now.
    pub fn field(&mut self, question: Question, typed: &mut String) -> bool {
        const SPACE: f32 = 8.0;
        let Question { name, is_secret, is_checked, is_alone, sees } = question;
        let line = rect(self.place.min.x + PAD, self.y, self.place.width() - 2.0 * PAD, FIELD);
        self.y += FIELD;
        let is_mirrored = self.desktop.words.is_from_right();
        let from_start = |far: f32, wide: f32| {
            let left = if is_mirrored { line.max.x - far - wide } else { line.min.x + far };
            rect(left, line.min.y, wide, FIELD)
        };
        let sees = sees.filter(|_| is_secret);
        let buttons = if sees.is_some() { 2.0 } else { 1.0 };
        let long = line.width() - buttons * (FIELD + SPACE);
        let is_hidden = is_secret && sees.as_ref().is_none_or(|sees| !**sees);
        // It keeps the keys when it asks for something else.
        let id = self.ui.name("field");
        let last: Option<Id> = self.ui.ctx.get(id.with("last"));
        let had_keys = is_alone || self.ui.ctx.focus().is_none_or(|focus| Some(focus) == last);
        // Whoever types means the field, wherever the keys are. The space bar presses a button.
        let is_typing = self.ui.is_enabled() && !self.ui.ctx.input.text.trim().is_empty();
        if let Some(last) = last.filter(|_| is_typing && !had_keys) {
            self.ui.ctx.set_focus(Some(last));
        }
        let response = self.ui.at(id, from_start(0.0, long), |ui| {
            let field = TextField::new(name, typed).width(long).max_length(500);
            let field = if is_hidden { field.password() } else { field };
            ui.add(if is_checked { field.read_only() } else { field })
        });
        let response = response.inner;
        self.ui.ctx.set(id.with("last"), Some(response.id));
        if had_keys || is_typing {
            self.ui.ctx.set_focus(Some(response.id));
        }
        if !is_alone {
            // Up and down go to the rest of the screen.
            spot(self.ui, &response, true);
        }
        let has_keys = self.ui.is_enabled() && self.ui.ctx.focus() == Some(response.id);
        let is_sent = response.submitted(self.ui) || has_keys && self.ui.ctx.input.take_key(Key::Enter);
        if let Some(sees) = sees {
            let place = from_start(long + SPACE, FIELD);
            if button(self.ui, "see", place, false).clicked {
                *sees = !*sees;
                self.ui.ctx.set_focus(Some(response.id));
            }
            let (icon, quiet) = (if *sees { icons::EYE_OFF } else { icons::EYE }, self.ui.surface.secondary());
            self.ui.painter().icon(place.center(), 18.0, icon, quiet);
        }
        let go = from_start(line.width() - FIELD, FIELD);
        let is_clicked = button(self.ui, "go", go, false).clicked;
        let accent = self.ui.ctx.theme.accent;
        let arrow = if is_mirrored { icons::ARROW_LEFT } else { icons::ARROW_RIGHT };
        self.ui.painter().icon(go.center(), 20.0, arrow, accent);
        is_sent || is_clicked
    }
}
