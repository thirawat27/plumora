//! One message of a program, as it pops up.

use std::path::PathBuf;
use std::sync::Arc;

use alovira::access::{AccessNode, Role};
use alovira::input::Key;
use alovira::text::TextLayout;
use alovira::{Color, Corners, Icon, Rect, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_look::link::{Button, Notice, Weight as Urgency};
use plumora_look::{
    CALLS, Desktop, Field, Picture, button, ground, layout, panel, picture, show_face, show_icon, show_picture, spot,
};

pub const WIDTH: f32 = 372.0;
pub const CORNERS: f32 = 16.0;
/// The same in a list.
const FLAT: f32 = 12.0;
/// An answer is one line, and ends here.
pub const LONGEST: usize = 2000;

const PAD: f32 = 14.0;
/// The picture at its start, and the small icon on its corner.
const FACE: f32 = 44.0;
const BADGE: f32 = 20.0;
const CLOSE: f32 = 26.0;
/// Between the picture and the texts.
const SPACE: f32 = 12.0;
const BUTTON: f32 = 34.0;
const BETWEEN: f32 = 6.0;
/// So many buttons stand beside each other.
const BESIDE: usize = 3;
const BAR: f32 = 4.0;

const NAME: TextStyle = TextStyle::new(12.0).max_lines(1);
const TITLE: TextStyle = TextStyle::new(14.5).weight(Weight::Semibold).max_lines(2);
const TEXT: TextStyle = TextStyle::new(13.5);
const WORD: TextStyle = TextStyle::new(13.0).weight(Weight::Medium).max_lines(1);

const WARNING: Picture = picture!("notices", "warning");
const TIMER: Picture = picture!("notices", "timer");
const BATTERY: Picture = picture!("notices", "battery-low");
const ALARM: Picture = picture!("notices", "alarm");
const EVENT: Picture = picture!("notices", "calendar");
const REST: Picture = picture!("notices", "health");
const OWN: Picture = picture!("notices", "info");

/// What somebody does with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Close,
    /// Its program hears it.
    Choose(String),
    /// Opens the file that it is about, or the folder in which that lies.
    Open(PathBuf),
    Folder(PathBuf),
    /// Its program wants to hear nothing, so its window comes to the front.
    Raise,
    /// Opens the field for an answer, sends it, or leaves it.
    Reply,
    Send,
    Leave,
}

/// All that is on it, laid out.
pub struct Card<'a> {
    notice: &'a Notice,
    name: Arc<TextLayout>,
    title: Arc<TextLayout>,
    text: Option<Arc<TextLayout>>,
    words: Vec<(Does, Arc<TextLayout>)>,
    is_mirrored: bool,
    replies: bool,
    /// It lies in a list, and not on the windows.
    is_flat: bool,
    pub high: f32,
}

impl<'a> Card<'a> {
    /// The texts have so many lines. In a list it says how old it is.
    pub fn new(
        ui: &mut Ui,
        notice: &'a Notice,
        desktop: &Desktop,
        (lines, age): (usize, Option<&str>),
        replies: bool,
    ) -> Self {
        let words = &desktop.words;
        let wide = WIDTH - 2.0 * PAD - FACE - SPACE;
        // Many programs call themselves by the name of their file.
        let known = desktop.programs.called(&notice.from.program).map(|program| program.name.as_str());
        let name = match known.unwrap_or(&notice.from.name) {
            "" => words.say("A program"),
            name => name,
        };
        let named = age.map(|age| format!("{name} · {age}"));
        let name = layout(ui, named.as_deref().unwrap_or(name), &NAME, Some(wide - CLOSE));
        let title = layout(ui, &notice.title, &TITLE, Some(wide));
        let text = (!notice.text.is_empty()).then(|| layout(ui, &notice.text, &TEXT.max_lines(lines), Some(wide)));
        let mut buttons: Vec<(Does, &str)> = Vec::new();
        if let Some(reply) = &notice.reply {
            let said = |said: &'a str, usual| if said.is_empty() { words.say(usual) } else { said };
            if replies {
                buttons.push((Does::Send, said(&reply.send, "Send")));
            } else {
                buttons.extend(notice.buttons.iter().map(choice));
                buttons.push((Does::Reply, said(&reply.button, "Reply")));
            }
        } else {
            buttons.extend(notice.buttons.iter().map(choice));
        }
        if let Some(file) = &notice.file {
            buttons.push((Does::Open(file.clone()), words.say("Open")));
            buttons.push((Does::Folder(file.clone()), words.say("Open the folder")));
        }
        let count = buttons.len();
        let word = |(number, (does, text)): (usize, (Does, &str))| {
            // The last row can have fewer, and then each has more room.
            let beside = (count - number / BESIDE * BESIDE).min(BESIDE);
            let room = if replies { 0.4 * WIDTH } else { width_of(beside) } - 20.0;
            // One that is read from the right would be as wide as its room.
            let whole = layout(ui, text, &WORD, None);
            (does, if whole.size.x > room { layout(ui, text, &WORD, Some(room)) } else { whole })
        };
        let words: Vec<_> = buttons.into_iter().enumerate().map(word).collect();
        let mut high = PAD + name.size.y + 2.0 + title.size.y;
        high += text.as_ref().map_or(0.0, |text| 3.0 + text.size.y);
        high += if notice.done.is_some() { 10.0 + BAR } else { 0.0 };
        high = high.max(PAD + FACE);
        let rows = words.len().div_ceil(BESIDE) as f32;
        high += if rows > 0.0 { SPACE + rows * (BUTTON + BETWEEN) - BETWEEN } else { 0.0 };
        let is_mirrored = desktop.words.is_from_right();
        Self {
            notice,
            name,
            title,
            text,
            words,
            is_mirrored,
            replies,
            is_flat: age.is_some(),
            high: (high + PAD).ceil(),
        }
    }

    /// Something that begins so far from the side where lines begin.
    fn place(&self, card: Rect, from: f32, y: f32, size: Vec2) -> Rect {
        let x = if self.is_mirrored { card.max.x - from - size.x } else { card.min.x + from };
        rect(x, y, size.x, size.y)
    }

    pub fn show(&self, ui: &mut Ui, card: Rect, desktop: &Desktop, field: Option<&mut Field>) -> Option<Does> {
        let notice = self.notice;
        let mut does = None;
        let id = ui.name("card");
        ui.describe(|| {
            let name = format!("{}: {}", notice.from.name, notice.title);
            AccessNode::new(id, Role::Group, card, &name).value(notice.text.clone())
        });
        let corners = if self.is_flat { FLAT } else { CORNERS };
        if self.is_flat {
            ground(ui, card)
        } else {
            panel(ui, card, CORNERS)
        }
        let whole = ui.interact(id, card, alovira::Sense::Click);
        let mut is_chosen = whole.clicked;
        if self.is_flat {
            ui.focusable(&whole);
            spot(ui, &whole, false);
            ui.focus_ring(id, card, corners);
            is_chosen |= whole.focused && (ui.ctx.input.take_key(Key::Enter) || ui.ctx.input.take_key(Key::Space));
        }
        if is_chosen && !self.replies {
            does = Some(match &notice.file {
                Some(file) => Does::Open(file.clone()),
                None if notice.opens => Does::Choose(Button::WHOLE.into()),
                None => Does::Raise,
            });
        }
        if whole.hovered && !self.replies {
            let light = ui.surface.fill().fade(0.35);
            ui.painter().fill(card, Corners::Round(corners), light);
        }
        if notice.weight == Urgency::Urgent {
            ui.painter().stroke(card, corners, 2.0, CALLS);
        }
        self.show_face(ui, card, desktop);
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        let (from, mut y) = (PAD + FACE + SPACE, card.min.y + PAD);
        for (text, ink, space) in
            [(Some(&self.name), quiet, 2.0), (Some(&self.title), ink, 3.0), (self.text.as_ref(), ink, 0.0)]
        {
            let Some(text) = text else { continue };
            let place = self.place(card, from, y, text.size);
            ui.painter().text(
                vec2(place.min.x.round(), y.round()),
                text,
                if space == 0.0 { ink.fade(0.85) } else { ink },
            );
            y += text.size.y + space;
        }
        if let Some(done) = notice.done {
            let all = self.place(card, from, y + 8.0, vec2(WIDTH - from - PAD, BAR));
            self.show_done(ui, all, done);
        }
        let end = vec2(WIDTH - PAD + 5.0 - CLOSE, card.min.y + PAD - 6.0);
        let cross = self.place(card, end.x, end.y, vec2(CLOSE, CLOSE));
        let response = button(ui, "close", cross, false);
        ui.painter().icon(cross.center(), 12.0, Icon::Close, quiet);
        ui.describe(|| AccessNode::new(response.id, Role::Button, cross, desktop.words.say("Close")));
        if response.clicked {
            does = Some(Does::Close);
        }
        self.show_words(ui, card, desktop, field).or(does)
    }

    /// What it is about, with the program that says it on its corner. Without that the program stands there alone.
    fn show_face(&self, ui: &mut Ui, card: Rect, desktop: &Desktop) {
        let notice = self.notice;
        let place = self.place(card, PAD, card.min.y + PAD, Vec2::splat(FACE));
        let pixels = |points: f32| (points * ui.ctx.pixels_per_point()).round() as u32;
        let (large, small) = (pixels(FACE), pixels(BADGE));
        let program = |pixels| {
            let known =
                desktop.programs.called(&notice.from.program).map(|program| desktop.programs.icon(program, pixels));
            known.or_else(|| desktop.programs.icon_drawn(&notice.icon, pixels))
        };
        let picture = notice.picture.as_ref().and_then(|picture| desktop.programs.icon_drawn(picture, large));
        if picture.is_some_and(|picture| show_face(ui, place, 10.0, &picture)) {
            if let Some(icon) = program(small) {
                let corner = self.place(card, PAD + FACE - BADGE + 5.0, place.max.y - BADGE + 5.0, Vec2::splat(BADGE));
                show_icon(ui, corner, &icon);
            }
            return;
        }
        let is_own = notice.from.program == "plumora";
        match program(large).filter(|_| !is_own) {
            Some(icon) => show_icon(ui, place, &icon),
            None if is_own && notice.icon.name == "timer" => show_picture(ui, place, TIMER),
            None if is_own && notice.icon.name == "battery-low" => show_picture(ui, place, BATTERY),
            None if is_own && notice.icon.name == "alarm" => show_picture(ui, place, ALARM),
            None if is_own && notice.icon.name == "calendar" => show_picture(ui, place, EVENT),
            None if is_own && notice.icon.name == "health" => show_picture(ui, place, REST),
            None if notice.weight == Urgency::Urgent => show_picture(ui, place, WARNING),
            None => show_picture(ui, place, OWN),
        }
    }

    fn show_done(&self, ui: &mut Ui, all: Rect, done: u8) {
        let id = ui.name("done");
        let part = ui.ctx.animate(id, f32::from(done) / 100.0, alovira::Motion::SMOOTH).clamp(0.0, 1.0);
        let (ground, accent) = (ui.surface.fill(), ui.ctx.theme.accent);
        ui.painter().fill(all, Corners::Capsule, ground);
        let wide = (all.width() * part).max(BAR);
        let x = if self.is_mirrored { all.max.x - wide } else { all.min.x };
        ui.painter().fill(rect(x, all.min.y, wide, BAR), Corners::Capsule, accent);
        ui.describe(|| AccessNode::new(id, Role::Progress, all, "").value(format!("{done} %")));
    }

    /// The buttons, or the field for an answer with one beside it.
    fn show_words(&self, ui: &mut Ui, card: Rect, desktop: &Desktop, field: Option<&mut Field>) -> Option<Does> {
        let rows = self.words.len().div_ceil(BESIDE);
        let first = card.max.y - PAD - rows as f32 * (BUTTON + BETWEEN) + BETWEEN;
        let wide = WIDTH - 2.0 * PAD;
        if let (Some(field), Some((send, text))) = (field, self.words.first()) {
            let own = (text.size.x + 28.0).max(64.0);
            let place = self.place(card, PAD + 1.0, first + 1.0, vec2(wide - own - BETWEEN - 4.0, BUTTON - 2.0));
            let hint = self.notice.reply.as_ref().map(|reply| reply.hint.as_str()).filter(|hint| !hint.is_empty());
            field.show(ui, place, hint.unwrap_or(desktop.words.say("Write an answer")), self.is_mirrored);
            let place = self.place(card, PAD + wide - own, first, vec2(own, BUTTON));
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(place, Corners::Round(12.0), accent);
            return show_word(ui, "send", place, text, Color::WHITE).then(|| send.clone());
        }
        let mut does = None;
        for (row, words) in self.words.chunks(BESIDE).enumerate() {
            let own = width_of(words.len());
            for (column, (does_it, text)) in words.iter().enumerate() {
                let from = PAD + column as f32 * (own + BETWEEN);
                let y = first + row as f32 * (BUTTON + BETWEEN);
                let place = self.place(card, from, y, vec2(own, BUTTON));
                let ground = ui.surface.fill();
                ui.painter().fill(place, Corners::Round(12.0), ground);
                let ink = ui.surface.text();
                if show_word(ui, (row, column), place, text, ink) {
                    does = Some(does_it.clone());
                }
            }
        }
        does
    }
}

/// Of each of so many buttons in a row.
fn width_of(beside: usize) -> f32 {
    (WIDTH - 2.0 * PAD - BETWEEN * (beside - 1) as f32) / beside as f32
}

fn choice(button: &Button) -> (Does, &str) {
    (Does::Choose(button.name.clone()), button.text.as_str())
}

/// Says whether it was clicked.
fn show_word(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, text: &Arc<TextLayout>, ink: Color) -> bool {
    let response = button(ui, name, place, false);
    let at = place.center() - text.size * 0.5;
    ui.painter().text(vec2(at.x.round(), at.y.round()), text, ink);
    ui.describe(|| AccessNode::new(response.id, Role::Button, place, text.text()));
    response.clicked
}
