//! Messages that pop up: a few cards in a corner of the screen, above everything. The surface has one size, and
//! only the cards take the pointer.

use super::letter::Look;
use super::*;
use crate::notices::{self, DEFAULT, Message as Notice};
use std::sync::Arc;
use std::time::Instant;

/// The surface is as wide as this, with the margin for the shadows.
const WIDTH: f32 = 380.0;
/// The edge of a message that is urgent.
const URGENT: Color = Color::hex(0xC93A3A);
/// At most so much of the screen from above to below.
const MOST_OF_SCREEN: f32 = 0.6;
const BETWEEN: f32 = 8.0;
const PADDING: f32 = 12.0;
/// How far the edges of the messages below another one of the same program look out.
const EDGE: f32 = 6.0;
const PILL: f32 = 34.0;

/// So many of one program stand alone. With more of them only the newest is there.
const ALONE: usize = 2;

/// What is no longer drawn is gone after this time all the same.
const PATIENCE: Duration = Duration::from_secs(1);

/// A message on its way through the corner.
struct Card {
    message: Arc<Notice>,
    /// How long it is still there. Nothing is until somebody closes it.
    left: Option<Duration>,
    gone: Option<Instant>,
}

#[derive(Default)]
pub struct Popups {
    /// The newest first.
    cards: Vec<Card>,
    /// A place in `CORNERS`, and the usual time in seconds.
    corner: usize,
    seconds: u32,
    clock: Option<Instant>,
    /// Whether the pointer or a finger is on one of them.
    pub is_held: bool,
    /// Whether they have the keyboard, because the person wanted that.
    pub has_keys: bool,
    /// The program whose messages stand apart.
    spread: Option<String>,
    /// Where the cards are, for the pointer.
    pub places: Vec<Rect>,
    /// What a screen reader shall say of them.
    said: Vec<String>,
    /// Whether they have to be drawn again.
    pub is_changed: bool,
    /// Whether the keys go to the first message of the list, and whether Tab does the last step to it.
    pub(super) wants_first: bool,
    pub wants_tab: bool,
}

/// What is typed as an answer, and to which message.
#[derive(Default)]
pub(super) struct Answer {
    pub(super) id: u32,
    pub(super) text: String,
    pub(super) is_new: bool,
}

/// A card that is drawn, and how many others of its program wait below it.
#[derive(Clone)]
struct Shown {
    message: Arc<Notice>,
    is_gone: bool,
    others: usize,
}

impl Popups {
    /// Where they appear and for how long, which other programs can change.
    pub fn read_settings(&mut self) {
        (self.corner, self.seconds) = (settings::message_corner(), settings::message_time());
    }

    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Whether the corner is above, and whether it is at the right.
    pub fn corner(&self) -> (bool, bool) {
        (self.corner < 2, self.corner % 2 == 1)
    }

    /// Takes over what shall pop up. Returns the messages that were there long enough.
    fn follow(&mut self, list: &[Arc<Notice>], now: Instant, is_still: bool, is_read: bool) -> Vec<u32> {
        let past =
            self.clock.replace(now).map_or(Duration::ZERO, |before| now.saturating_duration_since(before));
        let wanted = || list.iter().filter(|message| message.pops_up);
        for card in &mut self.cards {
            match wanted().find(|message| message.id == card.message.id) {
                Some(message) => {
                    if message.turn != card.message.turn {
                        // The state of a download would be read out all the time.
                        if message.level.is_none() && words_of(message) != words_of(&card.message) {
                            self.said.push(words_of(message));
                        }
                        (card.message, card.left) = (message.clone(), message.time(self.seconds));
                        self.is_changed = true;
                    }
                    card.gone = None;
                }
                None if card.gone.is_none() => {
                    card.gone = Some(now);
                    self.is_changed = true;
                }
                None => {}
            }
        }
        for message in wanted() {
            if !self.cards.iter().any(|card| card.message.id == message.id) {
                let left = message.time(self.seconds);
                self.said.push(words_of(message));
                self.cards.insert(0, Card { message: message.clone(), left, gone: None });
                self.is_changed = true;
            }
        }
        let is_over = |card: &Card| card.gone.is_some_and(|gone| is_still || now - gone > PATIENCE);
        self.cards.retain(|card| !is_over(card));
        if self.cards.is_empty() {
            (self.is_held, self.has_keys, self.spread) = (false, false, None);
            self.places.clear();
        }
        let is_held = self.is_held || self.has_keys;
        let mut over = Vec::new();
        for card in self.cards.iter_mut().filter(|card| card.gone.is_none()) {
            let Some(left) = &mut card.left else { continue };
            if !is_held {
                *left = left.saturating_sub(past);
            }
            // Whoever reads the list sees it there.
            if left.is_zero() || is_read {
                over.push(card.message.id);
            }
        }
        over
    }

    /// When the next one has been there long enough.
    pub fn due(&self) -> Option<Instant> {
        let clock = self.clock?;
        let gone = self.cards.iter().filter_map(|card| card.gone).min().map(|gone| gone + PATIENCE);
        let is_held = self.is_held || self.has_keys;
        let staying = self.cards.iter().filter(|card| card.gone.is_none() && !is_held);
        let next = staying.filter_map(|card| card.left).min().map(|left| clock + left);
        [gone, next].into_iter().flatten().min()
    }

    /// The cards from the corner on: first what is urgent, then what the desktop asks. Many of
    /// one program are one.
    fn shown(&self) -> Vec<Shown> {
        let is_urgent = |card: &&Card| card.message.urgency >= 2;
        let asks = |card: &&Card| !is_urgent(card) && card.message.is_question();
        let is_calm = |card: &&Card| !is_urgent(card) && !asks(card);
        let first = self.cards.iter().filter(is_urgent).chain(self.cards.iter().filter(asks));
        let calm: Vec<&Card> = self.cards.iter().filter(is_calm).collect();
        let mut shown: Vec<Shown> = first.map(|card| card.shown(0)).collect();
        for (index, card) in calm.iter().enumerate() {
            let key = &card.message.sender.key;
            let is_brother = |other: &&&Card| other.message.sender.key == *key && other.gone.is_none();
            let count = calm.iter().filter(is_brother).count();
            if count <= ALONE || self.spread.as_ref() == Some(key) {
                shown.push(card.shown(0));
            } else if card.gone.is_none() && !calm[..index].iter().any(|other| is_brother(&other)) {
                shown.push(card.shown(count - 1));
            }
        }
        shown
    }
}

/// What a message says, and whose it is.
fn words_of(message: &Notice) -> String {
    let words = [&message.sender.name, &message.title, &message.text.text];
    let words = words.into_iter().map(|text| text.trim()).filter(|text| !text.is_empty());
    words.collect::<Vec<_>>().join(". ")
}

impl Card {
    fn shown(&self, others: usize) -> Shown {
        Shown { message: self.message.clone(), is_gone: self.gone.is_some(), others }
    }
}

impl Shell {
    /// How large the surface is.
    pub(super) fn popups_size(&self) -> (u32, u32) {
        let high = (self.screen.1 as f32 * MOST_OF_SCREEN).clamp(320.0, 640.0);
        ((WIDTH + 2.0 * MARGIN).min(self.screen.0.max(320) as f32) as u32, high as u32)
    }

    /// Looks at the messages and the settings about them. Costs little when nothing is new.
    pub fn follow_notices(&mut self) {
        let style = &self.style;
        let rest = notices::Rest {
            times: style.quiet_timed.then_some((style.quiet_from, style.quiet_to)),
            when_full: style.quiet_full,
            when_shared: style.quiet_shared,
        };
        self.notices.follow(style.old_messages, style.message_counts, rest);
        self.notices.set_full(self.windows.iter().any(|window| window.active && window.full));
        if let Some(window) = self.windows.iter().find(|window| window.active)
            && self.notices.list.iter().any(|message| message.is_new)
        {
            let app = self.app_of(window).id;
            self.notices.see(Some(&app));
        }
        let is_read = self.open == Some(View::Quick) && self.reading;
        let over = self.popups.follow(&self.notices.list, Instant::now(), self.still, is_read);
        let said = std::mem::take(&mut self.popups.said);
        if !said.is_empty() {
            self.say_aloud(&said.join(". "));
        }
        if !over.is_empty() {
            self.notices.rest(&over);
            self.popups.follow(&self.notices.list, Instant::now(), self.still, is_read);
        }
        let answered = self.answer.as_ref().map(|answer| answer.id);
        if answered
            .is_some_and(|id| !self.notices.list.iter().any(|message| message.id == id && message.is_open))
        {
            self.answer = None;
        }
    }

    /// The thread that hears the programs has something new.
    pub fn hear_notices(&mut self) {
        self.notices.look();
        if self.is_locked {
            // The lock asks what it is.
            crate::lock::guard::tell("news");
        }
    }

    /// Begins to show the messages of programs.
    pub fn begin_notices(&mut self) {
        self.popups.read_settings();
        let teller = self.worker.teller();
        self.notices.start(teller, self.style.old_messages);
    }

    /// The person wants to go to the messages with a key: to those that popped up, or else to the list.
    pub fn go_to_messages(&mut self) {
        let is_there = !self.popups.is_empty() && !self.popups.has_keys;
        self.leave_popups();
        if is_there {
            (self.open, self.popups.has_keys) = (None, true);
        } else if self.open == Some(View::Quick) && self.reading {
            self.open = None;
        } else {
            self.show_all_messages();
            self.popups.wants_first = !self.notices.list.is_empty();
        }
    }

    fn show_all_messages(&mut self) {
        if self.open != Some(View::Quick) {
            self.toggle(View::Quick);
        }
        self.leave_pages();
        self.reading = true;
    }

    /// Gives the keyboard back.
    pub fn leave_popups(&mut self) {
        self.popups.has_keys = false;
        self.popups.is_changed = true;
        if self.open != Some(View::Quick) {
            self.answer = None;
        }
    }

    pub(super) fn show_popups(&mut self, ui: &mut Ui) {
        let shown = self.popups.shown();
        let area = ui.ctx.screen().shrink(MARGIN);
        let (is_above, is_right) = self.popups.corner();
        let mut places = Vec::new();
        let mut used = 0.0;
        let mut hidden = 0;
        for (index, card) in shown.iter().enumerate() {
            let place = Look::of(self, ui, &card.message, area.width() - 2.0 * PADDING, true);
            let edges = card.others.min(2) as f32 * EDGE;
            let height = place.height() + 2.0 * PADDING;
            let is_last = index + 1 == shown.len();
            // The first one is always there, and behind the last that fits stands how many more there are.
            let room = area.height() - used - if is_last { 0.0 } else { PILL + BETWEEN };
            if hidden > 0 || index > 0 && height + edges > room {
                hidden += 1 + card.others;
                continue;
            }
            let height = height.min(area.height());
            let top = if is_above { area.min.y + used } else { area.max.y - used - height };
            let id = Id::new(("popup", card.message.id));
            let there = presence(ui, id, !card.is_gone, self.still);
            let top = if self.still { top } else { ui.ctx.animate(id.with("top"), top, Motion::SMOOTH) };
            let own = rect(area.min.x, top, area.width(), height);
            if there > 0.03 {
                let away = 60.0 * (1.0 - there) * if is_right { 1.0 } else { -1.0 };
                self.show_popup(ui, own, card, place, (there, away));
            } else if card.is_gone {
                self.popups.cards.retain(|known| known.message.id != card.message.id || known.gone.is_none());
                self.popups.is_changed = true;
            }
            if !card.is_gone {
                places.push(own);
                used += height + edges + BETWEEN;
            }
        }
        if hidden > 0 {
            let top = if is_above { area.min.y + used } else { area.max.y - used - PILL };
            let place = rect(area.min.x, top, area.width(), PILL);
            self.show_hidden(ui, place, hidden);
            places.push(place);
        }
        self.popups.places = places;
    }

    /// The way to the list with all others.
    fn show_hidden(&mut self, ui: &mut Ui, place: Rect, count: usize) {
        let glass = self.glass(View::Popups, ui.ctx.screen().size());
        let screen = ui.ctx.screen();
        Panel::new("more popups", place).corners(PILL / 2.0).padding(0.0).show(ui, |ui| {
            if let Some(glass) = &glass {
                glass.part_of(screen, place).paint(ui, place, PILL / 2.0);
            }
            let text = self.say(Word::MoreMessages).replace("{}", &count.to_string());
            let r = spot(ui, "more", place, false);
            named(ui, &r, &text);
            let color = ui.surface.text();
            let style = TextStyle::new(12.5).weight(Weight::Bold).max_lines(1);
            let width = width_of(ui, &text, &style, place.width() - 60.0);
            let middle = Rect::from_center_size(place.center(), vec2(width + 24.0, PILL));
            let sign = self.turn(middle, rect(middle.min.x, middle.min.y, 16.0, PILL));
            ui.painter().icon(sign.center(), 16.0, icons::BELL, color);
            let words = self.turn(middle, rect(middle.min.x + 24.0, middle.min.y, width, PILL));
            write(ui, words, &text, style, color, 0.5);
            if r.clicked {
                self.leave_popups();
                self.show_all_messages();
            }
        });
    }

    fn show_popup(&mut self, ui: &mut Ui, place: Rect, card: &Shown, look: Look, (there, away): (f32, f32)) {
        let corners = self.style.corners as f32 * 4.0 / 3.0;
        let screen = ui.ctx.screen();
        let behind = self.glass(View::Popups, screen.size());
        let glass = behind.as_ref().map(|glass| glass.part_of(screen, place));
        let is_above = self.popups.corner().0;
        let draw = |shell: &mut Self, ui: &mut Ui| {
            for edge in (1..=card.others.min(2)).rev() {
                let (by, down) = (edge as f32 * 10.0, if is_above { 1.0 } else { -1.0 } * edge as f32 * EDGE);
                let below =
                    rect(place.min.x + by, place.min.y + down, place.width() - 2.0 * by, place.height());
                Panel::new(("below", card.message.id, edge), below).corners(corners).show(ui, |ui| {
                    if let Some(glass) = &behind {
                        glass.part_of(screen, below).paint(ui, below, corners);
                    }
                    rim(ui, below, corners, shell.dark);
                });
            }
            Panel::new(("popup", card.message.id), place).corners(corners).padding(PADDING).show(ui, |ui| {
                if let Some(glass) = &glass {
                    glass.paint(ui, place, corners);
                }
                if card.message.urgency == 2 {
                    ui.painter().stroke(place.shrink(0.75), corners, 1.5, URGENT);
                } else {
                    rim(ui, place, corners, shell.dark);
                }
                shell.show_card_of(ui, place, corners, card, look);
            });
        };
        ui.faded(there.clamp(0.0, 1.0), |ui| {
            if away.abs() < 0.5 {
                draw(self, ui);
            } else {
                ui.transformed(Transform::shift(vec2(away, 0.0)), |ui| draw(self, ui));
            }
        });
    }

    fn show_card_of(&mut self, ui: &mut Ui, place: Rect, corners: f32, card: &Shown, look: Look) {
        let message = &card.message;
        let id = ui.name("card");
        let r = ui.interact(id, place, Sense::Click);
        ui.focusable(&r);
        ui.focus_ring(id, place.shrink(4.0), (corners - 4.0).max(0.0));
        named(ui, &r, &words_of(message));
        if r.hovered && message.has_default && message.is_open {
            ui.ctx.set_cursor(Cursor::Hand);
        }
        let area = ui.area();
        let done = self.show_message(ui, area, message, look, true);
        if card.others > 0 {
            let style = TextStyle::new(11.0).weight(Weight::Bold).max_lines(1);
            let text = format!("+{}", card.others);
            let width = width_of(ui, &text, &style, 60.0) + 14.0;
            let more = self.turn(area, rect(area.max.x - 34.0 - width, area.min.y - 1.0, width, 22.0));
            let (r, ink) = tile(ui, "spread", more, true);
            named(ui, &r, &self.say(Word::MoreMessages).replace("{}", &card.others.to_string()));
            write(ui, more, &text, style, ink, 0.5);
            if r.clicked {
                self.popups.spread = Some(message.sender.key.clone());
                self.popups.is_changed = true;
            }
        }
        let is_deleted = r.focused && ui.ctx.input.take_key(alovira::input::Key::Delete);
        if done.is_closed || is_deleted {
            self.notices.dismiss(&[message.id]);
        } else if r.clicked && !done.is_used {
            self.open_message(message);
        }
    }

    /// Somebody has clicked on a message. What the program has to do with that it is told; without anything
    /// its window comes.
    pub(super) fn open_message(&mut self, message: &Notice) {
        self.leave_popups();
        self.open = None;
        if message.has_default && message.is_open {
            return self.notices.wanted.push((message.id, DEFAULT.to_string()));
        }
        let window = self.windows.iter().rev().find(|window| self.app_of(window).id == message.sender.key);
        if let Some(window) = window {
            self.wishes.push(Wish::Activate(window.number));
        }
        self.notices.dismiss(&[message.id]);
    }

    /// Whether an answer is typed, for which a line has the focus.
    pub fn is_answering(&self) -> bool {
        self.answer.is_some()
    }

    /// Begins an answer, for which the message needs the keyboard.
    pub(super) fn begin_answer(&mut self, id: u32) {
        self.answer = Some(Answer { id, text: String::new(), is_new: true });
        if self.open != Some(View::Quick) {
            (self.open, self.popups.has_keys) = (None, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notices::Sender;

    fn message(id: u32, key: &str) -> Arc<Notice> {
        let sender = Sender { key: key.to_string(), name: key.to_string(), logo: None };
        let title = "Hello".to_string();
        Arc::new(Notice {
            id,
            title,
            sender,
            urgency: 1,
            is_open: true,
            is_ready: true,
            pops_up: true,
            ..Default::default()
        })
    }

    fn after(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn a_message_goes_after_its_time_but_not_below_the_pointer() {
        let mut popups = Popups { seconds: 6, ..Default::default() };
        let (list, start) = ([message(1, "a")], Instant::now());
        let follow =
            |popups: &mut Popups, seconds: u64| popups.follow(&list, after(start, seconds), false, false);
        assert!(follow(&mut popups, 0).is_empty());
        assert_eq!(popups.due(), Some(after(start, 6)));
        assert!(follow(&mut popups, 4).is_empty());
        popups.is_held = true;
        assert!(follow(&mut popups, 60).is_empty());
        assert_eq!(popups.due(), None);
        popups.is_held = false;
        assert!(follow(&mut popups, 60).is_empty());
        assert_eq!(follow(&mut popups, 62), [1]);
        // Whoever has opened the list has seen it.
        let mut popups = Popups { seconds: 6, ..Default::default() };
        assert_eq!(popups.follow(&list, start, false, true), [1]);
    }

    #[test]
    fn an_urgent_message_stays_and_comes_first() {
        let mut popups = Popups { seconds: 6, ..Default::default() };
        let urgent = Arc::new(Notice { urgency: 2, ..Notice::clone(&message(1, "a")) });
        let list = [urgent, message(2, "b"), message(3, "c")];
        let start = Instant::now();
        popups.follow(&list, start, false, false);
        let order: Vec<u32> = popups.shown().iter().map(|card| card.message.id).collect();
        assert_eq!(order, [1, 3, 2]);
        assert_eq!(popups.follow(&list, after(start, 3_600), false, false), [3, 2]);
        assert!(popups.follow(&list[..1], after(start, 3_600), true, false).is_empty());
        assert_eq!((popups.cards.len(), popups.due()), (1, None));
    }

    #[test]
    fn many_messages_of_one_program_are_one_card() {
        let mut popups = Popups { seconds: 6, ..Default::default() };
        let mut list: Vec<Arc<Notice>> = (1..=5).map(|id| message(id, "a")).collect();
        list.push(message(6, "b"));
        popups.follow(&list, Instant::now(), true, false);
        let shown = |popups: &Popups| -> Vec<(u32, usize)> {
            popups.shown().iter().map(|card| (card.message.id, card.others)).collect()
        };
        assert_eq!(shown(&popups), [(6, 0), (5, 4)]);
        popups.spread = Some("a".to_string());
        assert_eq!(shown(&popups), [(6, 0), (5, 0), (4, 0), (3, 0), (2, 0), (1, 0)]);
        popups.follow(&[], Instant::now(), true, false);
        assert!(popups.is_empty() && popups.spread.is_none());
    }

    #[test]
    fn a_question_is_not_below_a_reminder() {
        let mut popups = Popups { seconds: 6, ..Default::default() };
        let actions = vec![("once".to_string(), "Once".to_string())];
        let asks = |id: u32, key: &str| {
            Arc::new(Notice { actions: actions.clone(), ..Notice::clone(&message(id, key)) })
        };
        let list = [asks(1, "undora"), asks(2, "undora"), asks(3, "mail")];
        let list: Vec<_> = list.into_iter().chain((4..=6).map(|id| message(id, "undora"))).collect();
        popups.follow(&list, Instant::now(), true, false);
        let shown: Vec<_> = popups.shown().iter().map(|card| (card.message.id, card.others)).collect();
        assert_eq!(shown, [(2, 0), (1, 0), (6, 2), (3, 0)]);
    }

    #[test]
    fn the_stack_leaves_most_of_the_screen_free() {
        let mut shell = Shell { screen: (1024, 768), ..Default::default() };
        shell.popups.seconds = 6;
        shell.notices.list = (1..=12).map(|id| message(id, &id.to_string())).collect();
        shell.follow_notices();
        let (_, height) = shell.popups_size();
        assert!(height as f32 <= 768.0 * MOST_OF_SCREEN);
        let mut ctx = Context::new(alovira::text::TextEngine::from_fonts([]));
        super::super::tests::frame(&mut shell, &mut ctx, View::Popups, Vec::new());
        // The last place leads to the others.
        let places = &shell.popups.places;
        assert!((3..12).contains(&places.len()), "{places:?}");
        assert!(places.iter().all(|place| place.max.y <= height as f32 && place.min.y >= 0.0));
        assert!(places.windows(2).all(|two| two[0].max.y <= two[1].min.y));
    }

    #[test]
    fn a_message_is_read_out_once_and_its_buttons_have_names() {
        let mut shell = told::tests::desktop();
        shell.popups.seconds = 6;
        let mut first = Notice::clone(&message(1, "Mail"));
        first.actions = vec![("yes".into(), "Answer".into())];
        shell.notices.list = vec![Arc::new(first.clone())];
        shell.follow_notices();
        assert!(shell.popups.said.is_empty(), "it was not given to the screen reader");
        let mut said = |change: &dyn Fn(&mut Notice)| {
            first.turn += 1;
            change(&mut first);
            shell.popups.follow(&[Arc::new(first.clone())], Instant::now(), true, false);
            std::mem::take(&mut shell.popups.said)
        };
        assert!(said(&|_| {}).is_empty());
        assert_eq!(said(&|message| message.title = "Bye".into()), ["Mail. Bye"]);
        // A download would say every step.
        assert!(said(&|message| (message.level, message.title) = (Some(3), "3%".into())).is_empty());
        let parts = told::tests::go_through(&mut shell, View::Popups);
        assert!(told::tests::has(&parts, Role::Button, "Answer"));
    }
}
