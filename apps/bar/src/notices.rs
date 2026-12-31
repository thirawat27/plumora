//! The messages of programs that pop up: cards in a corner of the screen.

use alovira::{Id, Motion, Rect, Ui, rect};
use plumora_look::Desktop;
use plumora_look::link::{Act, Notice, NoticeAct, Weight};
use plumora_look::settings::{Bar, Edge, Hides, NOTICE_CORNER, NOTICE_FULLSCREEN, NoticeCorner};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look};

use crate::answers::{self, Reply};
use crate::card::{CORNERS, Card, WIDTH};
use crate::rail::{DEPTH, MARGIN, area};

pub const NAME: &str = "plumora-notices";

/// Between two cards.
const GAP: f32 = 8.0;
/// Below this height of a screen the texts are shorter.
const LOW: f32 = 640.0;

#[derive(Default)]
pub struct Notices {
    /// The oldest first, with those that glide away.
    cards: Vec<Shown>,
    /// The screen on which they are, until all have gone.
    screen: Option<String>,
    reply: Option<Reply>,
    /// Somebody looks at them, and so none goes. The daemon knows it.
    is_held: bool,
    /// Those that somebody has seen in the panel, with their time. They do not pop up again.
    seen: Vec<(u32, i64)>,
}

struct Shown {
    notice: Notice,
    is_new: bool,
    goes: bool,
    /// Where it is on the layer.
    y: f32,
}

/// Which side of the screen, and whether above. Lines end at the left where they are read from the right.
fn corner(desktop: &Desktop) -> (bool, bool) {
    match desktop.settings.get(&NOTICE_CORNER) {
        NoticeCorner::Usual => (!desktop.words.is_from_right(), false),
        NoticeCorner::TopLeft => (false, true),
        NoticeCorner::TopRight => (true, true),
        NoticeCorner::BottomLeft => (false, false),
        NoticeCorner::BottomRight => (true, false),
    }
}

/// A new one can have the number of an old one.
fn mark(notice: &Notice) -> (u32, i64) {
    (notice.number, notice.time)
}

impl Notices {
    /// In the panel they can all be seen already.
    pub fn hear(&mut self, mut popups: Vec<Notice>, has_panel: bool, desktop: &mut Desktop) {
        self.seen.retain(|seen| popups.iter().any(|notice| mark(notice) == *seen));
        if has_panel {
            self.see(popups.iter());
        }
        popups.retain(|notice| !self.seen.contains(&mark(notice)));
        if self.cards.is_empty() {
            self.screen = desktop.used_screen().map(|screen| screen.name.clone());
        }
        for shown in &mut self.cards {
            shown.goes = !popups.iter().any(|notice| notice.number == shown.notice.number);
        }
        for notice in popups {
            match self.cards.iter_mut().find(|shown| shown.notice.number == notice.number) {
                Some(shown) => shown.notice = notice,
                None => self.cards.push(Shown { notice, is_new: true, goes: false, y: 0.0 }),
            }
        }
        let has_reply = |number| {
            let mut there = self.cards.iter().filter(|shown| !shown.goes);
            there.any(|shown| shown.notice.number == number && shown.notice.reply.is_some())
        };
        if self.reply.as_ref().is_some_and(|reply| !has_reply(reply.number)) {
            self.reply = None;
        }
        // It may have begun anew, and know nothing of it.
        desktop.act(Act::Notice(NoticeAct::Hold(self.is_held)));
    }

    /// The panel shows them all now. Only an urgent one still stands there after it.
    pub fn leave(&mut self, desktop: &mut Desktop) {
        self.reply = None;
        let all = std::mem::take(&mut self.cards);
        self.see(all.iter().map(|shown| &shown.notice));
        self.cards.extend(all.into_iter().filter(|shown| shown.notice.weight == Weight::Urgent && !shown.goes));
        self.hold(false, desktop);
    }

    fn see<'a>(&mut self, notices: impl Iterator<Item = &'a Notice>) {
        self.seen.extend(notices.filter(|notice| notice.weight != Weight::Urgent).map(mark));
    }

    /// None as long as there is nothing to see.
    pub fn layer(&self, desktop: &Desktop) -> Option<Layer> {
        if self.cards.is_empty() {
            return None;
        }
        let named = desktop.screens.iter().find(|screen| self.screen.as_ref() == Some(&screen.name));
        let screen = named.or(desktop.screens.first())?;
        let is_over = desktop.settings.get(&NOTICE_FULLSCREEN)
            || self.cards.iter().any(|shown| shown.notice.weight == Weight::Urgent);
        let (is_right, _) = corner(desktop);
        Some(Layer {
            name: NAME,
            screen: screen.id,
            depth: if is_over { Depth::Overlay } else { Depth::Top },
            edges: Edges { top: true, bottom: true, left: !is_right, right: is_right },
            // Beside a bar at this side there is room, too.
            size: ((WIDTH + 2.0 * MARGIN + 2.0 * DEPTH) as u32, 0),
            keeps: 0,
            keys: if self.reply.is_some() { Keys::Clicked } else { Keys::Never },
        })
    }

    /// The bars are those of its screen.
    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop, bars: &[Bar]) -> Look {
        let whole = ui.area();
        let (is_right, is_above) = corner(desktop);
        // Windows and we leave room for a bar that always stays. The others lie on top of everything.
        let deep = |edge: Edge| {
            let bar = bars.iter().find(|bar| bar.edge == edge && bar.hides != Hides::Never);
            MARGIN + bar.map_or(0.0, |bar| (DEPTH + MARGIN) * bar.zoom())
        };
        let left = if is_right { whole.max.x - deep(Edge::Right) - WIDTH } else { whole.min.x + deep(Edge::Left) };
        let (top, bottom) = (whole.min.y + deep(Edge::Top), whole.max.y - deep(Edge::Bottom));
        let lines = if whole.height() < LOW { 2 } else { 3 };
        let mut at = if is_above { top } else { bottom };
        let (mut does, mut places) = (Vec::new(), Vec::new());
        let mut gone = Vec::new();
        does.extend(answers::follow_keys(ui, &mut self.reply));
        for shown in &mut self.cards {
            let number = shown.notice.number;
            let mut reply = self.reply.as_mut().filter(|reply| reply.number == number);
            let card = Card::new(ui, &shown.notice, desktop, (lines, None), reply.is_some());
            let id = Id::new(("notice", number));
            let far = &mut |to| ui.ctx.animate(id.with("far"), to, Motion::SMOOTH);
            if std::mem::take(&mut shown.is_new) {
                // It comes from the edge.
                far(1.0);
            }
            let far = far(if shown.goes { 1.0 } else { 0.0 });
            if shown.goes && far > 0.99 {
                gone.push(number);
                continue;
            }
            let y = if is_above { at } else { at - card.high };
            // On a low screen it waits until there is room. The first one is always there.
            let is_beyond = if is_above { y + card.high > bottom } else { y < top };
            if is_beyond && !shown.goes && !places.is_empty() {
                shown.is_new = true;
                continue;
            }
            // The others move up as soon as one goes.
            if !shown.goes {
                at = if is_above { y + card.high + GAP } else { y - GAP };
            }
            // One that goes does so from where it was.
            let y = if shown.goes { shown.y } else { y };
            shown.y = y;
            let y = ui.ctx.animate(id.with("up"), y, Motion::SMOOTH).round();
            let side = if is_right { 1.0 } else { -1.0 };
            let place = rect(left + side * far * (WIDTH + deep(Edge::Right) + deep(Edge::Left)), y, WIDTH, card.high);
            let field = reply.as_mut().map(|reply| &mut reply.field);
            let done = ui.at(id, place, |ui| card.show(ui, place, desktop, field)).inner;
            if !shown.goes {
                does.extend(done.map(|done| (number, done)));
            }
            places.push((place, shown.goes));
        }
        self.cards.retain(|shown| !gone.contains(&shown.notice.number));
        for (number, done) in does {
            let from = self.cards.iter().find(|shown| shown.notice.number == number).map(|it| &it.notice.from);
            answers::act(ui, &mut self.reply, (number, from), done, desktop);
        }
        let pointer = ui.ctx.input.pointer;
        let is_looked_at = pointer.is_some_and(|at| places.iter().any(|(place, goes)| !goes && place.contains(at)));
        self.hold(is_looked_at || self.reply.is_some(), desktop);
        let areas = |all: &[(Rect, bool)]| all.iter().map(|(place, _)| area(*place)).collect::<Vec<_>>();
        let blurred = areas(&places).into_iter().flat_map(|area| area.rounded(CORNERS as i32)).collect();
        places.retain(|(_, goes)| !goes);
        Look { input: Some(areas(&places)), blurred }
    }

    fn hold(&mut self, is: bool, desktop: &mut Desktop) {
        if self.is_held != is {
            self.is_held = is;
            desktop.act(Act::Notice(NoticeAct::Hold(is)));
        }
    }
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::input::Event;
    use alovira::text::TextEngine;
    use alovira::{Context, Ui, vec2};
    use plumora_look::link::{Button, Notice, Reply, Weight};
    use plumora_look::settings::Bar;
    use plumora_look::surface::{Depth, Keys, Look, Screen, ScreenId};
    use plumora_look::{Desktop, settings, words};

    use super::Notices;

    fn desktop(language: &str) -> Desktop {
        let mut desktop = Desktop::new(&[]);
        desktop.settings = settings::Settings::read("");
        desktop.words = words::Words::of(words::Language::from_locale(language));
        desktop.screens = vec![Screen { id: ScreenId::default(), name: "DP-1".into(), size: Some((1024, 600)) }];
        desktop
    }

    fn notice(number: u32) -> Notice {
        let text = "A longer text that needs more than one line, because somebody has a lot to say ".repeat(3);
        let buttons = vec![Button { name: "read".into(), text: "Read".into() }];
        let reply = Some(Reply::default());
        Notice { number, title: "Ann".into(), text, buttons, reply, ..Notice::default() }
    }

    struct Seen {
        ctx: Context,
        time: f64,
    }

    impl Seen {
        fn draw(&mut self, notices: &mut Notices, desktop: &mut Desktop, events: Vec<Event>) -> Look {
            let mut look = Look::default();
            self.time += 0.016;
            self.ctx.run(Viewport::new(vec2(504.0, 600.0), 1.0), self.time, events, |ctx| {
                Ui::root(ctx, |ui| look = notices.draw(ui, desktop, &[Bar::default()]));
            });
            look
        }

        /// As it is when nothing moves any more.
        fn rest(&mut self, notices: &mut Notices, desktop: &mut Desktop) -> Look {
            (0..200).for_each(|_| drop(self.draw(notices, desktop, Vec::new())));
            self.draw(notices, desktop, Vec::new())
        }
    }

    fn seen() -> Seen {
        Seen { ctx: Context::new(TextEngine::new()), time: 0.0 }
    }

    #[test]
    fn what_was_seen_in_the_panel_does_not_pop_up_again() {
        let (mut notices, mut desktop) = (Notices::default(), desktop("en_US.UTF-8"));
        let urgent = Notice { weight: Weight::Urgent, ..notice(2) };
        notices.hear(vec![notice(1), urgent.clone()], false, &mut desktop);
        notices.leave(&mut desktop);
        notices.hear(vec![notice(1), urgent.clone(), notice(3)], true, &mut desktop);
        let shown = |notices: &Notices| notices.cards.iter().map(|shown| shown.notice.number).collect::<Vec<_>>();
        assert_eq!(shown(&notices), [2]);
        // The panel has closed, and the first one says something else.
        let other = Notice { time: 5, ..notice(1) };
        notices.hear(vec![other, urgent, notice(3), notice(4)], false, &mut desktop);
        assert_eq!(shown(&notices), [2, 1, 4]);
    }

    #[test]
    fn they_glide_in_and_out_and_leave_nothing_behind() {
        let (mut notices, mut desktop, mut seen) = (Notices::default(), desktop("en_US.UTF-8"), seen());
        assert!(notices.layer(&desktop).is_none());
        notices.hear(vec![notice(1), notice(2)], false, &mut desktop);
        let layer = notices.layer(&desktop).unwrap();
        assert!(layer.edges.right && !layer.edges.left && layer.depth == Depth::Top && layer.keys == Keys::Never);
        let first = seen.draw(&mut notices, &mut desktop, Vec::new()).input.unwrap()[0];
        assert!(first.x >= 480, "it comes from the edge: {first:?}");
        let there = seen.rest(&mut notices, &mut desktop).input.unwrap();
        assert_eq!((there.len(), there[0].x + there[0].width), (2, 504 - 10));
        // The bar is below, and the newer one above.
        assert_eq!(there[0].y + there[0].height, 600 - 76);
        assert!(there[1].y + there[1].height + 8 == there[0].y && there[1].y > 10, "{there:?}");
        notices.hear(vec![notice(2)], false, &mut desktop);
        let there = seen.rest(&mut notices, &mut desktop).input.unwrap();
        assert_eq!((there.len(), there[0].y + there[0].height), (1, 600 - 76));
        notices.hear(Vec::new(), false, &mut desktop);
        assert!(notices.layer(&desktop).is_some(), "it still glides away");
        assert_eq!(seen.draw(&mut notices, &mut desktop, Vec::new()).input, Some(Vec::new()));
        seen.rest(&mut notices, &mut desktop);
        assert!(notices.layer(&desktop).is_none());
    }

    #[test]
    fn those_without_room_wait() {
        let (mut notices, mut desktop, mut seen) = (Notices::default(), desktop("en_US.UTF-8"), seen());
        let button = |number: u32| Button { name: number.to_string(), text: "Something".into() };
        let high = |number| Notice { buttons: (0..4).map(button).collect(), ..notice(number) };
        notices.hear(vec![high(1), high(2), high(3)], false, &mut desktop);
        let there = seen.rest(&mut notices, &mut desktop).input.unwrap();
        assert!(there.len() == 2 && there.iter().all(|area| area.y >= 10), "{there:?}");
        notices.hear(vec![high(2), high(3)], false, &mut desktop);
        let there = seen.rest(&mut notices, &mut desktop).input.unwrap();
        assert_eq!((there.len(), there[0].y + there[0].height), (2, 600 - 76));
    }

    #[test]
    fn each_corner_is_kept() {
        let mut desktop = desktop("ar_EG.UTF-8");
        let mut at = |corner: &str| {
            desktop.settings.set_typed("notices.corner", corner).unwrap();
            let (mut notices, mut seen) = (Notices::default(), seen());
            notices.hear(vec![notice(1)], false, &mut desktop);
            let layer = notices.layer(&desktop).unwrap();
            let area = seen.rest(&mut notices, &mut desktop).input.unwrap()[0];
            (layer.edges.left, area.x, area.y)
        };
        assert!(matches!(at("usual"), (true, 10, 300..)), "it is read from the right");
        assert!(matches!(at("bottom-right"), (false, 122, 300..)));
        assert_eq!((at("top-left"), at("top-right")), ((true, 10, 10), (false, 122, 10)));
    }

    #[test]
    fn an_answer_has_the_keyboard_and_then_nobody() {
        let (mut notices, mut desktop, mut seen) = (Notices::default(), desktop("en_US.UTF-8"), seen());
        notices.hear(vec![notice(1)], false, &mut desktop);
        let there = seen.rest(&mut notices, &mut desktop).input.unwrap()[0];
        // The last of its buttons.
        let at = vec2((there.x + there.width - 40) as f32, (there.y + there.height - 28) as f32);
        seen.draw(&mut notices, &mut desktop, vec![Event::PointerMoved(at)]);
        assert!(notices.is_held);
        seen.draw(&mut notices, &mut desktop, vec![Event::PointerDown]);
        seen.draw(&mut notices, &mut desktop, vec![Event::PointerUp]);
        assert_eq!(notices.layer(&desktop).unwrap().keys, Keys::Clicked);
        seen.draw(&mut notices, &mut desktop, vec![Event::PointerLeft, Event::Focus(true), Event::Text("yes".into())]);
        assert!(notices.is_held && notices.reply.as_ref().unwrap().field.text() == "yes");
        seen.draw(&mut notices, &mut desktop, vec![Event::Focus(false)]);
        assert!(notices.reply.is_some(), "what is written is not lost");
        seen.draw(&mut notices, &mut desktop, vec![Event::Focus(true), Event::Key(alovira::input::Key::Escape)]);
        assert!(notices.reply.is_none() && !notices.is_held);
        assert_eq!(notices.layer(&desktop).unwrap().keys, Keys::Never);
    }

    #[test]
    fn an_urgent_one_is_over_everything() {
        let (mut notices, mut desktop) = (Notices::default(), desktop("en_US.UTF-8"));
        notices.hear(vec![Notice { weight: Weight::Urgent, ..notice(1) }], false, &mut desktop);
        assert_eq!(notices.layer(&desktop).unwrap().depth, Depth::Overlay);
    }
}
