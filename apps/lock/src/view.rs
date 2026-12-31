//! What is seen while the screens are locked: the time, who is asked, and the field for the password.

use std::time::Duration;

use alovira::input::Key;
use alovira::text::TextAlign;
use alovira::{Color, Rect, ResponseExt, TextField, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_base::User;
use plumora_look::link::{Battery, Flow, Notice};
use plumora_look::settings::LockNotices;
use plumora_look::words::{Words, now};
use plumora_look::{Desktop, Icon, button, hours, layout, panel, show_face};

use crate::asked::{Asked, Stand};
use crate::finger;

/// So that white can be read on every wallpaper.
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.32);
const CORNERS: f32 = 16.0;
const WIDE: f32 = 340.0;
const PAD: f32 = 20.0;
const FIELD: f32 = 38.0;
const FACE: f32 = 56.0;

const DATE: TextStyle = TextStyle::new(20.0).weight(Weight::Medium).align(TextAlign::Center).max_lines(1);
const NAME: TextStyle = TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center).max_lines(1);
const NEWS: TextStyle = TextStyle::new(15.0).align(TextAlign::Center).max_lines(1);
const TEXT: TextStyle = TextStyle::new(13.0).align(TextAlign::Center).max_lines(4);

/// So many messages are shown at most.
const MOST: usize = 3;

pub enum Does {
    Answer,
    /// Any other key or a click.
    Something,
}

/// What is known of the computer and may be seen.
#[derive(Default)]
pub struct Around {
    pub news: Vec<String>,
    pub battery: Option<Battery>,
}

pub fn show(ui: &mut Ui, desktop: &Desktop, user: &User, around: &Around, asked: &mut Asked) -> Option<Does> {
    let all = ui.area();
    ui.painter().fill(all, 0.0, DIM);
    let input = &ui.ctx.input;
    let is_there = input.pressed || !input.text.is_empty() || input.key(Key::Enter) || input.key(Key::Escape);
    if ui.ctx.input.take_key(Key::Escape) {
        plumora_base::forget(std::mem::take(&mut asked.typed));
    }
    // Known from the last picture.
    let id = ui.name("high");
    let high: f32 = ui.ctx.get::<f32>(id).max(FACE);
    // On a small screen the clock gives way.
    let room = all.height() - high;
    let top = all.min.y + (0.62 * room).max(room - 140.0).min(room - 24.0).max(0.0);
    clock(ui, desktop, rect(all.min.x, all.min.y, all.width(), top - all.min.y), &around.news);
    let wide = WIDE.min(all.width() - 24.0);
    let place = rect((all.center().x - 0.5 * wide).round(), top.round(), wide, high);
    panel(ui, place, CORNERS);
    let mut card = Card { ui, desktop, place, y: place.min.y + PAD };
    let does = card.show(user, asked);
    let drawn = card.y + PAD - place.min.y;
    if (drawn - high).abs() > 0.5 {
        ui.ctx.set(id, drawn);
        ui.ctx.request_relayout();
    }
    if let Some(battery) = around.battery {
        corner(ui, desktop, all, battery);
    }
    does.or(is_there.then_some(Does::Something))
}

fn clock(ui: &mut Ui, desktop: &Desktop, room: Rect, news: &[String]) {
    let now = now();
    let gone = Duration::new(now.second().unsigned_abs().into(), now.subsec_nanosecond().unsigned_abs());
    ui.ctx.request_repaint_after(Duration::from_secs(60).saturating_sub(gone).max(Duration::from_millis(1)));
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
    ui.painter().text(vec2(room.min.x, top), &time, Color::WHITE);
    ui.painter().text(vec2(room.min.x, top + time.size.y), &date, Color::WHITE.fade(0.9));
    let mut y = top + time.size.y + date.size.y + 10.0;
    for line in news {
        ui.painter().text(vec2((room.center().x - 0.5 * line.size.x).round(), y), &line, Color::WHITE.fade(0.9));
        y += line.size.y + 6.0;
    }
}

/// The lines below the field.
fn notes(desktop: &Desktop, asked: &Asked) -> Vec<(String, bool)> {
    let words = &desktop.words;
    let mut notes = Vec::new();
    if !asked.told.is_empty() {
        notes.push((asked.told.clone(), false));
    }
    match asked.finger {
        Some(finger::Stand::Waits) => notes.push((words.say("Or use your fingerprint.").to_string(), false)),
        Some(finger::Stand::Wrong) => {
            notes.push((words.say("That was not the right finger. Try again.").to_string(), true));
        }
        Some(finger::Stand::Over) => {
            notes.push((words.say("Too many wrong fingers. Only the password is left.").to_string(), true));
        }
        None => {}
    }
    match &asked.stand {
        Stand::Wrong => notes.push((words.say("That was not right. Try again.").to_string(), true)),
        Stand::Broken(why) => {
            notes.push((words.say("This computer cannot check a password now.").to_string(), true));
            notes.push((why.clone(), false));
        }
        Stand::Checks => notes.push((words.say("One moment…").to_string(), false)),
        Stand::Open => notes.push((words.say("Press a key to go on.").to_string(), false)),
        Stand::Asks => {}
    }
    if desktop.typing.caps {
        notes.push((words.say("Caps Lock is on.").to_string(), true));
    }
    notes
}

struct Card<'a, 'b> {
    ui: &'a mut Ui<'b>,
    desktop: &'a Desktop,
    place: Rect,
    /// How far it is drawn.
    y: f32,
}

impl Card<'_, '_> {
    fn show(&mut self, user: &User, asked: &mut Asked) -> Option<Does> {
        let face = rect(self.place.center().x - 0.5 * FACE, self.y, FACE, FACE);
        self.face(face);
        self.y += FACE + 8.0;
        let ink = self.ui.surface.text();
        self.text(&user.name, &NAME, ink, 12.0);
        let does = self.field(asked);
        let quiet = self.ui.surface.secondary();
        for (note, is_wrong) in notes(self.desktop, asked) {
            self.y += 10.0;
            self.text(&note, &TEXT, if is_wrong { self.ui.ctx.theme.danger } else { quiet }, 0.0);
        }
        if let Some(layout) = &self.desktop.typing.layout {
            self.y += 10.0;
            // As XKB writes it, also in a language that is written from the right.
            self.text(&format!("\u{2066}{layout}\u{2069}"), &TEXT, quiet, 0.0);
        }
        does
    }

    /// The picture that this person has chosen, or a sign for a person.
    fn face(&mut self, place: Rect) {
        let own = plumora_look::programs::home().join(".face");
        let own = own.is_file().then(|| Icon::File(own.into(), 0));
        if own.is_some_and(|own| show_face(self.ui, place, 0.5 * FACE, &own)) {
            return;
        }
        let accent = self.ui.ctx.theme.accent;
        self.ui.painter().fill(place, 0.5 * FACE, accent.fade(0.18));
        self.ui.painter().icon(place.center(), 0.5 * FACE, icons::USER, accent);
    }

    fn text(&mut self, text: &str, style: &TextStyle, ink: Color, space: f32) {
        let wide = self.place.width() - 2.0 * PAD;
        let text = layout(self.ui, text, style, Some(wide));
        self.ui.painter().text(vec2(self.place.min.x + PAD, self.y), &text, ink);
        self.y += text.size.y.ceil() + space;
    }

    fn field(&mut self, asked: &mut Asked) -> Option<Does> {
        const SPACE: f32 = 8.0;
        let words = &self.desktop.words;
        let line = rect(self.place.min.x + PAD, self.y, self.place.width() - 2.0 * PAD, FIELD);
        self.y += FIELD;
        let long = line.width() - FIELD - SPACE;
        let is_mirrored = words.is_from_right();
        let (left, right) =
            if is_mirrored { (line.min.x + FIELD + SPACE, line.min.x) } else { (line.min.x, line.max.x - FIELD) };
        let (field, go) = (rect(left, line.min.y, long, FIELD), rect(right, line.min.y, FIELD, FIELD));
        let prompt = asked.prompt.as_ref();
        let is_secret = prompt.is_none_or(|prompt| prompt.is_secret);
        let name = match prompt.map_or("", |prompt| prompt.text.as_str()) {
            "" | "Password" => words.say("Password").to_string(),
            other => other.to_string(),
        };
        let is_checked = asked.is_checked();
        let id = self.ui.name("field");
        let typed = &mut asked.typed;
        let response = self.ui.at(id, field, |ui| {
            let field = TextField::new(name.as_str(), typed).width(long).max_length(500);
            let field = if is_secret { field.password() } else { field };
            ui.add(if is_checked { field.read_only() } else { field })
        });
        let response = response.inner;
        // Nothing else here wants the keys.
        self.ui.ctx.set_focus(Some(response.id));
        let is_sent = response.submitted(self.ui) || self.ui.ctx.input.take_key(Key::Enter);
        let is_clicked = button(self.ui, "go", go, false).clicked;
        let accent = self.ui.ctx.theme.accent;
        let arrow = if is_mirrored { icons::ARROW_LEFT } else { icons::ARROW_RIGHT };
        self.ui.painter().icon(go.center(), 20.0, arrow, accent);
        (is_sent || is_clicked).then_some(Does::Answer)
    }
}

/// How full the battery is, in the corner below where lines end.
fn corner(ui: &mut Ui, desktop: &Desktop, all: Rect, battery: Battery) {
    const AWAY: f32 = 20.0;
    let sign = match battery.level {
        _ if battery.flow == Flow::Fills => icons::BATTERY_CHARGING,
        0..15 => icons::BATTERY_LOW,
        15..70 => icons::BATTERY_HALF,
        _ => icons::BATTERY_FULL,
    };
    let text = layout(ui, &format!("{}%", battery.level), &TextStyle::new(14.0).max_lines(1), None);
    let long = 24.0 + 6.0 + text.size.x;
    let is_mirrored = desktop.words.is_from_right();
    let left = if is_mirrored { all.min.x + AWAY } else { all.max.x - AWAY - long };
    let middle = all.max.y - AWAY - 12.0;
    ui.painter().icon(vec2(left + 12.0, middle), 24.0, sign, Color::WHITE);
    ui.painter().text(vec2(left + 30.0, (middle - 0.5 * text.size.y).round()), &text, Color::WHITE);
}

/// What everybody may read of the messages that have come since the screens are locked.
pub fn news(all: &[Notice], since: i64, how: LockNotices, words: &Words) -> Vec<String> {
    let mut new: Vec<&Notice> = all.iter().filter(|notice| notice.time >= since).collect();
    new.sort_by_key(|notice| -notice.time);
    let count = new.len().to_string();
    match (how, new.len()) {
        (LockNotices::Nothing, _) | (_, 0) => Vec::new(),
        (LockNotices::Number, 1) => vec![words.say("1 new notification").to_string()],
        (LockNotices::Number, _) => vec![words.fill("{count} new notifications", &[("count", &count)])],
        (LockNotices::All, _) => {
            let line = |notice: &&Notice| {
                let parts =
                    [notice.from.name.as_str(), notice.title.as_str(), notice.text.lines().next().unwrap_or("")];
                parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
            };
            new.iter().take(MOST).map(line).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::link::{Notice, Sender};
    use plumora_look::settings::LockNotices;
    use plumora_look::words::{Language, Words};

    use super::news;

    #[test]
    fn a_stranger_reads_only_what_somebody_wants() {
        let words = Words::of(Language::from_locale("en_US.UTF-8"));
        let notice = |time, title: &str| Notice {
            time,
            title: title.into(),
            text: "Come at 8\nand bring a cake".into(),
            from: Sender { program: "mail".into(), name: "Mail".into() },
            ..Notice::default()
        };
        let all = [notice(5, "Old"), notice(10, "Emma"), notice(12, "Bob")];
        let read = |since, how| news(&all, since, how, &words);
        assert!(read(10, LockNotices::Nothing).is_empty() && read(20, LockNotices::All).is_empty());
        assert_eq!(read(10, LockNotices::Number), ["2 new notifications"]);
        assert_eq!(read(12, LockNotices::Number), ["1 new notification"]);
        assert_eq!(read(10, LockNotices::All), ["Mail · Bob · Come at 8", "Mail · Emma · Come at 8"]);
    }
}
