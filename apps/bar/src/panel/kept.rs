//! The notices that nobody has closed yet, the newest first.

use std::time::SystemTime;

use alovira::access::{AccessNode, Role};
use alovira::{Rect, Scroll, TextStyle, Ui, Weight, icons, vec2};
use plumora_look::link::{Act, Notice, NoticeAct};
use plumora_look::words::{Words, to_say};
use plumora_look::{Desktop, button, layout};

use super::here::{BAR, Here, NAME, SMALL};
use crate::answers::{self, Reply};
use crate::card::{Card, Does};

pub const HEAD: f32 = 38.0;
/// For the words when there are none.
const EMPTY: f32 = 84.0;
const GAP: f32 = 8.0;
const LINES: usize = 3;
const TITLE: TextStyle = TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1);

/// All of them, laid out.
pub struct Kept<'a> {
    cards: Vec<(&'a Notice, Card<'a>)>,
}

impl<'a> Kept<'a> {
    pub fn new(ui: &mut Ui, notices: &'a [Notice], reply: Option<&Reply>, desktop: &Desktop) -> Self {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64);
        let mut card = |notice: &'a Notice| {
            let age = age(now - notice.time, &desktop.words);
            let replies = reply.is_some_and(|reply| reply.number == notice.number);
            (notice, Card::new(ui, notice, desktop, (LINES, Some(&age)), replies))
        };
        Self { cards: notices.iter().rev().map(&mut card).collect() }
    }

    /// Without the head.
    pub fn high(&self) -> f32 {
        let cards: f32 = self.cards.iter().map(|(_, card)| card.high + GAP).sum();
        if self.cards.is_empty() { EMPTY } else { cards - GAP }
    }

    pub fn show_head(&self, ui: &mut Ui, here: &mut Here, area: Rect) {
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        let mut from = area.width() - SMALL + 4.0;
        let tip = here.say("Settings of the notifications");
        if here.sign_in(ui, here.place(area, from, 0.0, SMALL, SMALL), (icons::GEAR, 17.0), &tip, quiet) {
            here.open_settings("notices");
        }
        if !self.cards.is_empty() {
            let text = here.say("Close all");
            let wide = layout(ui, &text, &NAME, None).size.x.ceil() + 24.0;
            from -= wide + 2.0;
            let place = here.place(area, from, 0.0, wide, SMALL);
            let response = button(ui, "all", place, false);
            here.text_in(ui, place, &text, &NAME, ink);
            ui.describe(|| AccessNode::new(response.id, Role::Button, place, &text));
            if response.clicked {
                here.act(Act::Notice(NoticeAct::CloseAll));
            }
        }
        let title = here.say("Notifications");
        here.text(ui, here.place(area, 4.0, 0.0, from - 8.0, SMALL), &title, &TITLE, ink);
    }

    /// Those that do not fit are scrolled to.
    pub fn show_scrolled(self, ui: &mut Ui, here: &mut Here, area: Rect, reply: &mut Option<Reply>) {
        let id = ui.name("kept");
        // The bar has its place beside the cards.
        let around = Rect::from_center_size(area.center(), area.size() + vec2(2.0 * BAR, 0.0));
        ui.at(id, around, |ui| {
            let scroll = Scroll::vertical().id("kept").height(area.height()).content_width(area.width());
            scroll.bar_inset(1.0).show(ui, |ui| {
                let place = ui.allocate(vec2(area.width(), self.high().max(area.height())));
                self.show(ui, here, place, reply);
            });
        });
    }

    pub fn show(self, ui: &mut Ui, here: &mut Here, area: Rect, reply: &mut Option<Reply>) {
        if self.cards.is_empty() {
            let (text, quiet) = (here.say("No notifications"), ui.surface.secondary());
            return here.text_in(ui, area, &text, &NAME, quiet);
        }
        let mut done: Vec<(&Notice, Does)> = Vec::new();
        if let Some((number, does)) = answers::follow_keys(ui, reply) {
            done.extend(self.cards.iter().find(|(it, _)| it.number == number).map(|(notice, _)| (*notice, does)));
        }
        let mut top = 0.0;
        for (notice, card) in &self.cards {
            let place = here.place(area, 0.0, top, area.width(), card.high);
            top += card.high + GAP;
            let field = reply.as_mut().filter(|reply| reply.number == notice.number).map(|reply| &mut reply.field);
            let id = ui.name(("kept", notice.number));
            let does = ui.at(id, place, |ui| card.show(ui, place, here.desktop, field)).inner;
            done.extend(does.map(|does| (*notice, does)));
        }
        for (notice, does) in done {
            here.is_done |= answers::act(ui, reply, (notice.number, Some(&notice.from)), does, here.desktop);
        }
    }
}

/// How long ago something was.
fn age(seconds: i64, words: &Words) -> String {
    let (form, count) = match seconds.max(0) / 60 {
        0 => return words.say("just now").to_string(),
        minutes @ 1..60 => (to_say("{count} min ago"), minutes),
        minutes @ 60..1440 => (to_say("{count} h ago"), minutes / 60),
        minutes => (to_say("{count} d ago"), minutes / 1440),
    };
    words.fill(form, &[("count", &count.to_string())])
}

#[cfg(test)]
mod tests {
    use plumora_look::words::{Language, Words};

    use super::age;

    #[test]
    fn it_says_how_old_one_is() {
        let words = Words::of(Language::from_locale("en"));
        let ages = [-5, 59, 60, 3599, 3600, 90_000].map(|seconds| age(seconds, &words));
        assert_eq!(ages, ["just now", "just now", "1 min ago", "59 min ago", "1 h ago", "1 d ago"]);
    }
}
