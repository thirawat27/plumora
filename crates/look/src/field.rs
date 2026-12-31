//! A field for one line of text. That of Alovira begins at the left in every language, and loses the number in front of a
//! word that is read from the right, as in `5 كم`.

use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use alovira::access::{AccessNode, Role};
use alovira::context::Command;
use alovira::input::Key;
use alovira::text::TextLayout;
use alovira::{Color, Corners, Cursor, Icon, Rect, Sense, TextStyle, Ui, Vec2, rect, vec2};

use crate::text::layout;

const TEXT: TextStyle = TextStyle::new(14.0).max_lines(1);
/// How long the caret is there, and how long it is not.
const BLINK: f64 = 0.55;
/// Between the ends of the field and its text, with an icon and without one.
const BEFORE: [f32; 2] = [38.0, 15.0];
const AFTER: f32 = 36.0;

#[derive(Debug)]
pub struct Field {
    /// At its start.
    icon: Option<Icon>,
    /// More letters are not taken.
    longest: usize,
    text: String,
    /// The byte before which the caret stands.
    caret: usize,
    /// This part is chosen, and the next letter takes its place.
    chosen: Option<Range<usize>>,
    /// When something was typed last.
    typed: f64,
}

/// A line, with the places between its letters.
struct Line {
    layout: Arc<TextLayout>,
    /// Each byte before which the caret can stand, and how far to the right that is.
    stops: Vec<(usize, f32)>,
}

impl Line {
    fn new(ui: &mut Ui, text: &str) -> Self {
        let layout = layout(ui, text, &TEXT, None);
        // It can begin with a sign that nobody sees.
        let hidden = layout.text().len().saturating_sub(text.len());
        let mut stops: Vec<(usize, f32)> = Vec::new();
        for place in text.char_indices().map(|(place, _)| place).chain([text.len()]) {
            stops.push((place, layout.caret(place + hidden).min.x));
        }
        Self { layout, stops }
    }

    fn x_of(&self, place: usize) -> f32 {
        self.stops.iter().find(|(at, _)| *at == place).map_or(0.0, |(_, x)| *x)
    }

    /// The next place to the left or to the right. Signs above a letter have none of their own.
    fn beside(&self, place: usize, is_right: bool) -> usize {
        let here = self.x_of(place);
        let far = |x: f32| if is_right { x - here } else { here - x };
        let there = self.stops.iter().filter(|(_, x)| far(*x) > 0.5);
        there.min_by(|(_, one), (_, other)| far(*one).total_cmp(&far(*other))).map_or(place, |(at, _)| *at)
    }

    fn nearest(&self, x: f32) -> usize {
        let far = |(_, one): &&(usize, f32), (_, other): &&(usize, f32)| (one - x).abs().total_cmp(&(other - x).abs());
        self.stops.iter().min_by(far).map_or(0, |(at, _)| *at)
    }
}

impl Default for Field {
    /// For a search. Longer texts find nothing.
    fn default() -> Self {
        Self::new(Some(Icon::Search), 200)
    }
}

impl Field {
    pub fn new(icon: Option<Icon>, longest: usize) -> Self {
        Self { icon, longest, text: String::new(), caret: 0, chosen: None, typed: 0.0 }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn clear(&mut self) {
        (self.text, self.caret, self.chosen) = (String::new(), 0, None);
    }

    /// With a text to change. The first bytes of it are chosen, such as a name without its end.
    pub fn with(mut self, text: &str, chosen: usize) -> Self {
        self.text = text.to_string();
        self.choose(0..self.text.floor_char_boundary(chosen));
        self
    }

    fn choose(&mut self, part: Range<usize>) {
        self.caret = part.end;
        self.chosen = Some(part).filter(|part| !part.is_empty());
    }

    /// Takes away what is chosen, and says whether that was something.
    fn cut_chosen(&mut self) -> bool {
        let Some(part) = self.chosen.take() else { return false };
        self.caret = part.start;
        self.text.drain(part);
        true
    }

    fn write(&mut self, new: &str) {
        self.cut_chosen();
        let room = self.longest.saturating_sub(self.text.chars().count());
        let new: String = new.chars().filter(|sign| !sign.is_control()).take(room).collect();
        self.text.insert_str(self.caret, &new);
        self.caret += new.len();
    }

    /// Takes away what stands before or after the caret: a letter, or a word.
    fn cut(&mut self, is_before: bool, is_word: bool) {
        if self.cut_chosen() {
            return;
        }
        let (before, after) = self.text.split_at(self.caret);
        let long = |mut signs: &mut dyn Iterator<Item = char>| {
            if !is_word {
                return signs.next().map_or(0, char::len_utf8);
            }
            let (mut long, mut in_word) = (0, false);
            for sign in &mut signs {
                if in_word && sign.is_whitespace() {
                    break;
                }
                in_word |= !sign.is_whitespace();
                long += sign.len_utf8();
            }
            long
        };
        if is_before {
            let long = long(&mut before.chars().rev());
            self.text.drain(self.caret - long..self.caret);
            self.caret -= long;
        } else {
            let long = long(&mut after.chars());
            self.text.drain(self.caret..self.caret + long);
        }
    }

    /// The keys that are left to it, and what was typed.
    fn follow(&mut self, ui: &mut Ui) -> bool {
        let command = ui.ctx.input.modifiers.command;
        let keys = ui.ctx.input.take_keys();
        let is_used = !keys.is_empty();
        for key in keys {
            match key {
                Key::Left | Key::Right => {
                    self.caret = Line::new(ui, &self.text).beside(self.caret, key == Key::Right);
                    self.chosen = None;
                }
                Key::Home => (self.caret, self.chosen) = (0, None),
                Key::End => (self.caret, self.chosen) = (self.text.len(), None),
                Key::Backspace => self.cut(true, command),
                Key::Delete => self.cut(false, command),
                Key::Char('a') if command => self.choose(0..self.text.len()),
                Key::Char('v') if command => ui.ctx.command(Command::Paste),
                Key::Char('c' | 'x') if command => {
                    if let Some(part) = self.chosen.clone() {
                        ui.ctx.copy_text(&self.text[part]);
                    }
                    if key == Key::Char('x') {
                        self.cut_chosen();
                    }
                }
                _ => {}
            }
        }
        let mut text = std::mem::take(&mut ui.ctx.input.text);
        text.extend(ui.ctx.input.paste.take());
        if !text.is_empty() {
            self.write(&text);
        }
        // The words that somebody still chooses stand where they will be written.
        let composes = !ui.ctx.input.composition.is_empty();
        is_used || !text.is_empty() || composes && self.cut_chosen()
    }

    pub fn show(&mut self, ui: &mut Ui, place: Rect, hint: &str, is_mirrored: bool) {
        let time = ui.ctx.time();
        if self.follow(ui) {
            self.typed = time;
        }
        let id = ui.name("field");
        let response = ui.interact(id, place, Sense::Click);
        ui.focusable(&response);
        ui.ctx.set_focus(Some(id));
        // Whoever has the field hears of it, and it gives the keys to no button.
        ui.ctx.keep_tab(id);
        if response.hovered {
            ui.ctx.set_cursor(Cursor::Text);
        }
        let from_start = |far: f32| if is_mirrored { place.max.x - far } else { place.min.x + far };
        let has_text = !self.text.is_empty() || !ui.ctx.input.composition.is_empty();
        let cross = Rect::from_center_size(vec2(from_start(place.width() - 21.0), place.center().y), Vec2::splat(20.0));
        if has_text {
            let response = ui.interact(id.with("clear"), cross, Sense::Click);
            if response.hovered {
                ui.ctx.set_cursor(Cursor::Hand);
            }
            if response.clicked {
                self.clear();
            }
        }
        let (fill, accent) = (ui.surface.fill(), ui.ctx.theme.accent);
        ui.painter().fill(place, Corners::Capsule, fill);
        let ring = accent.alpha(if ui.ctx.input.focused { 0.55 } else { 0.25 });
        ui.painter().stroke(place.expand(1.0), Corners::Capsule, 2.0, ring);
        let quiet = ui.surface.secondary();
        if let Some(icon) = self.icon {
            ui.painter().icon(vec2(from_start(23.0), place.center().y), 16.0, icon, quiet);
        }

        let composed = ui.ctx.input.composition.clone();
        let at = ui.ctx.input.composition_caret.filter(|at| composed.is_char_boundary(*at)).unwrap_or(composed.len());
        let (before, after) = self.text.split_at(self.caret);
        let line = Line::new(ui, &[before, &composed, after].concat());
        let (one, other) = (from_start(BEFORE[usize::from(self.icon.is_none())]), from_start(place.width() - AFTER));
        let inner = rect(one.min(other), place.min.y, (one - other).abs(), place.height());
        let (wide, caret) = (line.layout.size.x, line.x_of(self.caret + at));
        // Everything that fits begins at the start, and of a longer text one sees where the caret is.
        let left = match (wide <= inner.width(), is_mirrored) {
            (true, false) => 0.0,
            (true, true) => inner.width() - wide,
            (false, _) => (inner.width() / 2.0 - caret).clamp(inner.width() - wide - 2.0, 0.0),
        };
        let origin = vec2(inner.min.x + left, (place.center().y - line.layout.size.y / 2.0).round());
        if response.pressed
            && let Some(pointer) = ui.ctx.input.pointer
        {
            let place = line.nearest(pointer.x - origin.x);
            (self.caret, self.chosen, self.typed) = (self.without(&composed, place), None, time);
        }
        if response.double_clicked {
            self.choose(0..self.text.len());
        }
        if has_text {
            let ink = ui.surface.text();
            let mut painter = ui.painter().clipped(inner.expand(2.0));
            let part = |part: &Range<usize>| {
                let (one, other) = (line.x_of(part.start), line.x_of(part.end));
                rect(origin.x + one.min(other), origin.y, (one - other).abs(), line.layout.size.y)
            };
            if let Some(chosen) = &self.chosen {
                painter.fill(part(chosen), Corners::Round(3.0), accent.alpha(0.3));
            }
            if !composed.is_empty() {
                let below = part(&(self.caret..self.caret + composed.len()));
                painter.fill(rect(below.min.x, below.max.y - 1.0, below.width(), 1.5), 0.0, accent);
            }
            painter.text(origin, &line.layout, ink);
        } else {
            let hint = layout(ui, hint, &TEXT, Some(inner.width()));
            // Beside the caret.
            let left = if is_mirrored { inner.max.x - hint.size.x - 3.0 } else { inner.min.x + 4.0 };
            let ink = ui.surface.secondary().fade(0.85);
            ui.painter().text(vec2(left, (place.center().y - hint.size.y / 2.0).round()), &hint, ink);
        }
        self.show_caret(ui, vec2(origin.x + caret, place.center().y), time);
        if has_text {
            let dark = ui.ctx.theme.dark;
            ui.painter().fill(cross.shrink(1.5), Corners::Capsule, quiet.fade(0.8));
            let ink = if dark { Color::BLACK } else { Color::WHITE };
            ui.painter().icon(cross.center(), 11.0, Icon::Close, ink);
        }
        let role = if self.icon == Some(Icon::Search) { Role::SearchInput } else { Role::TextInput };
        ui.describe(|| AccessNode::new(id, role, place, hint).value(self.text.clone()));
    }

    /// The place in the text for one in the line, in which the words stand as well that somebody still chooses.
    fn without(&self, composed: &str, place: usize) -> usize {
        if place <= self.caret { place } else { place.saturating_sub(composed.len()).max(self.caret) }
    }

    fn show_caret(&self, ui: &mut Ui, middle: Vec2, time: f64) {
        if !ui.ctx.input.focused {
            return;
        }
        // The list of words of an input method opens beside it.
        ui.ctx.set_text_caret(rect(middle.x.round(), middle.y - 9.0, 2.0, 18.0));
        let since = (time - self.typed).rem_euclid(2.0 * BLINK);
        if since < BLINK && self.chosen.is_none() {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(rect(middle.x.round(), middle.y - 9.0, 2.0, 18.0), Corners::Round(1.0), accent);
        }
        let next = if since < BLINK { BLINK - since } else { 2.0 * BLINK - since };
        ui.ctx.request_repaint_after(Duration::from_secs_f64(next.max(0.01)));
    }

    /// So that the caret does not blink away while the field opens.
    pub fn begin(&mut self, time: f64) {
        self.typed = time;
    }
}

/// Types without a screen, each thing in a picture of its own.
#[cfg(test)]
fn typed(ctx: &mut alovira::Context, field: &mut Field, events: Vec<alovira::input::Event>) {
    for event in events {
        ctx.run(alovira::context::Viewport::new(vec2(400.0, 100.0), 1.0), 0.0, [event], |ctx| {
            Ui::root(ctx, |ui| field.show(ui, rect(0.0, 0.0, 400.0, 38.0), "Search", false));
        });
    }
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::input::{Event, Key, Modifiers};
    use alovira::text::TextEngine;
    use alovira::{Context, Sense, Ui, rect, vec2};

    use super::{Field, typed};

    #[test]
    fn it_writes_what_is_typed() {
        let mut ctx = Context::new(TextEngine::new());
        let mut field = Field::default();
        let mut keys = |events: Vec<Event>| {
            typed(&mut ctx, &mut field, events);
            field.text().to_string()
        };
        let command = |on| Event::Modifiers(Modifiers { ctrl: on, command: on, ..Modifiers::default() });
        assert_eq!(keys(vec![Event::Text("5 กิโล".into())]), "5 กิโล");
        // The sign above the letter goes alone, as everywhere in Thai.
        assert_eq!(keys(vec![Event::Key(Key::Backspace)]), "5 กิโ");
        assert_eq!(keys(vec![Event::Key(Key::Home), Event::Key(Key::Delete), Event::Text("7".into())]), "7 กิโ");
        assert_eq!(keys(vec![Event::Key(Key::End), Event::Text(" fire fox".into())]), "7 กิโ fire fox");
        assert_eq!(keys(vec![command(true), Event::Key(Key::Backspace)]), "7 กิโ fire ");
        assert_eq!(keys(vec![Event::Key(Key::Char('a')), command(false), Event::Text("a".into())]), "a");
        assert_eq!(keys(vec![Event::Paste("b\nc".into())]), "abc");
        assert_eq!(keys(vec![Event::Text("ก".repeat(1000))]).chars().count(), 200);
        field.clear();
        typed(&mut ctx, &mut field, vec![Event::Key(Key::Backspace), Event::Key(Key::Delete), Event::Key(Key::Left)]);
        assert_eq!(field.text(), "");
    }

    #[test]
    fn a_name_is_chosen_without_its_end() {
        let mut ctx = Context::new(TextEngine::new());
        let mut field = Field::new(None, 200).with("รูป.png", "รูป".len());
        typed(&mut ctx, &mut field, vec![Event::Text("a".into())]);
        assert_eq!(field.text(), "a.png");
        let mut field = Field::new(None, 200).with("a.png", 1);
        typed(&mut ctx, &mut field, vec![Event::Key(Key::Backspace), Event::Key(Key::End), Event::Text("x".into())]);
        assert_eq!(field.text(), ".pngx");
    }

    #[test]
    fn an_input_method_writes_into_it() {
        let mut ctx = Context::new(TextEngine::new());
        let mut field = Field::new(None, 200).with("ab.txt", 1);
        // What is not finished is only shown.
        typed(&mut ctx, &mut field, vec![Event::Compose("にほ".into(), Some(3))]);
        assert_eq!(field.text(), "b.txt");
        typed(&mut ctx, &mut field, vec![Event::Compose("日本".into(), None)]);
        typed(&mut ctx, &mut field, vec![Event::Text("日本".into())]);
        typed(&mut ctx, &mut field, vec![Event::Compose(String::new(), None), Event::Text("c".into())]);
        assert_eq!(field.text(), "日本cb.txt");
        let caret = ctx.run(Viewport::new(vec2(400.0, 100.0), 1.0), 0.0, [], |ctx| {
            Ui::root(ctx, |ui| field.show(ui, rect(0.0, 0.0, 400.0, 38.0), "", false));
        });
        assert!(caret.text_caret.is_some_and(|caret| caret.min.x > 10.0 && caret.max.y < 38.0));
    }

    #[test]
    fn it_keeps_the_keys() {
        let (mut ctx, mut field, mut button) = (Context::new(TextEngine::new()), Field::default(), None);
        let mut tabs = 0;
        for event in [Event::Text("a".into()), Event::Key(Key::Tab), Event::Key(Key::Tab)] {
            ctx.run(Viewport::new(vec2(400.0, 100.0), 1.0), 0.0, [event], |ctx| {
                Ui::root(ctx, |ui| {
                    // The menu takes it before the field does.
                    tabs += usize::from(ui.ctx.input.take_key(Key::Tab));
                    field.show(ui, rect(0.0, 0.0, 400.0, 38.0), "Search", false);
                    let id = ui.name("button");
                    let response = ui.interact(id, rect(0.0, 50.0, 100.0, 38.0), Sense::Click);
                    ui.focusable(&response);
                    button = Some(id);
                });
            });
            assert!(ctx.focus().is_some() && ctx.focus() != button);
        }
        assert_eq!(tabs, 2);
    }
}
