//! The window with the code for the phone. The address only holds while it is open.

use std::os::fd::BorrowedFd;
use std::time::Duration;

use alovira::input::Key;
use alovira::{Button, Progress, QrCode, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_base::{Bell, Heard, bell, complain};
use plumora_look::surface::OwnWindow;
use plumora_look::words::{Words, to_say};
use plumora_look::{Ask, Buttons, Desktop, Program, layout, rolls, told_heading, told_text};

use crate::address::near;
use crate::page::Said;
use crate::server::{Job, Server, Stand};

const NAME: &str = "plumora-send";
const SIZE: (u32, u32) = (420, 660);
const PAD: f32 = 22.0;
const TOP: f32 = 20.0;
const GAP: f32 = 12.0;
const FOOT: f32 = 72.0;
const BUTTON: f32 = 36.0;
const CODE: f32 = 220.0;
const LONG: Duration = Duration::from_secs(600);

const TITLE: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold).max_lines(2);
const TEXT: TextStyle = TextStyle::new(14.0);
const STRONG: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).max_lines(3);
const NOTE: TextStyle = TextStyle::new(12.5);
const LINE: TextStyle = TextStyle::new(14.0).max_lines(1);

enum Now {
    /// The words of the desktop are needed first.
    Waits(Job),
    Runs(Server),
    /// Why there is no address.
    Failed(&'static str),
}

pub struct Sending {
    takes: bool,
    /// What is sent, in one line.
    what: String,
    count: usize,
    now: Now,
    bell: Bell<()>,
    heard: Heard<()>,
    ask: Option<Ask>,
    is_copied: bool,
    is_done: bool,
}

impl Sending {
    pub fn new(job: Job) -> std::io::Result<Self> {
        let (bell, heard) = bell()?;
        let (takes, what, count) = match &job {
            Job::Gives(files) => (false, files.first().map(|(_, name)| name.clone()).unwrap_or_default(), files.len()),
            Job::Takes(_) => (true, String::new(), 0),
        };
        let now = Now::Waits(job);
        Ok(Self { takes, what, count, now, bell, heard, ask: None, is_copied: false, is_done: false })
    }

    fn title(&self) -> &'static str {
        if self.takes { to_say("Get files from a phone") } else { to_say("Send to a phone") }
    }

    /// Opens the door once there is a window.
    fn begin(&mut self, words: &Words) {
        let Now::Waits(job) = &mut self.now else { return };
        let job = std::mem::replace(job, Job::Gives(Vec::new()));
        let Some(near) = near() else {
            self.now =
                Now::Failed(to_say("This computer is in no network. Connect it to the Wi-Fi of the phone first."));
            return;
        };
        let bell = self.bell.clone();
        let tell = move || {
            bell.send(());
        };
        let started = Server::start(job, said(words, self.takes), near.own, LONG, move |other| near.has(other), tell);
        self.now = match started {
            Ok(server) => Now::Runs(server),
            Err(error) => {
                complain!("{NAME}: {error}");
                Now::Failed(to_say("No address could be opened for the phone."))
            }
        };
    }
}

/// What the phone shows.
fn said(words: &Words, takes: bool) -> Said {
    let say = |text: &str| words.say(text).to_string();
    let (title, note) = if takes {
        (to_say("Send files to the computer"), to_say("They come into its folder for downloads."))
    } else {
        (to_say("Files from the computer"), to_say("Tap a button to keep the file."))
    };
    Said {
        code: words.language().code().into(),
        is_from_right: words.is_from_right(),
        title: say(title),
        note: say(note),
        take: say(to_say("Download")),
        choose: say(to_say("Choose files")),
        done: say(to_say("Sent")),
        failed: say(to_say("Failed")),
    }
}

/// What it says about how it goes. Nothing while somebody has to do something first.
fn news(stand: &Stand, takes: bool, count: usize, words: &Words) -> Option<String> {
    let name = |name: &str| format!("\u{2068}{name}\u{2069}");
    if let Some(failed) = &stand.failed {
        return Some(words.fill("“{name}” did not come through. Try it again.", &[("name", &name(failed))]));
    }
    let done = stand.done.len();
    if done == 0 {
        return None;
    }
    if !takes {
        let (done, count) = (done.to_string(), count.to_string());
        return Some(words.fill("{done} of {count} files are on the phone.", &[("done", &done), ("count", &count)]));
    }
    let last = name(stand.done.last()?);
    Some(words.fill("“{name}” is in your downloads.", &[("name", &last)]))
}

impl Program for Sending {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say(self.title()).to_string();
        Some(OwnWindow { program: NAME, title, size: SIZE, least: (340, 320) })
    }

    fn is_done(&self) -> bool {
        self.is_done
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.heard.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        !self.heard.take().is_empty()
    }

    fn asks(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        self.begin(&desktop.words);
        let whole = ui.area();
        let top = title(ui, desktop, whole, desktop.words.say(self.title()));
        let place = rect(whole.min.x + PAD, top, whole.width() - 2.0 * PAD, whole.max.y - FOOT - top);
        let (area, scroll) = rolls(place, 0.75 * PAD);
        let id = ui.name("all");
        ui.at(id, area, |ui| {
            scroll.show(ui, |ui| {
                ui.spacing = GAP;
                self.all(ui, &desktop.words);
            });
        });
        let address = match &self.now {
            Now::Runs(server) if !server.stand().is_over => Some(server.address()),
            _ => None,
        };
        let close = if ui.ctx.input.take_key(Key::Escape) { Some(0) } else { None };
        match foot(ui, &desktop.words, whole, address.is_some(), self.is_copied).or(close) {
            Some(0) => self.is_done = true,
            Some(_) => {
                self.ask = address.map(Ask::CopyText);
                self.is_copied = true;
                ui.ctx.request_repaint();
            }
            None => {}
        }
    }
}

impl Sending {
    fn all(&self, ui: &mut Ui, words: &Words) {
        let server = match &self.now {
            Now::Runs(server) => server,
            Now::Failed(why) => return text(ui, words, "why", words.say(why), &TEXT, true),
            Now::Waits(_) => return,
        };
        if !self.takes {
            let count = self.count.to_string();
            let what =
                if self.count == 1 { self.what.clone() } else { words.fill("{count} files", &[("count", &count)]) };
            text(ui, words, "what", &what, &STRONG, true);
        }
        let stand = server.stand();
        if stand.is_over {
            let over = match stand.runs.is_empty() {
                true if stand.done.is_empty() => to_say("The time is over. Nobody has used the address."),
                true => to_say("This is over. The address no longer works."),
                false => to_say("The last files are still on their way. Leave the window open."),
            };
            text(ui, words, "over", words.say(over), &TEXT, true);
        } else {
            let address = server.address();
            let line = ui.allocate(vec2(ui.available_width(), CODE));
            let id = ui.name("code");
            let code = Rect::from_center_size(line.center(), vec2(CODE, CODE));
            let name = words.say("The code with the address for the phone");
            ui.at(id, code, |ui| ui.add(QrCode::new(name, address.as_str()).size(CODE)));
            // It is read from the left in every language.
            text(ui, words, "address", &format!("\u{2066}{address}\u{2069}"), &NOTE, true);
        }
        self.runs(ui, words, &stand);
        if let Some(news) = news(&stand, self.takes, self.count, words) {
            text(ui, words, "news", &news, &STRONG, true);
        }
        if stand.is_over {
            return;
        }
        let how = to_say("Point the camera of the phone at the code. The phone has to be in the same network.");
        text(ui, words, "how", words.say(how), &TEXT, true);
        let safe = to_say(
            "It is not encrypted: others in this network could read along, so only use it in your own. \
             The address ends with this window, or after ten minutes.",
        );
        text(ui, words, "safe", words.say(safe), &NOTE, false);
        let port = server.port().to_string();
        let wall = to_say(
            "If the phone finds nothing, a firewall on this computer may block port {port}, \
             or the Wi-Fi keeps its devices apart.",
        );
        text(ui, words, "wall", &words.fill(wall, &[("port", &port)]), &NOTE, false);
    }

    fn runs(&self, ui: &mut Ui, words: &Words, stand: &Stand) {
        for (id, name, done, long) in &stand.runs {
            text(ui, words, ("run", id), name, &LINE, true);
            let far = if *long == 0 { 1.0 } else { (*done as f64 / *long as f64) as f32 };
            let (key, place) = (ui.name(("far", id)), ui.allocate(vec2(ui.available_width(), 6.0)));
            ui.at(key, place, |ui| ui.add(Progress::new(name.as_str(), far).width(place.width())));
        }
    }
}

/// Lines below the others, from where the language begins.
fn text(ui: &mut Ui, words: &Words, id: impl std::hash::Hash, text: &str, style: &TextStyle, is_strong: bool) {
    let wide = ui.available_width();
    let laid = layout(ui, text, style, Some(wide));
    let line = ui.allocate(vec2(wide, laid.size.y.ceil()));
    told_text(ui, id, line, text);
    let ink = if is_strong { ui.surface.text() } else { ui.surface.secondary() };
    let left = if words.is_from_right() { line.max.x - laid.size.x } else { line.min.x };
    ui.painter().text(vec2(left, line.min.y), &laid, ink);
}

/// Says where the rest begins.
fn title(ui: &mut Ui, desktop: &Desktop, whole: Rect, title: &str) -> f32 {
    let (left, right) = Buttons::of(&desktop.settings, &desktop.words).room();
    let from = whole.min.x + PAD.max(left + GAP);
    let wide = whole.max.x - PAD.max(right + GAP) - from;
    let laid = layout(ui, title, &TITLE, Some(wide));
    let line = rect(from, whole.min.y + TOP, wide, laid.size.y);
    told_heading(ui, "title", line, title);
    let (at, ink) = (if desktop.words.is_from_right() { line.max.x - laid.size.x } else { from }, ui.surface.text());
    ui.painter().text(vec2(at, line.min.y), &laid, ink);
    line.min.y + (laid.size.y + GAP).max(40.0)
}

/// The buttons at the foot. Says which one was pressed.
fn foot(ui: &mut Ui, words: &Words, whole: Rect, has_address: bool, is_copied: bool) -> Option<usize> {
    let copy = if is_copied { to_say("Copied") } else { to_say("Copy the address") };
    let (mut from, mut pressed) = (PAD, None);
    for (at, name) in [to_say("Close"), copy].into_iter().enumerate().take(if has_address { 2 } else { 1 }) {
        let name = words.say(name);
        let most = 0.5 * (whole.width() - 2.0 * PAD - 10.0);
        let wide = (layout(ui, name, &LINE, None).size.x + 36.0).clamp(96.0, most);
        let left = if words.is_from_right() { whole.min.x + from } else { whole.max.x - from - wide };
        from += wide + 10.0;
        let (id, place) = (ui.name(("button", at)), rect(left, whole.max.y - PAD - BUTTON, wide, BUTTON));
        let button = Button::new(name).width(wide);
        let button = if at == 0 { button.prominent() } else { button };
        if ui.at(id, place, |ui| ui.add(button)).inner.clicked {
            pressed = Some(at);
        }
    }
    pressed
}

#[cfg(test)]
mod tests {
    use plumora_look::words::{Language, Words};

    use super::news;
    use crate::server::Stand;

    #[test]
    fn it_says_what_has_happened() {
        let words = Words::of(Language::from_locale("C"));
        let say = |stand: &Stand, takes| news(stand, takes, 3, &words).unwrap_or_default();
        let mut stand = Stand::default();
        assert_eq!(say(&stand, false), "");
        stand.done = vec!["a".into(), "b".into()];
        assert_eq!(say(&stand, false), "2 of 3 files are on the phone.");
        assert_eq!(say(&stand, true), "“\u{2068}b\u{2069}” is in your downloads.");
        stand.failed = Some("c".into());
        assert!(say(&stand, true).contains("did not come through"));
    }
}
