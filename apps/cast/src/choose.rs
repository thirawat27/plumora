//! Asks who may see what. Nothing is shown to anybody without a yes here, or one that was given for the next time, too.

use std::time::{Duration, Instant};

use alovira::input::Key;
use alovira::{Button, Color, Icon, ImageId, Rect, TextStyle, Toggle, Ui, Weight, icons, rect, vec2};
use plumora_look::link::{CastWanted, Uses};
use plumora_look::settings::{VIDEO_MICROPHONE, VIDEO_POINTER, VIDEO_SOUND};
use plumora_look::surface::{CastOf, Depth, Edges, Keys, Layer, Look, ScreenId, Window, WindowPicture};
use plumora_look::words::to_say;
use plumora_look::{
    Desktop, Program, button, layout, layout_line, panel, rolls, show_window, told_choice, told_heading,
};

use crate::asker::Asker;
use crate::sources::called;

const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.45);
/// A click that was meant for what lay below does not allow anything.
const READS: Duration = Duration::from_millis(600);
const WIDE: f32 = 720.0;
const PAD: f32 = 24.0;
const SIGN: f32 = 44.0;
const HIGH: f32 = 36.0;
const LINE: f32 = 40.0;
const BETWEEN: f32 = 12.0;
const HEADING: f32 = 30.0;
/// Below the picture, on a card.
const NAME: f32 = 30.0;
const TITLE: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold).max_lines(2);
const TEXT: TextStyle = TextStyle::new(14.0).max_lines(4);
const PART: TextStyle = TextStyle::new(13.0).weight(Weight::Semibold).max_lines(1);
const CARD: TextStyle = TextStyle::new(13.0).max_lines(1);

/// What somebody has allowed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub all: Vec<CastOf>,
    pub uses: Uses,
    /// Also for the next time.
    pub remembers: bool,
    pub sound: bool,
    pub microphone: bool,
    pub pointer: bool,
}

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
}

/// One that can be turned on and off below the pictures.
#[derive(Clone, Copy)]
enum Line {
    Uses,
    Remembers,
    Sound,
    Microphone,
    Pointer,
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
        };
        let who = wanted.who.clone().unwrap_or_default();
        Self { asker, asks, who, wanted, screen, glances, images: Vec::new(), chosen, is_done: None, since: None }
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
            Asks::Video => vec![Line::Sound, Line::Microphone, Line::Pointer],
            Asks::Change => Vec::new(),
            Asks::Show => {
                // Without pictures it is all that it wants.
                let uses = (self.wanted.uses.any() && self.is_asked_for_pictures()).then_some(Line::Uses);
                uses.into_iter().chain(self.wanted.can_remember.then_some(Line::Remembers)).collect()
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
        let wide = WIDE.min(all.width() - 16.0);
        let inner = wide - 2.0 * PAD;
        let (icon, title, text) = self.title(desktop);
        let beside = inner - SIGN - 16.0;
        let title = layout(ui, &title, &TITLE, Some(beside));
        let text = layout(ui, &text, &TEXT, Some(beside));
        let head = (title.size.y + 4.0 + text.size.y).max(SIGN);
        let lines = self.lines();
        let low = lines.len() as f32 * LINE + if lines.is_empty() { 0.0 } else { 12.0 };
        let cards = Cards::of(self, desktop, inner);
        let most = (all.height() - 48.0 - head - low - HIGH - 2.0 * PAD - 36.0).max(120.0);
        let list = cards.high.min(most);
        let between = if cards.high > 0.0 { 18.0 } else { 0.0 };
        let high = (2.0 * PAD + head + between + list + low + 20.0 + HIGH).ceil();
        let (left, top) = (all.center().x - 0.5 * wide, all.center().y - 0.5 * high);
        let place = rect(left.round(), top.round().max(8.0), wide, high);
        panel(ui, place, 18.0);
        let at = |from: f32, wide: f32| {
            if is_mirrored { place.max.x - PAD - from - wide } else { place.min.x + PAD + from }
        };

        let mut y = place.min.y + PAD;
        let (ink, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let sign = rect(at(0.0, SIGN), y, SIGN, SIGN);
        ui.painter().fill(sign, 14.0, accent.fade(0.16));
        ui.painter().icon(sign.center(), 24.0, icon, accent);
        let x = at(SIGN + 16.0, beside);
        let lay = |size: f32| if is_mirrored { x + beside - size } else { x };
        ui.painter().text(vec2(lay(title.size.x), y), &title, ink);
        ui.painter().text(vec2(lay(text.size.x), y + title.size.y + 4.0), &text, quiet);
        y += head + between;

        if cards.high > 0.0 {
            self.cards(ui, rect(place.min.x + PAD, y, inner, list), &cards, desktop);
        }
        y += list + if lines.is_empty() { 0.0 } else { 12.0 };
        for line in lines {
            self.line(ui, rect(place.min.x + PAD, y, inner, LINE), line, desktop);
            y += LINE;
        }

        let yes = match self.asks {
            Asks::Show => to_say("Allow"),
            Asks::Change => to_say("Show this"),
            Asks::Video => to_say("Record"),
        };
        let y = place.max.y - PAD - HIGH;
        let own = 150.0_f32.min(0.5 * (inner - 10.0));
        for (number, name, is_yes) in [(1.0, to_say("Cancel"), false), (0.0, yes, true)] {
            let from = inner - own - number * (own + 10.0);
            let id = ui.name(("answer", is_yes));
            let answer = Button::new(desktop.words.say(name)).width(own);
            let (answer, is_on) = if is_yes { (answer.prominent(), self.can_go_on()) } else { (answer, true) };
            let place = rect(at(from, own), y, own, HIGH);
            let clicked = ui.at(id, place, |ui| ui.enabled(is_on, |ui| ui.add(answer))).inner.clicked;
            if clicked && (!is_yes || (is_read && self.can_go_on())) {
                self.is_done = Some(is_yes);
            }
        }
    }

    fn line(&mut self, ui: &mut Ui, place: Rect, line: Line, desktop: &Desktop) {
        let (is, name) = match line {
            Line::Uses => (self.chosen.uses.any(), to_say("It can use the mouse and the keyboard")),
            Line::Remembers => (self.chosen.remembers, to_say("Allow it the next time without asking")),
            Line::Sound => (self.chosen.sound, to_say("With what the computer plays")),
            Line::Microphone => (self.chosen.microphone, to_say("With the microphone")),
            Line::Pointer => (self.chosen.pointer, to_say("With the pointer")),
        };
        let name = desktop.words.say(name);
        let is_mirrored = desktop.words.is_from_right();
        let wide = 48.0;
        let text = layout_line(ui, name, &TEXT, place.width() - wide - 12.0);
        let left = if is_mirrored { place.max.x - text.size.x } else { place.min.x };
        let ink = ui.surface.text();
        ui.painter().text(vec2(left.round(), (place.center().y - 0.5 * text.size.y).round()), &text, ink);
        let left = if is_mirrored { place.min.x } else { place.max.x - wide };
        let accent = ui.ctx.theme.accent;
        let (id, mut now) = (ui.name(("line", name)), is);
        ui.at(id, rect(left, place.min.y + 7.0, wide, LINE - 14.0), |ui| {
            ui.add(Toggle::new(name, &mut now).hide_label().tint(accent).scale(0.86));
        });
        if now == is {
            return;
        }
        match line {
            Line::Uses => self.chosen.uses = if now { self.wanted.uses } else { Uses::default() },
            Line::Remembers => self.chosen.remembers = now,
            Line::Sound => self.chosen.sound = now,
            Line::Microphone => self.chosen.microphone = now,
            Line::Pointer => self.chosen.pointer = now,
        }
    }

    fn cards(&mut self, ui: &mut Ui, room: Rect, cards: &Cards, desktop: &mut Desktop) {
        let (around, scroll) = rolls(room, 0.6 * PAD);
        let id = ui.name("cards");
        ui.at(id, around, |ui| {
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
                    let inner = self.card(ui, on(place), of, name);
                    self.screen(ui, inner, *screen);
                }
                for (window, place) in &cards.windows {
                    let inner = self.card(ui, on(place), CastOf::Window(window.id), &window.title);
                    show_window(ui, inner, (window.id, &window.program), 44.0, desktop);
                }
            });
        });
    }

    /// Returns where its picture goes.
    fn card(&mut self, ui: &mut Ui, place: Rect, of: CastOf, name: &str) -> Rect {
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
        let text = layout_line(ui, name, &CARD, place.width() - 20.0);
        let ink = ui.surface.text();
        let at = vec2(place.center().x - 0.5 * text.size.x, place.max.y - 0.5 * NAME - 0.5 * text.size.y - 1.0);
        ui.painter().text(vec2(at.x.round(), at.y.round()), &text, ink);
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

/// Where everything lies that can be chosen, from the corner where lines begin.
struct Cards {
    headings: Vec<(f32, &'static str)>,
    screens: Vec<(ScreenId, String, Rect)>,
    windows: Vec<(Window, Rect)>,
    one: alovira::Vec2,
    high: f32,
}

impl Cards {
    fn of(asks: &Choose, desktop: &Desktop, wide: f32) -> Self {
        let columns = ((wide + BETWEEN) / (200.0 + BETWEEN)).floor().max(1.0);
        let one = (wide - (columns - 1.0) * BETWEEN) / columns;
        let one = vec2(one.floor(), (0.5625 * (one - 16.0) + NAME + 12.0).round());
        let mut own = Self { headings: Vec::new(), screens: Vec::new(), windows: Vec::new(), one, high: 0.0 };
        let lay = |own: &mut Self, count: usize, heading| -> Vec<Rect> {
            if count == 0 {
                return Vec::new();
            }
            let top = if own.high > 0.0 { own.high + 16.0 } else { 0.0 };
            own.headings.push((top, heading));
            let top = top + HEADING - 4.0;
            let place = |number: usize| {
                let (row, column) = ((number as f32 / columns).floor(), number as f32 % columns);
                rect(column * (one.x + BETWEEN) + 1.0, top + row * (one.y + BETWEEN), one.x - 2.0, one.y)
            };
            let rows = (count as f32 / columns).ceil();
            own.high = top + rows * (one.y + BETWEEN) - BETWEEN + 2.0;
            (0..count).map(place).collect()
        };
        if asks.wanted.screens {
            let places = lay(&mut own, desktop.screens.len(), to_say("Whole screens"));
            let all = desktop.screens.iter().zip(places);
            own.screens = all.map(|(screen, place)| (screen.id, screen.name.clone(), place)).collect();
        }
        if asks.wanted.windows {
            let places = lay(&mut own, desktop.windows.len(), to_say("Windows"));
            own.windows = desktop.windows.iter().cloned().zip(places).collect();
        }
        own
    }
}
