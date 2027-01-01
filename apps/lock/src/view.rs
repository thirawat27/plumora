//! What is seen while the screens are locked: the time, who is asked, and the field for the password.

use alovira::input::Key;
use alovira::{Color, Rect, TextStyle, Ui, icons, rect, vec2};
use plumora_base::User;
use plumora_look::door::{Card, Question, clock};
use plumora_look::link::{AlarmAct, Battery, Flow, Notice};
use plumora_look::settings::LockNotices;
use plumora_look::words::Words;
use plumora_look::{Desktop, layout};

use crate::alarm;
use crate::asked::{Asked, Stand};
use crate::finger;

/// So many messages are shown at most.
const MOST: usize = 3;

pub enum Does {
    Answer,
    /// With the alarm that rings.
    Alarm(AlarmAct),
    /// Any other key or a click.
    Something,
}

/// What is known of the computer and may be seen.
#[derive(Default)]
pub struct Around {
    pub news: Vec<String>,
    pub battery: Option<Battery>,
    /// What stands on the alarm that rings.
    pub alarm: Option<String>,
}

/// Where the button for the keyboard on the screen is: in the corner below where lines begin.
pub fn keys_place(all: Rect, is_from_right: bool) -> Rect {
    const SIZE: f32 = 40.0;
    const AWAY: f32 = 12.0;
    let left = if is_from_right { all.max.x - AWAY - SIZE } else { all.min.x + AWAY };
    rect(left, all.max.y - AWAY - SIZE, SIZE, SIZE)
}

/// In the room that the keyboard on the screen leaves.
pub fn show(
    ui: &mut Ui,
    desktop: &Desktop,
    all: Rect,
    user: &User,
    around: &Around,
    asked: &mut Asked,
) -> Option<Does> {
    let input = &ui.ctx.input;
    let is_there = input.pressed || !input.text.is_empty() || input.key(Key::Enter) || input.key(Key::Escape);
    if ui.ctx.input.take_key(Key::Escape) {
        plumora_base::forget(std::mem::take(&mut asked.typed));
    }
    let (is_given, card) = Card::show(ui, desktop, all, |card| fill(card, user, asked, around.alarm.is_none()));
    let mut above = rect(all.min.x, all.min.y, all.width(), card.min.y - all.min.y);
    let mut does = None;
    if let Some(title) = &around.alarm {
        does = alarm::show(ui, desktop, above, title).map(Does::Alarm);
        above = Rect::from_min_max(vec2(above.min.x, above.min.y + alarm::ROOM), above.max);
    }
    clock(ui, desktop, above, &around.news);
    if let Some(battery) = around.battery {
        corner(ui, desktop, all, battery);
    }
    does.or(is_given.then_some(Does::Answer)).or(is_there.then_some(Does::Something))
}

/// Says whether somebody has given the answer. With an alarm the keys reach more than the field.
fn fill(card: &mut Card, user: &User, asked: &mut Asked, is_alone: bool) -> bool {
    card.person(Some(&plumora_look::programs::home().join(".face")), &user.name);
    let prompt = asked.prompt.as_ref();
    let name = match prompt.map_or("", |prompt| prompt.text.as_str()) {
        "" | "Password" => card.desktop.words.say("Password").to_string(),
        other => other.to_string(),
    };
    let question = Question {
        name: &name,
        is_secret: prompt.is_none_or(|prompt| prompt.is_secret),
        is_checked: asked.is_checked(),
        is_alone,
        sees: None,
    };
    let is_given = card.field(question, &mut asked.typed);
    for (note, is_wrong) in notes(card.desktop, asked) {
        card.note(&note, is_wrong);
    }
    card.typing();
    is_given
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
    if asked.has_key {
        notes.push((words.say("Or touch your security key.").to_string(), false));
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
    notes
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
