//! What the lock screen shows: the login of one person, and around it what they want to be seen. It never
//! has the password, only the number of its letters.

use super::clock::DARK_INK;
use super::*;
use crate::lock::missed::{self, Missed};
use crate::login::{self, PADDING, Person, people};
use std::f32::consts::TAU;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Instant;

/// What somebody has done there that only the lock itself can do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Deed {
    Enter,
    NextLayout,
    Board,
}

/// The ways to leave the computer, as `systemctl` calls them, and the one to another person.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Way {
    Sleep,
    Restart,
    ShutDown,
    Switch,
}

#[derive(Default)]
pub struct Locked {
    pub person: Option<Person>,
    /// How many letters were typed, and what they are if PAM lets them be seen.
    pub letters: usize,
    pub open_text: Option<String>,
    /// What is asked for, if not the password.
    pub question: Option<String>,
    pub is_busy: bool,
    /// What went wrong.
    pub failure: Option<Word>,
    /// What a module of PAM says, and whether it is bad news.
    pub note: Option<(String, bool)>,
    pub capitals: bool,
    pub layout: Option<String>,
    pub can_type: bool,
    /// Whether the keys are for the field and not for a button.
    pub is_at_field: bool,
    pub back_to_field: bool,
    /// Whether the wallpaper is bright behind the clock.
    pub is_bright: bool,
    /// When it began, in seconds since 1970, and the messages that came later.
    since: u64,
    messages: Vec<Missed>,
    cover: Option<Cover>,
    can_switch: bool,
    /// What was pressed once and has to be pressed again, and until when.
    armed: Option<(Way, Instant)>,
    /// The next picture of the screensaver, if somebody has looked for it, and if there is one.
    pub next_picture: Option<Option<PathBuf>>,
    pub deeds: Vec<Deed>,
}

/// The picture of what plays: of which song, and its colors.
struct Cover {
    of: (String, String),
    pixels: Vec<u8>,
    turn: u64,
}

/// The sides of the picture of what plays.
const COVER: u32 = 96;
/// How much a picture file may have.
const MOST: u64 = 16 << 20;

const WIDTH: f32 = 380.0;
const GAP: f32 = 12.0;

/// The part of the screen at the bottom that belongs to the buttons there.
const FLOOR: f32 = 100.0;

/// The height of the card without a message below its button.
const CARD: f32 = 246.0;
/// The face stands so far above the card.
const FACE: f32 = 46.0;

/// How the screensaver looks at this moment.
#[derive(Clone, Copy, Debug)]
pub struct SaverLook {
    /// Whether pictures lie below, and not only black.
    pub has_pictures: bool,
    /// Counts the places of the clock, or the pictures.
    pub turn: u64,
    /// How much of it can be seen, from 0 to 1.
    pub there: f32,
}

impl Shell {
    /// For the lock: what other programs know was asked elsewhere, because one of them could hang.
    pub fn for_lock([dark, contrast]: [bool; 2]) -> Self {
        let still = settings::is_still();
        let mut shell = Self {
            language: Language::of_session(),
            dark,
            whole: crate::system::is_whole(),
            still,
            contrast,
            style: Style::read(),
            // As on the desktop.
            sky: (!still).then(|| Now::read().minutes / 15 * 15),
            ..Default::default()
        };
        shell.follow_calendar();
        shell
    }

    /// What somebody who cannot see it hears first.
    pub fn title_of_lock(&self) -> String {
        format!("{}, {}", self.say(Word::LockPage), Now::read().time(self.style.half_days))
    }

    pub fn is_still(&self) -> bool {
        self.still
    }

    /// The wallpaper of the lock for a screen with this size, soft if the person wants that.
    pub fn draw_lock_paper(&self, screen: u32, size: (u32, u32)) {
        let (paper, soft) = (self.paper(screen), self.style.lock_blurred);
        let draw = move || {
            let pixels = paper.draw(size).map(|pixels| if soft { soften(&pixels, size) } else { pixels });
            Painted { screen, size, paper, pixels }
        };
        self.worker.ask(&format!("paper-{screen}"), draw, |shell, painted| shell.papers.push(painted));
    }

    /// A picture of the screensaver.
    pub fn draw_saver(&self, screen: u32, size: (u32, u32), picture: PathBuf) {
        let own = Shell { style: Style { picture: Some(picture), ..Style::default() }, ..Default::default() };
        let paper = own.paper(screen);
        let draw = move || Painted { screen, size, pixels: paper.draw(size), paper };
        self.worker.ask(&format!("paper-{screen}"), draw, |shell, painted| shell.papers.push(painted));
    }

    /// Asks the desktop what has come.
    pub fn ask_missed(&self) {
        let since = self.locked.as_ref().map_or(0, |locked| locked.since);
        if self.style.lock_missed {
            self.worker.ask(
                "missed",
                move || missed::ask(since),
                |shell, messages| {
                    let (Some(locked), Some(messages)) = (&mut shell.locked, messages) else { return };
                    locked.messages = messages;
                },
            );
        }
    }

    /// Asks who plays, and for its picture.
    pub fn ask_player(&self) {
        if !self.style.lock_music {
            return;
        }
        self.worker.ask("media", media::player, |shell, player| {
            let song = player.as_ref().map(|player| (player.title.clone(), player.artist.clone()));
            let Some(locked) = &mut shell.locked else { return };
            let is_known = locked.cover.as_ref().map(|cover| &cover.of) == song.as_ref();
            if !is_known {
                locked.cover = None;
            }
            if let (Some(of), Some(player)) = (song.filter(|_| !is_known), player.clone()) {
                let find = move || media::picture_of(&player).and_then(|path| read_cover(&path));
                shell.worker.ask("cover", find, |shell, pixels| {
                    if let (Some(locked), Some(pixels)) = (&mut shell.locked, pixels) {
                        let turn =
                            SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos());
                        locked.cover = Some(Cover { of, pixels, turn: turn as u64 });
                    }
                });
            }
            shell.hear_player(player);
        });
    }

    /// Asks whether somebody else can log in beside this session.
    pub fn ask_switch(&self) {
        self.worker.ask("switch", can_switch, |shell, can| {
            if let Some(locked) = &mut shell.locked {
                locked.can_switch = can;
            }
        });
    }

    fn ink(&self, bright: bool) -> Color {
        if bright { DARK_INK } else { Color::WHITE }
    }

    /// The screensaver. It is only light: nothing there can be pressed.
    pub fn show_saver(&mut self, ui: &mut Ui, look: SaverLook) {
        let screen = ui.ctx.screen();
        if look.has_pictures {
            self.write_clock(
                ui,
                rect(screen.min.x, screen.max.y - 140.0, screen.width() - 12.0, 112.0),
                false,
            );
            ui.painter().fill(screen, 0.0, Color::BLACK.fade(1.0 - look.there));
            return;
        }
        ui.painter().fill(screen, 0.0, Color::BLACK);
        let size = self.clock_size(screen);
        // Each time somewhere else, in an order that nobody sees.
        let part = |turn: u64| (turn.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f32 / (1 << 24) as f32;
        let free = vec2(screen.width() - size.x, screen.height() - size.y).max(Vec2::ZERO);
        let place = vec2(free.x * part(look.turn * 2 + 1), free.y * part(look.turn * 2 + 2));
        let place = rect(screen.min.x + place.x, screen.min.y + place.y, size.x, size.y);
        self.write_lock_clock(ui, place, Color::WHITE.fade(0.85 * look.there), None);
    }

    /// How much room the clock takes with its date.
    fn clock_size(&self, screen: Rect) -> Vec2 {
        let date = if self.style.lock_date { 34.0 } else { 0.0 };
        let width = 640.0_f32.min(screen.width());
        match self.style.lock_clock {
            0 => vec2(width, date),
            2 => vec2(width, 2.0 * self.dial() + 12.0 + date),
            _ => vec2(width, self.digits() * 1.18 + date),
        }
    }

    fn digits(&self) -> f32 {
        [56.0, 84.0, 124.0][self.style.lock_size.min(2)]
    }

    fn dial(&self) -> f32 {
        [48.0, 66.0, 92.0][self.style.lock_size.min(2)]
    }

    /// The clock and the date in the middle of a place, with a shadow where something else lies behind them.
    fn write_lock_clock(&self, ui: &mut Ui, place: Rect, ink: Color, shadow: Option<Color>) {
        let now = Now::read();
        let high = place.height() - if self.style.lock_date { 34.0 } else { 0.0 };
        let upper = rect(place.min.x, place.min.y, place.width(), high);
        let layers = shadow.map(|color| (vec2(0.0, 1.5), color)).into_iter().chain([(Vec2::ZERO, ink)]);
        for (by, color) in layers {
            match self.style.lock_clock {
                0 => {}
                2 => self.draw_dial(ui, upper.center() + by, &now, color),
                _ => {
                    let time = if self.style.lock_seconds {
                        now.time_with_seconds(self.style.half_days)
                    } else {
                        now.time(self.style.half_days)
                    };
                    let bold = TextStyle::new(self.digits()).weight(Weight::Bold).max_lines(1);
                    label(ui, upper.translate(by), &time, bold, color, 0.5);
                }
            }
            if self.style.lock_date {
                let line = rect(place.min.x + by.x, upper.max.y + by.y, place.width(), 30.0);
                let date = now.date(&self.style.date, &self.language);
                let style = TextStyle::new(18.0).weight(Weight::Bold).max_lines(1);
                label(ui, line, &date, style, color.fade(0.9), 0.5);
            }
        }
        let rest = if self.style.lock_seconds && self.style.lock_clock > 0 {
            Now::rest_of_second()
        } else {
            now.rest()
        };
        ui.ctx.request_repaint_after(rest);
    }

    fn draw_dial(&self, ui: &mut Ui, center: Vec2, now: &Now, color: Color) {
        let radius = self.dial();
        let at = |part: f32, far: f32| {
            let (sin, cos) = (part * TAU).sin_cos();
            center + vec2(sin, -cos) * radius * far
        };
        let ring = Rect::from_center_size(center, Vec2::splat(2.0 * radius));
        ui.painter().stroke(ring, Corners::Capsule, radius * 0.045, color);
        for hour in 0..12 {
            let (part, is_quarter) = (hour as f32 / 12.0, hour % 3 == 0);
            let (start, width) = if is_quarter { (0.76, 0.045) } else { (0.83, 0.025) };
            ui.painter().line(at(part, start), at(part, 0.88), radius * width, color);
        }
        let (minute, second) = (now.minutes as f32 / 60.0, now.second as f32 / 60.0);
        ui.painter().line(center, at((minute / 12.0).fract(), 0.48), radius * 0.075, color);
        ui.painter().line(center, at(minute.fract(), 0.7), radius * 0.05, color);
        let accent = ui.ctx.theme.accent;
        if self.style.lock_seconds {
            ui.painter().line(at(second + 0.5, 0.12), at(second, 0.78), radius * 0.022, accent);
        }
        ui.painter().fill(
            Rect::from_center_size(center, Vec2::splat(radius * 0.14)),
            Corners::Capsule,
            accent,
        );
    }

    /// The lock on one screen. Only one of them has the card, the others show the time.
    pub fn show_lock(&mut self, ui: &mut Ui, has_card: bool) {
        let Some(mut locked) = self.locked.take() else { return };
        told::begin(ui);
        let mut screen = ui.ctx.screen();
        let whole = screen;
        if has_card && self.board.is_some() {
            let height = self.board_size().1;
            let width = self.board_size().0.min(screen.width() - 2.0 * MARGIN);
            let left = screen.center().x - width / 2.0;
            let place = rect(left, screen.max.y - height - MARGIN, width, height);
            Panel::new("board", place).corners(20.0).padding(10.0).show(ui, |ui| {
                // Whoever hears its keys knows the password.
                let is_heard = ui.ctx.accessibility();
                ui.ctx.set_accessibility(false);
                self.show_board(ui);
                ui.ctx.set_accessibility(is_heard);
            });
            screen.max.y = place.min.y - MARGIN;
        }
        // On a bright wallpaper dark letters, and on each the edge of the other kind.
        let ink = self.ink(locked.is_bright);
        let shadow = self.ink(!locked.is_bright).fade(0.35);
        let clock = self.clock_size(whole);
        if !has_card {
            let place = Rect::from_center_size(screen.center(), clock);
            self.write_lock_clock(ui, place, ink, Some(shadow));
            self.locked = Some(locked);
            return;
        }

        let more = if self.says(&locked).is_some() { 44.0 } else { 0.0 };
        let more = ui.ctx.animate(Id::new("lock-more"), more, Motion::SMOOTH);
        let width = WIDTH.min(screen.width() - 32.0);
        let has_ways = self.board.is_none();
        let room = screen.height() - if has_ways { FLOOR } else { 8.0 };

        // What has no room stays away, the least important first.
        let programs = missed::by_program(&locked.messages);
        let extras = [
            (Extra::Note, if self.style.lock_note.is_empty() { 0.0 } else { self.note_height(ui, width) }),
            (Extra::Music, if self.media.player.is_some() { 76.0 } else { 0.0 }),
            (Extra::Missed, missed_height(&programs)),
        ];
        let clock_room = if clock.y > 0.0 { clock.y + 14.0 } else { 0.0 };
        let mut rest = room - FACE - CARD - more - 16.0;
        let has_clock = clock.y > 0.0 && rest >= clock_room;
        if has_clock {
            rest -= clock_room;
        }
        let mut below = Vec::new();
        for (extra, height) in extras {
            if height > 0.0 && rest >= height + GAP {
                rest -= height + GAP;
                below.push((extra, height));
            }
        }
        let left = screen.center().x - width / 2.0;
        // A little above the middle, where people look.
        let mut top = screen.min.y + 8.0 + rest * 0.45;
        if has_clock {
            let place = rect(screen.center().x - clock.x / 2.0, top, clock.x, clock.y);
            let now = Now::read();
            let date = now.date(&self.style.date, &self.language);
            // Without the seconds, which nobody wants to hear one after the other.
            told::passage_of(ui, "clock", place, &format!("{}, {date}", now.time(self.style.half_days)));
            self.write_lock_clock(ui, place, ink, Some(shadow));
            top += clock_room;
        }
        top += FACE;
        let card = rect(left, top, width, CARD + more);
        Panel::new("lock", card)
            .corners(26.0)
            .padding(PADDING)
            .show(ui, |ui| self.lock_card(&mut locked, ui));
        top += CARD + more + GAP;
        for (extra, height) in below {
            let place = rect(left, top, width, height);
            match extra {
                Extra::Note => self.show_lock_note(ui, place),
                Extra::Music => self.show_music(&mut locked, ui, place),
                Extra::Missed => self.show_missed(&programs, ui, place),
            }
            top += height + GAP;
        }
        if has_ways {
            let used = self.show_ways(&mut locked, ui, screen);
            self.show_lock_facts(&mut locked, ui, screen, used);
        }
        self.locked = Some(locked);
    }

    fn lock_card(&mut self, locked: &mut Locked, ui: &mut Ui) {
        let area = ui.area();
        let row = |top: f32, height: f32| rect(area.min.x, area.min.y + top, area.width(), height);
        if let Some(person) = &locked.person {
            self.show_person(person, ui, area);
        }
        self.secret_field(locked, ui, row(92.0, 48.0));
        if self.enter_button(ui, row(148.0, 44.0), locked.is_busy, Word::Unlock) && !locked.is_busy {
            locked.deeds.push(Deed::Enter);
        }
        if let Some((text, is_bad)) = self.says(locked) {
            // The reason alone does not say that the password was wrong.
            let is_reason = locked.failure == Some(Word::WrongPassword) && text == self.say(Word::CapsLockOn);
            let whole =
                if is_reason { format!("{} {text}", self.say(Word::WrongPassword)) } else { text.clone() };
            told::announce(ui, &whole);
            let color = if is_bad { login::alarm(ui) } else { ui.surface.text() };
            write(ui, row(200.0, 40.0), &text, TextStyle::new(13.0).max_lines(2), color, 0.5);
        }
    }

    /// The one thing that is most worth to be said below the button, and whether it is bad news.
    fn says(&self, locked: &Locked) -> Option<(String, bool)> {
        let say = |word| Some((self.say(word).to_string(), true));
        match (&locked.note, locked.failure) {
            // Of an account that has expired PAM says the same.
            (Some((note, true)), Some(failure)) if failure != Word::AccountExpired => {
                Some((format!("{} {note}", self.say(failure)), true))
            }
            (Some((note, true)), _) => Some((note.clone(), true)),
            // This is why a password is wrong, if it is.
            (_, Some(Word::WrongPassword) | None) if locked.capitals => {
                Some((self.say(Word::CapsLockOn).to_string(), locked.failure.is_some()))
            }
            (_, Some(failure)) => say(failure),
            (Some((note, false)), None) => Some((note.clone(), false)),
            (None, None) => None,
        }
    }

    /// A field with a dot for every letter. There is no way to see the password.
    fn secret_field(&self, locked: &mut Locked, ui: &mut Ui, place: Rect) {
        let id = ui.name("secret");
        let r = ui.interact(id, place, Sense::Click);
        ui.focusable(&r);
        let hint = locked.question.as_deref().unwrap_or(self.say(Word::Password)).to_string();
        // Neither what was typed nor whether anything was.
        told::tell(ui, (id, place), Role::PasswordInput, &hint, |node| node);
        if r.clicked || std::mem::take(&mut locked.back_to_field) || ui.ctx.focus().is_none() {
            ui.ctx.set_focus(Some(id));
        }
        locked.is_at_field = ui.ctx.focus() == Some(id);
        let (color, quiet, ground) = (ui.surface.text(), ui.surface.secondary(), ui.surface.fill());
        ui.painter().fill(place, 12.0, ground);
        let edge = if locked.failure.is_some() { ui.ctx.theme.danger } else { ui.ctx.theme.accent };
        if locked.is_at_field || locked.failure.is_some() {
            ui.painter().stroke(place, 12.0, if self.contrast { 2.5 } else { 1.5 }, edge);
        }
        let sign = self.turn(place, rect(place.min.x + 12.0, place.min.y, 22.0, place.height()));
        ui.painter().icon(sign.center(), 18.0, icons::LOCK, quiet);
        let end = if locked.can_type { 46.0 } else { 12.0 };
        let inner = rect(place.min.x + 44.0, place.min.y, place.width() - 44.0 - end, place.height());
        let inner = self.turn(place, inner);
        if let Some(text) = &locked.open_text {
            let side = if self.language.starts_right() { 1.0 } else { 0.0 };
            draw_text(ui, inner, text, TextStyle::new(15.0).max_lines(1), color, side);
        } else if locked.letters == 0 {
            self.label(ui, inner, &hint, TextStyle::new(15.0).max_lines(1), quiet);
        } else {
            const STEP: f32 = 13.0;
            // The last ones, as far as there is room.
            let count = locked.letters.min((inner.width() / STEP) as usize);
            for index in 0..count {
                let dot = rect(inner.min.x + STEP * index as f32 + 1.0, inner.center().y - 4.0, 8.0, 8.0);
                ui.painter().fill(self.turn(inner, dot), Corners::Capsule, color);
            }
        }
        if locked.can_type {
            let keys = self.turn(place, rect(place.max.x - 42.0, place.min.y + 4.0, 38.0, 40.0));
            let r = spot(ui, "keys", keys, self.board.is_some());
            named(ui, &r, self.say(Word::Keyboard));
            ui.painter().icon(keys.center(), 19.0, icons::KEYBOARD, quiet);
            if r.clicked {
                locked.deeds.push(Deed::Board);
                locked.back_to_field = true;
            }
        }
    }

    fn note_height(&self, ui: &mut Ui, width: f32) -> f32 {
        let layout = ui.ctx.text.layout(&self.style.lock_note, &note_style(), Some(width - 66.0));
        layout.size.y.max(20.0) + 24.0
    }

    /// What the person wants to tell those who come by.
    fn show_lock_note(&self, ui: &mut Ui, place: Rect) {
        Panel::new("note", place).corners(18.0).padding(0.0).show(ui, |ui| {
            let words = format!("{}: {}", self.say(Word::LockNote), self.style.lock_note);
            told::passage_of(ui, "note", place, &words);
            let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
            let sign = self.turn(place, rect(place.min.x + 16.0, place.min.y, 22.0, place.height()));
            ui.painter().icon(sign.center(), 19.0, icons::NOTE, accent);
            let text = rect(place.min.x + 50.0, place.min.y, place.width() - 66.0, place.height());
            self.write(ui, self.turn(place, text), &self.style.lock_note, note_style(), color);
        });
    }

    /// What plays. Its texts come from anybody, and are cut to one line each.
    fn show_music(&mut self, locked: &mut Locked, ui: &mut Ui, place: Rect) {
        let Some(player) = self.media.player.clone() else { return };
        let mut pressed = None;
        Panel::new("music", place).corners(18.0).padding(0.0).show(ui, |ui| {
            told::passage(ui, "song", place);
            let (color, quiet, ground) = (ui.surface.text(), ui.surface.secondary(), ui.surface.fill());
            let cover = self.turn(place, rect(place.min.x + 12.0, place.min.y + 12.0, 52.0, 52.0));
            match locked.cover.as_ref().and_then(|cover| cover.image(ui)) {
                Some(image) => ui.painter().image(cover, 10.0, image),
                None => {
                    ui.painter().fill(cover, 10.0, ground);
                    ui.painter().icon(cover.center(), 24.0, icons::MUSIC, quiet);
                }
            }
            const SIDE: f32 = 36.0;
            let buttons = rect(place.max.x - 12.0 - 3.0 * SIDE, place.min.y + 20.0, 3.0 * SIDE, SIDE);
            let line = |top: f32, height: f32| {
                let left = place.min.x + 76.0;
                self.turn(place, rect(left, place.min.y + top, buttons.min.x - 8.0 - left, height))
            };
            let title = if player.title.is_empty() { self.say(Word::Music) } else { &player.title };
            let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
            if player.artist.is_empty() {
                self.write(ui, line(0.0, 76.0), title, bold, color);
            } else {
                self.write(ui, line(18.0, 20.0), title, bold, color);
                self.write(ui, line(39.0, 19.0), &player.artist, TextStyle::new(12.0).max_lines(1), quiet);
            }
            // As on the panel: a tape runs to the right everywhere.
            let buttons = self.turn(place, buttons);
            let ways = [
                (icons::SKIP_PREVIOUS, player.can_go_back, "Previous", Word::PreviousPiece),
                if player.playing {
                    (icons::PAUSE, true, "PlayPause", Word::OnlyPause)
                } else {
                    (icons::PLAY, true, "PlayPause", Word::Play)
                },
                (icons::SKIP_NEXT, player.can_go_on, "Next", Word::NextPiece),
            ];
            for (index, (icon, can, deed, name)) in ways.into_iter().enumerate() {
                let button = rect(buttons.min.x + SIDE * index as f32, buttons.min.y, SIDE, SIDE);
                if can {
                    let r = spot(ui, ("music", index), button, false);
                    named(ui, &r, self.say(name));
                    if r.clicked {
                        pressed = Some(deed);
                    }
                }
                ui.painter().icon(button.center(), 19.0, icon, if can { color } else { color.fade(0.35) });
            }
        });
        if let Some(deed) = pressed {
            self.press_media(deed);
            ui.ctx.request_repaint();
        }
    }

    /// How many messages came from which program, and what is in the newest one if it may be read here.
    fn show_missed(&self, programs: &[(usize, Missed)], ui: &mut Ui, place: Rect) {
        Panel::new("missed", place).corners(18.0).padding(0.0).show(ui, |ui| {
            let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
            for (index, (count, missed)) in programs.iter().take(MOST_PROGRAMS).enumerate() {
                let row = rect(place.min.x, place.min.y + 6.0 + LINE * index as f32, place.width(), LINE);
                let more = [&missed.title, &missed.text].map(String::as_str);
                let more = more.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" · ");
                let small = TextStyle::new(12.0).max_lines(1);
                if ui.ctx.accessibility() {
                    let seen = seen_of(ui, &more, &small, row.width() - 106.0);
                    let count = count.to_string();
                    let words = [self.say(Word::Messages), &missed.name, &count, &seen];
                    let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
                    told::passage_of(ui, ("missed", index), row, &words.join(", "));
                }
                let logo = self.turn(row, rect(row.min.x + 14.0, row.min.y + 7.0, 26.0, 26.0));
                match missed.picture.as_deref().and_then(|path| picture(ui, path)) {
                    Some(drawing) => ui.painter().image(logo, 0.0, drawing),
                    None => ui.painter().icon(logo.center(), 20.0, icons::BELL, quiet),
                }
                let count = if *count > 99 { "99+".to_string() } else { count.to_string() };
                let badge = rect(row.max.x - 46.0, row.min.y + 9.0, 32.0, 22.0);
                let badge = self.turn(row, badge);
                ui.painter().fill(badge, Corners::Capsule, accent);
                let bold = TextStyle::new(12.0).weight(Weight::Bold).max_lines(1);
                write(ui, badge, &count, bold, accent.contrasting(), 0.5);
                let line = |top: f32, height: f32| {
                    self.turn(row, rect(row.min.x + 52.0, row.min.y + top, row.width() - 106.0, height))
                };
                let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
                if more.is_empty() {
                    self.write(ui, line(0.0, LINE), &missed.name, bold, color);
                } else {
                    self.write(ui, line(2.0, 19.0), &missed.name, bold, color);
                    self.write(ui, line(20.0, 18.0), &more, small, quiet);
                }
            }
        });
    }

    /// Sleep and the like, at the end of the bottom, and how wide that is. What ends programs wants to be pressed twice.
    fn show_ways(&self, locked: &mut Locked, ui: &mut Ui, screen: Rect) -> f32 {
        const WAY: f32 = 92.0;
        let mut ways = Vec::new();
        if locked.can_switch {
            ways.push((icons::USER, Word::SwitchPerson, Way::Switch));
        }
        if self.style.lock_ways {
            ways.extend([
                (icons::MOON, Word::Sleep, Way::Sleep),
                (icons::REFRESH, Word::Restart, Way::Restart),
                (icons::POWER, Word::ShutDown, Way::ShutDown),
            ]);
        }
        if ways.is_empty() {
            return 0.0;
        }
        locked.armed.take_if(|(_, until)| *until <= Instant::now());
        let width = WAY * ways.len() as f32 + 12.0;
        let place = rect(screen.max.x - width - 20.0, screen.max.y - 88.0, width, 68.0);
        Panel::new("ways", self.turn(screen, place)).corners(18.0).padding(6.0).show(ui, |ui| {
            let (area, plain, accent) = (ui.area(), ui.surface.text(), ui.ctx.theme.accent);
            for (index, (icon, name, way)) in ways.into_iter().enumerate() {
                let button = rect(area.min.x + WAY * index as f32, area.min.y, WAY, 56.0);
                let button = self.turn(area, button);
                let is_armed = locked.armed.is_some_and(|(armed, _)| armed == way);
                let r = spot(ui, ("way", index), button, false);
                let color = if is_armed { accent.contrasting() } else { plain };
                if is_armed {
                    ui.painter().fill(button, 12.0, accent);
                    // Its name changes, but nobody would hear that.
                    told::announce(ui, self.say(Word::PressAgain));
                }
                ui.painter().icon(button.center() - vec2(0.0, 9.0), 19.0, icon, color);
                let text = rect(button.min.x + 4.0, button.min.y + 33.0, WAY - 8.0, 18.0);
                let name = self.say(if is_armed { Word::PressAgain } else { name });
                label(ui, text, name, TextStyle::new(11.5).max_lines(1), color, 0.5);
                if !r.clicked {
                    continue;
                }
                let words: &[&str] = match way {
                    Way::Sleep => &["systemctl", "suspend"],
                    Way::Restart if is_armed => &["systemctl", "reboot"],
                    Way::ShutDown if is_armed => &["systemctl", "poweroff"],
                    Way::Switch => {
                        self.worker.tell("switching", switch);
                        continue;
                    }
                    _ => {
                        locked.armed = Some((way, Instant::now() + ARMED));
                        ui.ctx.request_repaint_after(ARMED);
                        continue;
                    }
                };
                locked.armed = None;
                run(words);
            }
        });
        width + 20.0
    }

    /// In which language the keys type, how full the battery is.
    fn show_lock_facts(&mut self, locked: &mut Locked, ui: &mut Ui, screen: Rect, used: f32) {
        let battery = self.look_at_battery();
        let style = TextStyle::new(12.5).max_lines(1);
        let layout = locked.layout.clone().map(|name| (width_of(ui, &name, &style, 150.0) + 1.0, name));
        let level = battery.map(|(level, _)| format!("{level}%"));
        let level = level.map(|text| (width_of(ui, &text, &style, 60.0) + 1.0, text));
        let part = |width: Option<f32>| width.map_or(0.0, |width| width + 52.0);
        let widths = (part(layout.as_ref().map(|it| it.0)), part(level.as_ref().map(|it| it.0)));
        let width = widths.0 + widths.1;
        // On a narrow screen the buttons need the room.
        if width == 0.0 || width + used + 40.0 > screen.width() {
            return;
        }
        let place = rect(screen.min.x + 20.0, screen.max.y - 64.0, width, 44.0);
        Panel::new("facts", self.turn(screen, place)).corners(18.0).padding(0.0).show(ui, |ui| {
            let (area, color) = (ui.area(), ui.surface.text());
            let mut left = area.min.x;
            let mut show = |ui: &mut Ui, wide: f32, text: &str| {
                let sign = self.turn(area, rect(left + 14.0, area.min.y, 20.0, area.height()));
                let words = self.turn(area, rect(left + 40.0, area.min.y, wide - 50.0, area.height()));
                self.write(ui, words, text, style, color);
                left += wide;
                sign
            };
            if let Some((_, name)) = &layout {
                let button = self.turn(area, rect(area.min.x + 3.0, area.min.y + 3.0, widths.0 - 6.0, 38.0));
                if spot(ui, "layout", button, false).clicked {
                    locked.deeds.push(Deed::NextLayout);
                    locked.back_to_field = true;
                }
                let sign = show(ui, widths.0, name);
                ui.painter().icon(sign.center(), 17.0, icons::KEYBOARD, color);
            }
            if let (Some((_, text)), Some((level, charging))) = (&level, battery) {
                let part = self.turn(area, rect(area.max.x - widths.1, area.min.y, widths.1, area.height()));
                told::passage_of(ui, "battery", part, &format!("{}: {text}", self.say(Word::Battery)));
                let sign = show(ui, widths.1, text);
                show_battery(ui, sign, level, charging);
            }
        });
    }
}

/// How it looks: whether it is dark, whether it stands out more, and how large its texts are in percent. The last one
/// is whether a screen reader is there. Another program answers, which can hang.
pub fn looks() -> [u8; 5] {
    let [low, high, ..] = settings::text_size().to_le_bytes();
    let is_read = crate::reader::is_wanted() || crate::reader::is_running();
    [look::is_dark().into(), settings::is_strong().into(), low, high, is_read.into()]
}

/// What stands below the card, if there is room.
#[derive(Clone, Copy)]
enum Extra {
    Note,
    Music,
    Missed,
}

/// How long somebody has to press a button again.
const ARMED: Duration = Duration::from_secs(4);
/// So many programs are named, each in a line.
const MOST_PROGRAMS: usize = 3;
const LINE: f32 = 40.0;

fn note_style() -> TextStyle {
    TextStyle::new(14.5).max_lines(3)
}

/// About as much of a line as can be seen in this room. Nobody hears more of a message than others can read.
fn seen_of(ui: &mut Ui, text: &str, style: &TextStyle, room: f32) -> String {
    let part = room / ui.ctx.text.layout(text, style, None).size.x.max(1.0);
    text.chars().take((text.chars().count() as f32 * part) as usize).collect()
}

fn missed_height(programs: &[(usize, Missed)]) -> f32 {
    let count = programs.len().min(MOST_PROGRAMS);
    if count == 0 { 0.0 } else { LINE * count as f32 + 12.0 }
}

impl Locked {
    pub fn new(since: u64) -> Self {
        let name = crate::lock::pam::person().map(|name| name.to_string_lossy().into_owned());
        let person = name.map(|name| {
            let all = people(&std::fs::read_to_string("/etc/passwd").unwrap_or_default());
            let known = all.into_iter().find(|person| person.name == name);
            // Whoever comes from the directory of a company is not in this file.
            known.unwrap_or_else(|| Person { full: name.clone(), name })
        });
        Self { person, since, is_at_field: true, can_type: true, ..Default::default() }
    }
}

impl Cover {
    /// For this interface, each of which has its own memory.
    fn image(&self, ui: &mut Ui) -> Option<ImageId> {
        let id = Id::new("cover");
        let known = ui.ctx.get::<Option<(ImageId, u64)>>(id);
        if let Some((image, turn)) = known
            && turn == self.turn
        {
            return Some(image);
        }
        let image = match known {
            Some((image, _)) if ui.ctx.update_image(image, COVER, COVER, self.pixels.clone()) => image,
            _ => ui.ctx.add_image(COVER, COVER, self.pixels.clone())?,
        };
        ui.ctx.set(id, Some((image, self.turn)));
        Some(image)
    }
}

/// Reads a picture that a program of the session has named. It can be anything: a pipe on which nobody writes, a device, or a bomb. It is decoded by another program,
/// which has little time and memory.
fn read_cover(path: &Path) -> Option<Vec<u8>> {
    if !path.is_absolute() {
        return None;
    }
    let flags = rustix::fs::OFlags::NONBLOCK.bits() as i32;
    let mut file = std::fs::File::options().read(true).custom_flags(flags).open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    Read::take(&mut file, MOST + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MOST {
        return None;
    }
    let drawing = style::framed(&bytes, (COVER, COVER), &Style::default(), style::Part::default()).ok()?;
    let limits = ["--signal=KILL", "10", "sh", "-c", "ulimit -v 2097152; exec rsvg-convert --unlimited"];
    let picture =
        paper::convert(std::process::Command::new("timeout").args(limits), drawing.as_bytes()).ok()?;
    let (width, height, pixels) = decode_png(std::io::Cursor::new(picture), 1 << 20).ok()?;
    ((width, height) == (COVER, COVER)).then_some(pixels)
}

const MANAGER: &str = "org.freedesktop.DisplayManager";
const SEAT: &str = "org.freedesktop.DisplayManager.Seat";

/// Whether the login manager can show its screen beside this session. greetd cannot.
fn can_switch() -> bool {
    let Ok(seat) = std::env::var("XDG_SEAT_PATH") else { return false };
    let words = [
        "busctl",
        "--system",
        "--timeout=2",
        "--auto-start=no",
        "get-property",
        MANAGER,
        &seat,
        SEAT,
        "CanSwitch",
    ];
    crate::system::ask(&words).is_some_and(|answer| answer.trim() == "b true")
}

fn switch() {
    if let Ok(seat) = std::env::var("XDG_SEAT_PATH") {
        apps::call(&["busctl", "--system", "--timeout=5", "call", MANAGER, &seat, SEAT, "SwitchToGreeter"]);
    }
}

/// Whether the wallpaper is bright behind the clock of the lock.
pub fn is_bright_above(pixels: &[u8], (width, height): (u32, u32)) -> bool {
    paper::is_bright_at(pixels, width, (width / 4, height / 12), (width * 3 / 4, height / 3))
}

/// Makes a picture soft: it is made small, blurred and made large again, which no eye can tell from more work.
fn soften(pixels: &[u8], (width, height): (u32, u32)) -> Vec<u8> {
    const SMALLER: usize = 8;
    const REACH: isize = 3;
    let (width, height) = (width as usize, height as usize);
    if width == 0 || height == 0 || pixels.len() < width * height * 4 {
        return pixels.to_vec();
    }
    let (wide, high) = (width.div_ceil(SMALLER), height.div_ceil(SMALLER));
    let mut small = vec![[0.0_f32; 3]; wide * high];
    for (index, field) in small.iter_mut().enumerate() {
        let (left, top) = (index % wide * SMALLER, index / wide * SMALLER);
        let mut count = 0.0;
        for y in (top..(top + SMALLER).min(height)).step_by(2) {
            for x in (left..(left + SMALLER).min(width)).step_by(2) {
                let at = (y * width + x) * 4;
                (0..3).for_each(|part| field[part] += f32::from(pixels[at + part]));
                count += 1.0;
            }
        }
        field.iter_mut().for_each(|part| *part /= count);
    }
    for turn in 0..4 {
        let (across, down) = if turn % 2 == 0 { (1, 0) } else { (0, 1) };
        let before = small.clone();
        for (index, field) in small.iter_mut().enumerate() {
            let (x, y) = ((index % wide) as isize, (index / wide) as isize);
            let mut sum = [0.0; 3];
            for step in -REACH..=REACH {
                let x = (x + step * across).clamp(0, wide as isize - 1) as usize;
                let y = (y + step * down).clamp(0, high as isize - 1) as usize;
                (0..3).for_each(|part| sum[part] += before[y * wide + x][part]);
            }
            *field = sum.map(|sum| sum / (2 * REACH + 1) as f32);
        }
    }
    let mut large = Vec::with_capacity(width * height * 4);
    // Between the middles of two fields lies a bit of both.
    let between = |at: usize, count: usize| {
        let place = ((at as f32 + 0.5) / SMALLER as f32 - 0.5).clamp(0.0, count as f32 - 1.0);
        (place as usize, (place as usize + 1).min(count - 1), place.fract())
    };
    let columns: Vec<_> = (0..width).map(|x| between(x, wide)).collect();
    for y in 0..height {
        let (above, below, part) = between(y, high);
        for &(left, right, share) in &columns {
            let mix = |row: usize, color: usize| {
                let (first, second) = (small[row * wide + left][color], small[row * wide + right][color]);
                first + (second - first) * share
            };
            for color in 0..3 {
                let (first, second) = (mix(above, color), mix(below, color));
                // A sign that nobody sees keeps wide areas from having stripes.
                let grain = ((y * 7 + left * 13 + color) % 4) as f32 / 4.0;
                large.push((first + (second - first) * part + grain) as u8);
            }
            large.push(255);
        }
    }
    large
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::Viewport;
    use alovira::input::{Event, Key};

    fn shell() -> Shell {
        let person = Person { name: "a".to_string(), full: "Ada".to_string() };
        let locked = Locked { person: Some(person), can_type: true, ..Default::default() };
        Shell { language: Language::new(0), locked: Some(locked), still: true, ..Default::default() }
    }

    fn frame(shell: &mut Shell, ctx: &mut Context, size: (f32, f32), events: Vec<Event>) {
        shell.screen = (size.0 as u32, size.1 as u32);
        ctx.theme = theme(shell);
        let size = Viewport::new(vec2(size.0, size.1), 1.0);
        _ = ctx.run(size, 0.0, events, |ctx| Ui::root(ctx, |ui| shell.show_lock(ui, true)));
    }

    #[test]
    fn it_fits_on_every_screen_in_every_language() {
        for index in 0..LANGUAGES.len() {
            for size in [(640.0, 400.0), (1024.0, 768.0), (1920.0, 1080.0), (600.0, 1024.0)] {
                let mut shell = shell();
                shell.language = Language::new(index);
                shell.style.lock_note = "W".repeat(200);
                shell.style.lock_size = 2;
                shell.media.player = Some(Default::default());
                let missed = Missed { number: 2, name: "Mail".to_string(), ..Default::default() };
                let locked = shell.locked.as_mut().unwrap();
                locked.messages = vec![missed];
                locked.note = Some(("W".repeat(120), true));
                let mut ctx = Context::default();
                frame(&mut shell, &mut ctx, size, Vec::new());
                frame(&mut shell, &mut ctx, size, Vec::new());
                assert!(shell.locked.is_some());
            }
        }
    }

    #[test]
    fn the_keys_belong_to_the_field_until_somebody_goes_elsewhere() {
        let (mut shell, mut ctx) = (shell(), Context::default());
        let is_at_field = |shell: &Shell| shell.locked.as_ref().unwrap().is_at_field;
        frame(&mut shell, &mut ctx, (1024.0, 768.0), Vec::new());
        assert!(is_at_field(&shell));
        frame(&mut shell, &mut ctx, (1024.0, 768.0), vec![Event::Key(Key::Tab)]);
        frame(&mut shell, &mut ctx, (1024.0, 768.0), Vec::new());
        assert!(!is_at_field(&shell));
        shell.locked.as_mut().unwrap().back_to_field = true;
        frame(&mut shell, &mut ctx, (1024.0, 768.0), Vec::new());
        assert!(is_at_field(&shell));
    }

    /// What a screen reader gets of the lock, and where the keyboard is.
    fn hear(shell: &mut Shell, ctx: &mut Context, events: Vec<Event>) -> (Vec<told::Part>, Option<Id>) {
        shell.screen = (1024, 768);
        (ctx.theme, shell.style.lock_missed) = (theme(shell), true);
        ctx.set_accessibility(true);
        let mut parts = Vec::new();
        let output = ctx.run(Viewport::new(vec2(1024.0, 768.0), 1.0), 0.0, events, |ctx| {
            Ui::root(ctx, |ui| {
                shell.show_lock(ui, true);
                parts = told::gather(ui);
            })
        });
        (parts, output.focus)
    }

    #[test]
    fn everything_on_it_has_a_name_and_can_be_reached() {
        let mut shell = shell();
        shell.style.lock_note = "Back at three".to_string();
        (shell.style.lock_ways, shell.style.lock_music) = (true, true);
        let mut player = media::Player::default();
        player.title = "A song".to_string();
        shell.media.player = Some(player);
        let text = format!("{}SECRET", "W".repeat(100));
        let missed = Missed { number: 2, name: "Mail".to_string(), text, ..Default::default() };
        shell.locked.as_mut().unwrap().messages = vec![missed];
        let mut ctx = Context::default();
        let (mut names, mut reached) = (Vec::new(), Vec::new());
        for _ in 0..40 {
            let (parts, focus) = hear(&mut shell, &mut ctx, vec![Event::Key(Key::Tab)]);
            reached.extend(focus);
            names = parts;
        }
        for part in names.iter().filter(|part| told::is_control(part.node.role)) {
            assert!(!part.node.name.trim().is_empty(), "{part:?}");
            assert!(reached.contains(&part.node.id), "{part:?}");
        }
        let names: Vec<&str> = names.iter().map(|part| part.node.name.as_str()).collect();
        for name in
            ["Password", "Keyboard", "Unlock", "Note for others: Back at three", "A song", "Play", "Sleep"]
        {
            assert_eq!(names.iter().filter(|known| **known == name).count(), 1, "{name} in {names:?}");
        }
        // What is cut away on the screen is not heard either.
        assert!(names.iter().any(|name| name.starts_with("Notifications, Mail")), "{names:?}");
        assert!(!names.iter().any(|name| name.contains("SECRET")), "{names:?}");
        // A button that ends everything is pressed twice.
        shell.locked.as_mut().unwrap().armed = Some((Way::Restart, Instant::now() + ARMED));
        let (parts, _) = hear(&mut shell, &mut ctx, Vec::new());
        assert!(parts.iter().any(|part| part.is_news && part.node.name == Word::PressAgain.english()));
    }

    #[test]
    fn nobody_hears_what_is_typed() {
        let (mut shell, mut ctx) = (shell(), Context::default());
        let told = |shell: &mut Shell, ctx: &mut Context| {
            hear(shell, ctx, Vec::new());
            let (parts, focus) = hear(shell, ctx, Vec::new());
            let of = |part: &told::Part| (part.node.role, part.node.name.clone(), part.node.value.clone());
            (parts.iter().map(of).collect::<Vec<_>>(), focus)
        };
        let nothing = told(&mut shell, &mut ctx);
        for letters in [1, 2, 9, 200] {
            shell.locked.as_mut().unwrap().letters = letters;
            assert_eq!(told(&mut shell, &mut ctx), nothing, "{letters}");
        }
        // PAM may let it be seen. That does not mean that it may be heard.
        shell.locked.as_mut().unwrap().open_text = Some("letmein".to_string());
        assert_eq!(told(&mut shell, &mut ctx), nothing);
    }

    #[test]
    fn a_wrong_password_is_heard_also_when_the_reason_is_shown() {
        let (mut shell, mut ctx) = (shell(), Context::default());
        let mut news = |failure, capitals| {
            let locked = shell.locked.as_mut().unwrap();
            (locked.failure, locked.capitals) = (failure, capitals);
            let (parts, _) = hear(&mut shell, &mut ctx, Vec::new());
            parts.into_iter().find(|part| part.is_news).map(|part| part.node.name)
        };
        let (wrong, caps) = (Word::WrongPassword.english(), Word::CapsLockOn.english());
        assert_eq!(news(None, false), None);
        assert_eq!(news(None, true).as_deref(), Some(caps));
        assert_eq!(news(Some(Word::WrongPassword), false).as_deref(), Some(wrong));
        assert_eq!(news(Some(Word::WrongPassword), true), Some(format!("{wrong} {caps}")));
    }

    #[test]
    fn the_reason_goes_before_the_result() {
        let shell = shell();
        let says = |locked: Locked| shell.says(&locked);
        let wrong = || Locked { failure: Some(Word::WrongPassword), ..Default::default() };
        let text = |word: Word| word.english().to_string();
        assert_eq!(says(Locked::default()), None);
        assert_eq!(says(wrong()), Some((text(Word::WrongPassword), true)));
        assert_eq!(says(Locked { capitals: true, ..wrong() }), Some((text(Word::CapsLockOn), true)));
        let note = |is_bad| Some(("Closed for 10 minutes".to_string(), is_bad));
        let both = Some((format!("{} Closed for 10 minutes", text(Word::WrongPassword)), true));
        assert_eq!(says(Locked { note: note(true), capitals: true, ..wrong() }), both);
        assert_eq!(says(Locked { note: note(true), ..Default::default() }), note(true));
        assert_eq!(says(Locked { note: note(false), ..Default::default() }), note(false));
    }

    #[test]
    fn a_soft_picture_has_the_colors_of_the_sharp_one() {
        let size = (100, 40);
        let half: Vec<u8> = (0..size.0 * size.1)
            .flat_map(|at| if at % size.0 < 50 { [200, 100, 0, 255] } else { [0, 100, 200, 255] })
            .collect();
        let soft = soften(&half, size);
        assert_eq!(soft.len(), half.len());
        let at = |x: usize| &soft[(20 * 100 + x) * 4..][..4];
        assert!(at(2)[0] > 180 && at(97)[0] < 20 && (60..140).contains(&at(50)[0]), "{:?}", at(50));
        assert!(soft.as_chunks::<4>().0.iter().all(|dot| (99..=101).contains(&dot[1]) && dot[3] == 255));
        assert!(soften(&[], (0, 0)).is_empty());
    }

    #[test]
    fn a_cover_that_is_no_picture_is_left_out() {
        for path in ["/dev/zero", "/proc/self/mem", "/", "relative.png", "/nothing.png", "/etc/passwd"] {
            assert!(read_cover(Path::new(path)).is_none(), "{path}");
        }
    }
}
