//! How one message is drawn, where it pops up and in the list.

use super::*;
use crate::notices::{self, Look as Mark, Marked, Message as Notice, Small};
use alovira::text::{Mark as Letters, TextLayout};
use std::sync::Arc;

const PICTURE: f32 = 44.0;
const HEAD: f32 = 20.0;
const BUTTON: f32 = 32.0;
const GAP: f32 = 8.0;
/// So many buttons stand side by side.
const IN_A_ROW: usize = 3;
const LONGEST_ANSWER: usize = 2_000;

/// The texts of a message in their size.
pub(super) struct Look {
    title: Option<Arc<TextLayout>>,
    text: Option<Arc<TextLayout>>,
    picture: f32,
    /// The rows of buttons, and whether an answer is typed.
    rows: usize,
    is_answered: bool,
    has_level: bool,
}

/// What the person has done with a message.
#[derive(Default)]
pub(super) struct Done {
    pub(super) is_closed: bool,
    /// Whether a part of it was clicked, and not the message itself.
    pub(super) is_used: bool,
}

impl Look {
    /// `is_popup` leaves more room for the text than the list does.
    pub(super) fn of(shell: &Shell, ui: &mut Ui, message: &Notice, width: f32, is_popup: bool) -> Self {
        let room = width - PICTURE - GAP - 4.0;
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(2);
        let plain = TextStyle::new(13.0).max_lines(if is_popup { 4 } else { 3 });
        let title = (!message.title.is_empty()).then(|| fitted(ui, &message.title, &[], &bold, room));
        let marks = marks(&message.text, ui.ctx.theme.accent);
        let text = &message.text.text;
        let text = (!text.is_empty()).then(|| fitted(ui, text, &marks, &plain, room));
        let is_answered = shell.answer.as_ref().is_some_and(|answer| answer.id == message.id);
        Self {
            title,
            text,
            picture: PICTURE,
            rows: buttons(message).div_ceil(IN_A_ROW),
            is_answered,
            has_level: message.level.is_some(),
        }
    }

    pub(super) fn height(&self) -> f32 {
        let line = |layout: &Option<Arc<TextLayout>>| layout.as_ref().map_or(0.0, |it| it.size.y + 2.0);
        let texts = HEAD + 2.0 + line(&self.title) + line(&self.text);
        let below = if self.is_answered { BUTTON + 4.0 } else { self.rows as f32 * (BUTTON + 6.0) - 6.0 };
        let below = if below > 0.0 { below + GAP } else { 0.0 };
        texts.max(self.picture + 2.0) + if self.has_level { 14.0 } else { 0.0 } + below
    }
}

/// How many buttons a message has. When its program has gone they would do nothing.
fn buttons(message: &Notice) -> usize {
    if message.is_open { message.actions.len() + usize::from(message.reply.is_some()) } else { 0 }
}

/// Without a width first: a line that is read from the right would stand at its end.
fn fitted(ui: &mut Ui, text: &str, marks: &[Span], style: &TextStyle, width: f32) -> Arc<TextLayout> {
    let layout = ui.layout_marked(text, marks, style, None);
    if layout.size.x <= width { layout } else { ui.layout_marked(text, marks, style, Some(width)) }
}

fn marks(text: &Marked, accent: Color) -> Vec<Span> {
    let mark = |look: Mark| match look {
        Mark::Bold => Letters::BOLD,
        Mark::Italic => Letters::ITALIC,
        Mark::Underlined => Letters::UNDERLINE,
        Mark::Link(_) => Letters::UNDERLINE.and(Letters::color(accent)),
    };
    text.parts.iter().map(|part| Span::new(part.range.clone(), mark(part.look))).collect()
}

/// More pictures than messages can be there at once. The oldest go for new ones.
const MOST_PICTURES: usize = 120;

type Known = Rc<RefCell<Vec<(u64, ImageId)>>>;

/// The pictures of messages that a view has in its own memory. What is not asked for in a while is
/// forgotten, and the pictures would stay behind.
fn known_images(ui: &mut Ui) -> Known {
    let id = Id::new("pictures of messages");
    let known = ui.ctx.get::<Known>(id);
    ui.ctx.set(id, known.clone());
    known
}

/// The picture of a message.
fn image(ui: &mut Ui, known: &Known, small: &Small) -> Option<ImageId> {
    let mut known = known.borrow_mut();
    if let Some((_, image)) = known.iter().find(|(number, _)| *number == small.number) {
        return Some(*image);
    }
    let image = ui.ctx.add_image(small.side, small.side, small.pixels.clone())?;
    if known.len() >= MOST_PICTURES {
        ui.ctx.remove_image(known.remove(0).1);
    }
    known.push((small.number, image));
    Some(image)
}

/// A small picture that is not of a message, from the same memory.
pub(super) fn small_picture(ui: &mut Ui, small: &Small) -> Option<ImageId> {
    let known = known_images(ui);
    image(ui, &known, small)
}

/// Drawings for the names that programs give their buttons.
fn sign(key: &str) -> Option<Icon> {
    Some(match key.strip_suffix("-symbolic").unwrap_or(key) {
        "media-playback-start" => icons::PLAY,
        "media-playback-pause" => icons::PAUSE,
        "media-skip-backward" | "media-seek-backward" => icons::SKIP_PREVIOUS,
        "media-skip-forward" | "media-seek-forward" => icons::SKIP_NEXT,
        "window-close" | "dialog-cancel" | "dialog-close" => icons::CLOSE,
        "dialog-ok" | "dialog-ok-apply" | "object-select" => icons::CHECK,
        "edit-delete" | "user-trash" => icons::TRASH,
        "mail-reply-sender" | "mail-reply" => icons::REPLY,
        "call-start" => icons::PHONE,
        "call-stop" => icons::PHONE_OFF,
        _ => return None,
    })
}

impl Shell {
    /// Draws a message from the top of a place on. `has_name` is for one that stands alone.
    pub(super) fn show_message(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        message: &Notice,
        look: Look,
        has_name: bool,
    ) -> Done {
        let mut done = Done::default();
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        self.show_picture(ui, self.turn(area, rect(area.min.x, area.min.y + 1.0, PICTURE, PICTURE)), message);
        let start = area.min.x + PICTURE + GAP + 4.0;
        let line = |shell: &Self, top: f32, end: f32, height: f32| {
            shell.turn(area, rect(start, top, area.max.x - start - end, height))
        };
        let small = TextStyle::new(12.0).max_lines(1);
        let since = self.time_since(message.when);
        let has_name = has_name && !message.sender.name.is_empty();
        let head = if has_name { format!("{} · {since}", message.sender.name) } else { since };
        self.write(ui, line(self, area.min.y, if has_name { 90.0 } else { 34.0 }, HEAD), &head, small, quiet);

        let place = self.turn(area, rect(area.max.x - 24.0, area.min.y - 2.0, 26.0, 24.0));
        let r = spot(ui, "close", place, false);
        named(ui, &r, self.say(Word::RemoveMessage));
        ui.painter().icon(place.center(), 14.0, icons::CLOSE, quiet);
        (done.is_closed, done.is_used) = (r.clicked, r.clicked);

        let mut top = area.min.y + HEAD + 2.0;
        for (layout, ink) in [(&look.title, color), (&look.text, color.lerp(quiet, 0.5))] {
            let Some(layout) = layout else { continue };
            let place = line(self, top, 0.0, layout.size.y);
            let free = place.width() - layout.size.x;
            let at = place.min + vec2(if self.language.starts_right() { free } else { 0.0 }, 0.0);
            ui.painter().text(at, layout, ink);
            if std::ptr::eq(layout, look.text.as_ref().unwrap_or(layout)) && look.text.is_some() {
                done.is_used |= show_links(ui, at, layout, &message.text);
            }
            top += layout.size.y + 2.0;
        }
        top = top.max(area.min.y + look.picture + 2.0);
        if let Some(level) = message.level {
            let bar = rect(area.min.x, top + 5.0, area.width(), 6.0);
            let (ground, accent) = (ui.surface.strong_fill(), ui.ctx.theme.accent);
            ui.painter().fill(bar, 3.0, ground);
            let level = f32::from(level) / 100.0;
            let part = if self.still {
                level
            } else {
                ui.ctx.animate(Id::new(("level", message.id)), level, Motion::SMOOTH)
            };
            let full = rect(bar.min.x, bar.min.y, (bar.width() * part.clamp(0.0, 1.0)).max(6.0), 6.0);
            ui.painter().fill(self.turn(bar, full), 3.0, accent);
            top += 14.0;
        }
        top += GAP;
        if look.is_answered {
            self.show_answer(ui, rect(area.min.x, top, area.width(), BUTTON + 4.0), message);
        } else if look.rows > 0 {
            done.is_used |= self.show_actions(ui, rect(area.min.x, top, area.width(), BUTTON), message);
        }
        done
    }

    /// The picture that it brings with the logo of its program beside it, or the logo alone.
    fn show_picture(&self, ui: &mut Ui, place: Rect, message: &Notice) {
        let known = known_images(ui);
        let own = message.picture.as_ref().and_then(|small| image(ui, &known, small));
        let own = own.or_else(|| message.icon.as_deref().and_then(|icon| picture(ui, icon)));
        let logo = message.sender.logo.as_deref().and_then(|logo| picture(ui, logo));
        // Many programs send their own logo as the picture.
        let is_logo = |icon: &Path| {
            message.sender.logo.as_ref().is_some_and(|logo| logo.file_stem() == icon.file_stem())
        };
        let is_same = message.picture.is_none() && message.icon.as_deref().is_some_and(is_logo);
        match (own, logo.filter(|_| !is_same)) {
            (Some(own), logo) => {
                ui.painter().image(place, 8.0, own);
                if let Some(logo) = logo {
                    let beside = rect(place.max.x - 15.0, place.max.y - 15.0, 20.0, 20.0);
                    ui.painter().image(self.turn(place, beside), 0.0, logo);
                }
            }
            (None, Some(logo)) => ui.painter().image(place, 0.0, logo),
            (None, None) => show_drawing(ui, place, "message"),
        }
    }

    fn show_actions(&mut self, ui: &mut Ui, first: Rect, message: &Notice) -> bool {
        let style = TextStyle::new(12.5).max_lines(1);
        let reply = message.reply.as_ref().map(|(_, button)| {
            let name = if button.is_empty() { self.say(Word::Reply) } else { button };
            (Some(icons::REPLY), name.to_string(), None)
        });
        let others = message
            .actions
            .iter()
            .map(|(key, name)| (sign(key).filter(|_| message.has_icons), name.clone(), Some(key.clone())));
        let all: Vec<(Option<Icon>, String, Option<String>)> = reply.into_iter().chain(others).collect();
        let mut clicked = None;
        for (line, row) in all.chunks(IN_A_ROW).enumerate() {
            let part = (first.width() + 6.0) / row.len() as f32 - 6.0;
            let wide = |icon: &Option<Icon>| if icon.is_some() { 22.0 } else { 0.0 };
            let needs: Vec<f32> = row
                .iter()
                .map(|(icon, name, _)| width_of(ui, name, &style, 200.0) + 16.0 + wide(icon))
                .collect();
            let mut x = first.min.x;
            for (index, ((icon, name, key), width)) in row.iter().zip(share_width(&needs, part)).enumerate() {
                let top = first.min.y + line as f32 * (BUTTON + 6.0);
                let place = self.turn(first, rect(x, top, width, BUTTON));
                let (r, ink) = tile(ui, ("button", line, index), place, false);
                named(ui, &r, name);
                let text = if let Some(icon) = icon {
                    let sign = self.turn(place, rect(place.min.x + 6.0, place.min.y, 18.0, BUTTON));
                    ui.painter().icon(sign.center(), 15.0, *icon, ink);
                    self.turn(place, rect(place.min.x + 26.0, place.min.y, width - 32.0, BUTTON))
                } else {
                    place.shrink(4.0)
                };
                label(ui, text, name, style, ink, 0.5);
                if r.clicked {
                    clicked = Some(key.clone());
                }
                x += width + 6.0;
            }
        }
        match clicked {
            None => return false,
            Some(None) => self.begin_answer(message.id),
            Some(Some(key)) => {
                self.leave_popups();
                self.notices.wanted.push((message.id, key));
            }
        }
        true
    }

    /// The line in which an answer is typed.
    fn show_answer(&mut self, ui: &mut Ui, area: Rect, message: &Notice) {
        let hint = message.reply.as_ref().map(|(hint, _)| hint.as_str()).filter(|hint| !hint.is_empty());
        let hint = hint.unwrap_or_else(|| self.say(Word::Reply));
        let place = self.turn(area, rect(area.min.x, area.min.y, area.width() - 44.0, 36.0));
        let send = self.turn(area, rect(area.max.x - 36.0, area.min.y, 36.0, 36.0));
        let Some(answer) = &mut self.answer else { return };
        let mut is_sent = false;
        ui.at(Id::new(("answer", message.id)), place, |ui| {
            ui.surface.glass = true;
            let field =
                TextField::new(hint, &mut answer.text).width(place.width()).max_length(LONGEST_ANSWER);
            let field = ui.add(field);
            if std::mem::take(&mut answer.is_new) {
                ui.ctx.set_focus(Some(field.id));
            }
            is_sent = field.submitted(ui);
        });
        let (r, ink) = tile(ui, "send", send, true);
        named(ui, &r, self.language.say(Word::SendReply));
        ui.painter().icon(send.center(), 18.0, icons::SEND, ink);
        is_sent |= r.clicked;
        let text = answer.text.trim().to_string();
        if is_sent && !text.is_empty() {
            self.answer = None;
            self.leave_popups();
            self.notices.answer(message.id, &text);
        }
    }

    /// How long ago that was, in few words.
    pub(super) fn time_since(&self, when: u64) -> String {
        let seconds = notices::now().saturating_sub(when);
        let count = |word: Word, count: u64| self.say(word).replace("{}", &count.to_string());
        match seconds {
            0..60 => self.say(Word::JustNow).to_string(),
            60..3_600 => count(Word::MinutesAgo, seconds / 60),
            3_600..86_400 => count(Word::HoursAgo, seconds / 3_600),
            _ => Now::local(when as i64).date(dates::SHORT, &self.language),
        }
    }
}

/// The parts of a text that lead somewhere. Says whether one was clicked.
fn show_links(ui: &mut Ui, at: Vec2, layout: &TextLayout, text: &Marked) -> bool {
    let end = layout.lines.last().map_or(0, |line| line.end);
    let mut is_clicked = false;
    for (index, part) in text.parts.iter().enumerate() {
        let Mark::Link(link) = part.look else { continue };
        let Some(address) = text.links.get(link).filter(|_| part.range.start < end) else { continue };
        for (line, place) in
            layout.selection(part.range.start, part.range.end.min(end)).into_iter().enumerate()
        {
            let id = ui.name(("link", index, line));
            let place = place.translate(at);
            let r = ui.interact(id, place, Sense::Click);
            if r.hovered {
                ui.ctx.set_cursor(Cursor::Hand);
            }
            if line == 0 {
                ui.focusable(&r);
                ui.focus_ring(id, place, 4.0);
                let name = text.text.get(part.range.clone()).unwrap_or_default();
                told::tell(ui, (id, place), Role::Link, name, |node| node);
            }
            if r.clicked {
                run(&["xdg-open", address]);
                is_clicked = true;
            }
        }
    }
    is_clicked
}
