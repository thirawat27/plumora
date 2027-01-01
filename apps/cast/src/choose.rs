//! Asks who may see what. Nothing is shown to anybody without a yes here, or one that was given for the next time, too.

use std::time::{Duration, Instant};

use alovira::input::Key;
use alovira::{Button, Color, Icon, ImageId, Rect, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_look::link::{Act, CastWanted};
use plumora_look::settings::{VIDEO_MICROPHONE, VIDEO_POINTER, VIDEO_SOUND};
use plumora_look::surface::{CastOf, Depth, Edges, Keys, Layer, Look, ScreenId, WindowPicture};
use plumora_look::words::to_say;
use plumora_look::{
    Desktop, Program, VIDEO_STYLES_HIGH, around, button, ground, layout, layout_line, panel, rolls, show_icon,
    show_window, told_choice, told_heading, video_styles,
};

use crate::asker::Asker;
use crate::cards::{Cards, HEADING, NAME};
use crate::chosen::Chosen;
use crate::details::Details;
use crate::lines::{Line, show};
use crate::sources::called;

const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.45);
/// A click that was meant for what lay below does not allow anything.
const READS: Duration = Duration::from_millis(600);
const WIDE: f32 = 720.0;
const PAD: f32 = 24.0;
/// On a screen that is lower than this everything lies closer together.
const LOW: f32 = 680.0;
const SIGN: f32 = 44.0;
const HIGH: f32 = 36.0;
const TITLE: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold).max_lines(2);
const TEXT: TextStyle = TextStyle::new(14.0).max_lines(4);
const PART: TextStyle = TextStyle::new(13.0).weight(Weight::Semibold).max_lines(1);
/// The sign beside a name.
const SMALL: f32 = 18.0;
const CARD: TextStyle = TextStyle::new(13.0).max_lines(1);

/// What somebody is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asks {
    /// Whether a program may see something, and use the computer.
    Show,
    /// What it sees from now on.
    Change,
    /// What the video shows.
    Video,
}

pub struct Choose<'a> {
    asker: &'a mut Asker,
    asks: Asks,
    who: String,
    wanted: CastWanted,
    screen: ScreenId,
    /// How the screens looked before this lay on them.
    glances: Vec<(ScreenId, WindowPicture)>,
    images: Vec<(ScreenId, ImageId)>,
    chosen: Chosen,
    is_done: Option<bool>,
    /// When it was first seen.
    since: Option<Instant>,
    /// The details of a video are in the place of the pictures.
    has_more: bool,
}

impl<'a> Choose<'a> {
    pub fn new(
        asker: &'a mut Asker,
        (asks, wanted): (Asks, &CastWanted),
        (screen, glances): (ScreenId, Vec<(ScreenId, WindowPicture)>),
        desktop: &Desktop,
    ) -> Self {
        let get = &desktop.settings;
        let video = wanted.video.clone().unwrap_or_default();
        let mut wanted = wanted.clone();
        // Nobody knows where a window lies, so somebody far away can only point at a whole screen.
        wanted.windows &= !wanted.uses.any();
        let chosen = Chosen {
            all: if wanted.screens { vec![CastOf::Screen(screen)] } else { Vec::new() },
            uses: wanted.uses,
            remembers: false,
            sound: video.sound.unwrap_or_else(|| get.get(&VIDEO_SOUND)),
            microphone: video.microphone.unwrap_or_else(|| get.get(&VIDEO_MICROPHONE)),
            pointer: if asks == Asks::Video { get.get(&VIDEO_POINTER) } else { wanted.pointer },
            // Others for only one video are not meant for the next ones.
            keeps: video.more.is_empty(),
            details: Details::of(get),
        };
        let who = wanted.who.clone().unwrap_or_default();
        Self {
            asker,
            asks,
            who,
            wanted,
            screen,
            glances,
            images: Vec::new(),
            chosen,
            is_done: None,
            since: None,
            has_more: false,
        }
    }

    /// Nothing if somebody does not want it.
    pub fn chosen(self) -> Option<Chosen> {
        self.is_done.filter(|is| *is).map(|_| self.chosen)
    }

    fn is_asked_for_pictures(&self) -> bool {
        self.wanted.screens || self.wanted.windows
    }

    fn can_go_on(&self) -> bool {
        !self.is_asked_for_pictures() || !self.chosen.all.is_empty()
    }

    fn lines(&self) -> Vec<Line> {
        match self.asks {
            Asks::Video if self.has_more => {
                vec![Line::Rate, Line::Quality, Line::Size, Line::Files, Line::After, Line::Keeps, Line::More]
            }
            Asks::Video => vec![Line::Sound, Line::Microphone, Line::Pointer, Line::More],
            Asks::Change => Vec::new(),
            Asks::Show => {
                // Without pictures it is all that it wants.
                let uses = (self.wanted.uses.any() && self.is_asked_for_pictures()).then_some(Line::Uses);
                let clipboard = self.wanted.uses.clipboard.then_some(Line::Clipboard);
                uses.into_iter().chain(clipboard).chain(self.wanted.can_remember.then_some(Line::Remembers)).collect()
            }
        }
    }

    fn title(&self, desktop: &Desktop) -> (Icon, String, String) {
        let words = &desktop.words;
        let program = called(desktop, &self.who);
        let with = |text: &str| words.fill(text, &[("program", program)]);
        let (icon, title, text) = match self.asks {
            Asks::Video => (
                icons::VIDEO,
                words.say("Record a video").to_string(),
                to_say("Choose what is in it. A red sign on the bar ends it."),
            ),
            Asks::Change => (
                icons::DISPLAY_SHARE,
                with(to_say("What {program} sees from now on")),
                to_say("Until then it sees what it has seen so far."),
            ),
            Asks::Show if !self.is_asked_for_pictures() => (
                icons::MOUSE,
                with(to_say("{program} wants to use this computer")),
                to_say("It can move the pointer and write, as somebody who sits here. A sign on the bar ends it."),
            ),
            Asks::Show if self.wanted.uses.any() => (
                icons::MOUSE,
                with(to_say("{program} wants to see and use this computer")),
                to_say(
                    "Somebody far away sees the whole screen, and everything that comes onto it. A sign on the bar ends it.",
                ),
            ),
            Asks::Show => (
                icons::DISPLAY_SHARE,
                with(to_say("{program} wants to show your screen")),
                to_say(
                    "Others see what you choose here, and everything that happens there. A sign on the bar ends it.",
                ),
            ),
        };
        (icon, title, words.say(text).to_string())
    }

    fn mark(&mut self, of: CastOf) {
        let is_marked = self.chosen.all.contains(&of);
        if !self.wanted.many || self.asks != Asks::Show {
            self.chosen.all = vec![of];
        } else if is_marked {
            self.chosen.all.retain(|it| *it != of);
        } else {
            self.chosen.all.push(of);
        }
    }
}

impl Program for Choose<'_> {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let layer = |screen: ScreenId| Layer {
            name: "plumora-cast",
            screen,
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: -1,
            keys: if screen == self.screen { Keys::Always } else { Keys::Never },
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn shows_windows(&self, _: &Desktop) -> bool {
        self.wanted.windows
    }

    fn is_done(&self) -> bool {
        self.is_done.is_some()
    }

    fn bell(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.asker.bell()
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        self.asker.read();
        // A video is for the person, and not for the program that has begun it.
        if self.asker.is_gone() && self.asks != Asks::Video {
            self.is_done = Some(false);
        }
        false
    }

    fn see_windows(&mut self, desktop: &mut Desktop) {
        let windows = &desktop.windows;
        self.chosen.all.retain(|of| match of {
            CastOf::Window(id) => windows.iter().any(|window| window.id == *id),
            CastOf::Screen(_) => true,
        });
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        ui.painter().fill(all, 0.0, DIM);
        if layer.screen == self.screen {
            self.ask(ui, all, desktop);
        }
        Look::default()
    }
}

impl Choose<'_> {
    fn ask(&mut self, ui: &mut Ui, all: Rect, desktop: &mut Desktop) {
        if ui.ctx.input.take_key(Key::Escape) {
            self.is_done = Some(false);
        }
        let is_read = self.since.get_or_insert_with(Instant::now).elapsed() >= READS;
        let is_mirrored = desktop.words.is_from_right();
        let is_low = all.height() < LOW;
        let (pad, gap) = if is_low { (20.0, 12.0) } else { (PAD, 18.0) };
        let wide = WIDE.min(all.width() - 16.0);
        let inner = wide - 2.0 * pad;
        let (icon, title, text) = self.title(desktop);
        let beside = inner - SIGN - 16.0;
        let title = layout(ui, &title, &TITLE, Some(beside));
        let text = layout(ui, &text, &TEXT, Some(beside));
        let head = (title.size.y + 4.0 + text.size.y).max(SIGN);
        let lines = self.lines();
        let below: f32 = lines.iter().map(|line| line.high(is_low)).sum();
        let low = below + if lines.is_empty() { 0.0 } else { gap };
        let foot = gap + 2.0 + HIGH;
        let most = all.height() - 16.0 - 2.0 * pad - head - gap - low - foot;
        let wanted = if self.has_more { (false, false) } else { (self.wanted.screens, self.wanted.windows) };
        let cards = Cards::of(wanted, desktop, inner, most.max(120.0));
        let list = if self.has_more { VIDEO_STYLES_HIGH } else { cards.high.min(most.max(120.0)) };
        let between = if list > 0.0 { gap } else { 0.0 };
        // What does not fit all the same is rolled, and the answers stay.
        let room = (all.height() - 16.0 - 2.0 * pad - head - between - foot).max(80.0);
        let middle = list + low;
        let high = (2.0 * pad + head + between + middle.min(room) + foot).ceil();
        let (left, top) = (all.center().x - 0.5 * wide, all.center().y - 0.5 * high);
        let place = rect(left.round(), top.round().max(8.0), wide, high);
        panel(ui, place, 18.0);
        let at = |from: f32, wide: f32| {
            if is_mirrored { place.max.x - pad - from - wide } else { place.min.x + pad + from }
        };

        let mut y = place.min.y + pad;
        let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let sign = rect(at(0.0, SIGN), y, SIGN, SIGN);
        ui.painter().fill(sign, 14.0, accent.fade(0.16));
        ui.painter().icon(sign.center(), 24.0, icon, accent);
        let x = at(SIGN + 16.0, beside);
        let lay = |size: f32| if is_mirrored { x + beside - size } else { x };
        ui.painter().text(vec2(lay(title.size.x), y), &title, ink);
        ui.painter().text(vec2(lay(text.size.x), y + title.size.y + 4.0), &text, quiet);
        y += head + between;

        let whole = rect(place.min.x + pad, y, inner, middle.min(room));
        let parts = (lines, list, gap, is_low);
        if middle > room {
            let (roll, scroll) = rolls(whole, 0.6 * pad);
            let id = ui.name("middle");
            ui.at(id, roll, |ui| {
                scroll.id("middle").show(ui, |ui| {
                    let whole = ui.allocate(vec2(ui.available_width(), middle));
                    self.middle(ui, whole, parts, &cards, desktop);
                });
            });
        } else {
            self.middle(ui, whole, parts, &cards, desktop);
        }

        let yes = match self.asks {
            Asks::Show => to_say("Allow"),
            Asks::Change => to_say("Show this"),
            Asks::Video => to_say("Record"),
        };
        let y = place.max.y - pad - HIGH;
        let own = 150.0_f32.min(0.5 * (inner - 10.0));
        for (number, name, is_yes) in [(1.0, to_say("Cancel"), false), (0.0, yes, true)] {
            let from = inner - own - number * (own + 10.0);
            let id = ui.name(("answer", is_yes));
            let answer = Button::new(desktop.words.say(name)).width(own);
            let (answer, is_on) = if is_yes { (answer.prominent(), self.can_go_on()) } else { (answer, true) };
            let place = rect(at(from, own), y, own, HIGH);
            if !is_yes {
                around(ui, place);
            }
            let clicked = ui.at(id, place, |ui| ui.enabled(is_on, |ui| ui.add(answer))).inner.clicked;
            if clicked && (!is_yes || (is_read && self.can_go_on())) {
                self.is_done = Some(is_yes);
                if is_yes && self.asks == Asks::Video && self.chosen.keeps {
                    for (name, word) in self.chosen.details.new_ones(&desktop.settings) {
                        desktop.act(Act::Set { name: name.to_string(), word });
                    }
                }
            }
        }
    }

    /// The pictures or the kinds of videos, and what can be turned on and off below them.
    fn middle(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        (lines, list, gap, is_low): (Vec<Line>, f32, f32, bool),
        cards: &Cards,
        desktop: &mut Desktop,
    ) {
        let top = rect(place.min.x, place.min.y, place.width(), list);
        if self.has_more {
            let details = &mut self.chosen.details;
            let now = [details.rate, details.quality, details.size];
            if let Some(style) = video_styles(ui, &desktop.words, top, now) {
                [details.rate, details.quality, details.size] = style;
            }
        } else if cards.high > 0.0 {
            self.cards(ui, top, cards, desktop);
        }
        if lines.is_empty() {
            return;
        }
        let mut y = top.max.y + gap;
        ground(ui, rect(place.min.x, y, place.width(), place.max.y - y));
        let size = self.chosen.all.first().and_then(|of| match of {
            CastOf::Screen(id) => desktop.screens.iter().find(|screen| screen.id == *id)?.size,
            CastOf::Window(_) => None,
        });
        let inner = place.width() - 28.0;
        for (number, line) in lines.into_iter().enumerate() {
            if number > 0 {
                let between = ui.surface.text().fade(0.08);
                ui.painter().fill(rect(place.min.x + 14.0, y, inner, 1.0), 0.0, between);
            }
            let at = rect(place.min.x + 14.0, y, inner, line.high(is_low));
            if show(ui, at, line, (&mut self.chosen, self.wanted.uses), (&desktop.words, self.has_more, size)) {
                self.has_more = !self.has_more;
                ui.ctx.request_repaint();
            }
            y = at.max.y;
        }
    }

    fn cards(&mut self, ui: &mut Ui, room: Rect, cards: &Cards, desktop: &mut Desktop) {
        let (roll, scroll) = rolls(room, 0.6 * PAD);
        let id = ui.name("cards");
        ui.at(id, roll, |ui| {
            scroll.id("sources").show(ui, |ui| {
                let whole = ui.allocate(vec2(ui.available_width(), cards.high));
                let scale = ui.ctx.pixels_per_point();
                let shown = (((cards.one.x - 16.0) * scale) as u32, ((cards.one.y - NAME - 12.0) * scale) as u32);
                desktop.watch(cards.windows.iter().map(|(window, _)| (window.id, shown)).collect());
                let is_mirrored = desktop.words.is_from_right();
                for (top, text) in &cards.headings {
                    let text = desktop.words.say(text);
                    let line = rect(whole.min.x, whole.min.y + top, whole.width(), HEADING - 8.0);
                    told_heading(ui, ("heading", text), line, text);
                    let text = layout_line(ui, text, &PART, whole.width());
                    let left = if is_mirrored { line.max.x - text.size.x } else { line.min.x };
                    let quiet = ui.surface.secondary();
                    ui.painter().text(vec2(left, line.min.y), &text, quiet);
                }
                let on = |place: &Rect| {
                    let left = if is_mirrored { whole.width() - place.max.x } else { place.min.x };
                    rect(whole.min.x + left, whole.min.y + place.min.y, place.width(), place.height())
                };
                for (screen, name, place) in &cards.screens {
                    let of = CastOf::Screen(*screen);
                    let inner = self.card(ui, on(place), (of, name, None), desktop);
                    self.screen(ui, inner, *screen);
                }
                for (window, place) in &cards.windows {
                    let inner = self.card(
                        ui,
                        on(place),
                        (CastOf::Window(window.id), &window.title, Some(&window.program)),
                        desktop,
                    );
                    show_window(ui, inner, (window.id, &window.program), 44.0, desktop);
                }
            });
        });
    }

    /// Returns where its picture goes.
    fn card(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        (of, name, program): (CastOf, &str, Option<&str>),
        desktop: &Desktop,
    ) -> Rect {
        let is_marked = self.chosen.all.contains(&of);
        let response = button(ui, of, place, is_marked);
        told_choice(ui, &response, place, name, is_marked);
        let accent = ui.ctx.theme.accent;
        let line = ui.surface.text().fade(0.14);
        let (thick, color) = if is_marked { (2.0, accent) } else { (1.0, line) };
        ui.painter().stroke(place, 14.0, thick, color);
        if response.clicked {
            self.mark(of);
        }
        let text = layout_line(ui, name, &CARD, place.width() - 24.0 - SMALL - 8.0);
        let ink = ui.surface.text();
        let middle = place.max.y - 0.5 * NAME - 1.0;
        let all = SMALL + 8.0 + text.size.x;
        let first = place.center().x - 0.5 * all;
        let (sign, left) =
            if desktop.words.is_from_right() { (first + all - SMALL, first) } else { (first, first + SMALL + 8.0) };
        let sign = rect(sign.round(), (middle - 0.5 * SMALL).round(), SMALL, SMALL);
        match program {
            Some(program) => {
                let pixels = (SMALL * ui.ctx.pixels_per_point()).round() as u32;
                show_icon(ui, sign, &desktop.programs.icon_of_window(program, pixels));
            }
            None => ui.painter().icon(sign.center(), SMALL, icons::DISPLAY, ink),
        }
        ui.painter().text(vec2(left.round(), (middle - 0.5 * text.size.y).round()), &text, ink);
        rect(place.min.x + 8.0, place.min.y + 8.0, place.width() - 16.0, place.height() - NAME - 12.0)
    }

    fn screen(&mut self, ui: &mut Ui, room: Rect, screen: ScreenId) {
        let Some((_, picture)) = self.glances.iter().find(|(id, _)| *id == screen) else {
            let quiet = ui.surface.secondary();
            return ui.painter().icon(room.center(), 36.0, icons::DISPLAY, quiet);
        };
        let (wide, high) = picture.size;
        let known = self.images.iter().find(|(id, _)| *id == screen).map(|(_, image)| *image);
        let image = known.or_else(|| ui.ctx.add_image(wide, high, picture.pixels.clone()));
        let Some(image) = image else { return };
        if known.is_none() {
            self.images.push((screen, image));
        }
        let size = vec2(wide as f32, high as f32);
        let scale = (room.width() / size.x).min(room.height() / size.y);
        let place = Rect::from_center_size(room.center(), size * scale);
        ui.painter().image(place, 6.0, image);
        let line = ui.surface.text().fade(0.2);
        ui.painter().stroke(place, 6.0, 1.0, line);
    }
}
