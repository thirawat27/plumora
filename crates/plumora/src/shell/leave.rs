//! The end of the session: some seconds to think again, and what is not saved yet.

use super::*;
use crate::system::seat::{self, Holder, Ways};
use alovira::input::Key;
use std::time::Instant;

/// How long the windows have to close by themselves. One that asks whether to save stays longer.
const CLOSING: Duration = Duration::from_millis(2500);
/// After this the session should have ended. If it has not, the desktop is there again.
const GOING: Duration = Duration::from_secs(20);

const WIDTH: f32 = 460.0;
const HEAD: f32 = 74.0;
const ROW: f32 = 46.0;
const BUTTONS: f32 = 44.0;
const LINK: f32 = 36.0;
/// How many of them are listed.
const MOST: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    LogOut,
    Restart,
    ShutDown,
}

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// It happens by itself then, unless the person has asked for the dialog only.
    Asking(Option<Instant>),
    /// The windows were asked to close.
    Closing,
    /// These do not want it.
    Held(Vec<Holder>),
    /// These are still open.
    Open,
    Going,
}

/// An end that has begun.
pub(super) struct Leave {
    end: End,
    /// Where the computer starts then: a word for `systemctl`.
    into: Option<String>,
    step: Step,
    /// Whether the dialog is there. When it goes, the person stays.
    is_shown: bool,
    /// Whether the person wants it although a program does not.
    anyway: bool,
}

#[derive(Default)]
pub struct Leaving {
    now: Option<Leave>,
    /// The last one, whose dialog looks as it was while it goes.
    gone: Option<Leave>,
    /// Counts the steps, so that what was meant for an earlier one does nothing.
    turn: u64,
    ways: Ways,
    /// Whether the dialog has another size now.
    pub resized: bool,
}

/// What stands at the bottom of the dialog.
#[derive(Clone, PartialEq)]
enum Link {
    Firmware,
    System(String, String),
    Switch,
}

impl End {
    fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "log-out" => Self::LogOut,
            "restart" => Self::Restart,
            "shut-down" => Self::ShutDown,
            _ => return None,
        })
    }

    fn face(self) -> (Icon, Word, Word) {
        match self {
            Self::LogOut => (icons::SIGN_OUT, Word::LogOut, Word::AskLogOut),
            Self::Restart => (icons::REFRESH, Word::Restart, Word::AskRestart),
            Self::ShutDown => (icons::POWER, Word::ShutDown, Word::AskShutDown),
        }
    }

    fn command(self, into: Option<&str>, anyway: bool) -> Vec<String> {
        let mut words: Vec<&str> = match self {
            Self::LogOut => vec!["plumora-leave", "labwc", "--exit"],
            Self::Restart => vec!["plumora-leave", "systemctl", "reboot"],
            Self::ShutDown => vec!["plumora-leave", "systemctl", "poweroff"],
        };
        if self != Self::LogOut {
            words.extend(into);
            words.extend(anyway.then_some("--ignore-inhibitors"));
        }
        words.into_iter().map(str::to_string).collect()
    }
}

impl Shell {
    pub(super) fn is_leaving(&self) -> bool {
        self.leaving.now.is_some()
    }

    /// What the dialog shows.
    fn shown_leave(&self) -> Option<&Leave> {
        self.leaving.now.as_ref().or(self.leaving.gone.as_ref())
    }

    /// Asks what else is possible, before somebody can want it.
    pub(super) fn ask_ways_out(&self) {
        self.worker.ask("ways out", seat::ways, |shell, ways| {
            shell.leaving.resized |= shell.leaving.ways != ways;
            shell.leaving.ways = ways;
        });
    }

    /// The word of a key or of a program.
    pub fn leave_by_word(&mut self, word: &str) {
        if let Some(end) = End::from_word(word) {
            self.ask_ways_out();
            self.leave(end, false);
        }
    }

    /// Begins the end. `thinks` shows the dialog also where it should happen at once, and does not hurry.
    pub(super) fn leave(&mut self, end: End, thinks: bool) {
        self.open = None;
        let seconds = u64::from(self.style.leave_time);
        let time = Duration::from_secs(seconds);
        let until = (!thinks).then(|| Instant::now() + time);
        let is_shown = thinks || seconds > 0;
        self.leaving.now =
            Some(Leave { end, into: None, step: Step::Asking(until), is_shown, anyway: false });
        self.leaving.turn += 1;
        self.leaving.resized = true;
        if !is_shown {
            return self.close_all();
        }
        self.open = Some(View::Leave);
        if until.is_some() {
            self.come_back(time, Self::close_all);
        }
    }

    /// Goes on after some time, unless something else has happened since.
    fn come_back(&mut self, after: Duration, then: fn(&mut Self)) {
        self.leaving.turn += 1;
        let (turn, teller) = (self.leaving.turn, self.worker.teller());
        std::thread::spawn(move || {
            std::thread::sleep(after);
            teller.tell(move |shell| {
                if shell.leaving.turn == turn && shell.is_leaving() {
                    then(shell);
                }
            });
        });
    }

    fn step(&mut self, step: Step) {
        self.leaving.turn += 1;
        self.leaving.resized = true;
        let Some(leave) = &mut self.leaving.now else { return };
        leave.step = step;
        // Now there is something to say.
        if matches!(leave.step, Step::Held(_) | Step::Open) {
            leave.is_shown = true;
            self.open = Some(View::Leave);
        }
    }

    /// Lets the programs end, unless one of the system must not be disturbed.
    fn close_all(&mut self) {
        let Some(leave) = &self.leaving.now else { return };
        let asks = leave.end != End::LogOut && !leave.anyway;
        self.step(Step::Closing);
        let turn = self.leaving.turn;
        let holders = move || if asks { seat::holders() } else { Vec::new() };
        self.worker.ask("holders", holders, move |shell, holders| {
            if shell.leaving.turn != turn || !shell.is_leaving() {
                return;
            }
            if !holders.is_empty() {
                return shell.step(Step::Held(holders));
            }
            // What is open now is what the next session opens again.
            shell.keep_programs_now();
            if shell.windows.is_empty() {
                return shell.end_now();
            }
            let all = shell.windows.iter().map(|window| Wish::Close(window.number));
            shell.wishes.extend(all);
            shell.come_back(CLOSING, |shell| shell.step(Step::Open));
        });
    }

    /// A window has come or gone.
    pub(super) fn go_when_all_is_closed(&mut self) {
        let waits = self.leaving.now.as_ref().is_some_and(|leave| {
            leave.step == Step::Open || leave.step == Step::Closing && !self.worker.is_busy("holders")
        });
        if waits && self.windows.is_empty() {
            self.end_now();
        }
        // Each of those that are listed takes room.
        self.leaving.resized |= self.leaving.now.as_ref().is_some_and(|leave| leave.step == Step::Open);
    }

    fn end_now(&mut self) {
        self.step(Step::Going);
        let Some(leave) = &self.leaving.now else { return };
        let words = leave.end.command(leave.into.as_deref(), leave.anyway);
        self.come_back(GOING, Self::stay);
        let turn = self.leaving.turn;
        self.worker.ask(
            "leave",
            move || crate::apps::call(&words.iter().map(String::as_str).collect::<Vec<_>>()),
            move |shell, done| {
                // Such as without the password that it needs. Somebody can have asked for another end since then.
                if !done && shell.leaving.turn == turn {
                    shell.stay();
                }
            },
        );
    }

    fn stay(&mut self) {
        if let Some(leave) = self.leaving.now.take() {
            self.leaving.gone = Some(leave);
        }
        self.leaving.turn += 1;
        if self.open == Some(View::Leave) {
            self.open = None;
        }
        self.follow_programs();
    }

    /// The Escape key and a click beside the dialog mean the same as its button. Once it is going on,
    /// nothing holds it up any more.
    pub fn follow_leave(&mut self) {
        let Some(leave) = &self.leaving.now else { return };
        if leave.is_shown && self.open != Some(View::Leave) && leave.step != Step::Going {
            self.stay();
        }
    }

    fn links(&self) -> Vec<Link> {
        let ways = &self.leaving.ways;
        let Some(Leave { end, step: Step::Asking(_), .. }) = self.shown_leave() else { return Vec::new() };
        match end {
            End::LogOut => ways.others.then_some(Link::Switch).into_iter().collect(),
            End::Restart => {
                let system = |(entry, name): &(String, String)| Link::System(entry.clone(), name.clone());
                ways.systems.iter().map(system).chain(ways.firmware.then_some(Link::Firmware)).collect()
            }
            End::ShutDown => Vec::new(),
        }
    }

    pub(super) fn leave_size(&self) -> (f32, f32) {
        let rows = match self.shown_leave().map(|leave| &leave.step) {
            Some(Step::Held(holders)) => holders.len(),
            Some(Step::Open) => self.windows.len(),
            _ => 0,
        };
        let list = if rows == 0 { 0.0 } else { rows.min(MOST) as f32 * ROW + rest_height(rows) };
        let links = self.links().len();
        let links = if links == 0 { 0.0 } else { links as f32 * LINK + 18.0 };
        let is_going = self.shown_leave().is_some_and(|leave| leave.step == Step::Going);
        let buttons = if is_going { 0.0 } else { 14.0 + BUTTONS };
        (WIDTH, 2.0 * 24.0 + HEAD + list + buttons + links)
    }

    pub(super) fn name_of_leave(&self) -> String {
        self.shown_leave().map_or(String::new(), |leave| self.say(leave.end.face().2).to_string())
    }

    pub(super) fn show_leave(&mut self, ui: &mut Ui) {
        let Some(leave) = self.shown_leave() else { return };
        let (end, step) = (leave.end, leave.step.clone());
        let area = ui.area();
        self.show_question(ui, area, end, &step);
        let Some(top) = self.show_what_waits(ui, area, &step) else { return };
        let does = match &step {
            Step::Asking(_) => Some(end.face().1),
            Step::Held(_) | Step::Open => Some(Word::DoItAnyway),
            Step::Closing | Step::Going => None,
        };
        let top = top + 14.0;
        if self.show_answers(ui, area, top, &step, does) || self.show_links(ui, area, top + BUTTONS + 10.0) {
            return;
        }
        // Nothing above has the focus, or it would have taken the key.
        if does.is_some() && ui.ctx.input.take_key(Key::Enter) {
            // It only goes on by this key when nobody would miss anything.
            if matches!(step, Step::Asking(_)) { self.go_on(&step) } else { self.stay() }
        }
    }

    /// The head of the dialog: what is asked, and how far it is.
    fn show_question(&self, ui: &mut Ui, area: Rect, end: End, step: &Step) {
        let (icon, _, question) = end.face();
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let sign = self.turn(area, rect(area.min.x, area.min.y + 4.0, 48.0, 48.0));
        ui.painter().fill(sign, 14.0, accent);
        ui.painter().icon(sign.center(), 26.0, icon, accent.contrasting());
        let line = |top: f32, height: f32| {
            self.turn(area, rect(area.min.x + 64.0, area.min.y + top, area.width() - 64.0, height))
        };
        let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
        self.label(ui, line(4.0, 26.0), self.say(question), bold, color);
        let text = match step {
            Step::Asking(Some(until)) => {
                let left = until.saturating_duration_since(Instant::now());
                // The next second.
                let rest = Duration::from_nanos(u64::from(left.subsec_nanos()) + 2_000_000);
                ui.ctx.request_repaint_after(rest);
                self.say(Word::ByItselfIn).replace("{}", &left.as_secs_f32().ceil().to_string())
            }
            Step::Asking(None) => String::new(),
            Step::Closing | Step::Going => self.say(Word::ClosingPrograms).to_string(),
            Step::Held(_) => self.say(Word::HoldsItUp).to_string(),
            Step::Open => self.say(Word::StillOpen).to_string(),
        };
        // The time that is left has its line below.
        let height = if matches!(step, Step::Asking(_)) { 24.0 } else { 36.0 };
        self.write(ui, line(30.0, height), &text, TextStyle::new(13.0).max_lines(2), quiet);
        if let Step::Asking(Some(until)) = step {
            self.show_time_left(ui, rect(area.min.x, area.min.y + 62.0, area.width(), 4.0), *until);
        }
    }

    /// The programs that hold it up, or the windows that are open. Says where the next thing begins, or nothing if
    /// the dialog has ended for one of them.
    fn show_what_waits(&mut self, ui: &mut Ui, area: Rect, step: &Step) -> Option<f32> {
        let mut top = area.min.y + HEAD;
        match step {
            Step::Held(holders) => {
                for holder in holders.iter().take(MOST) {
                    let place = rect(area.min.x, top, area.width(), ROW - 4.0);
                    let app = self.app_with_sound(&holder.name, &holder.name).cloned();
                    let ground = ui.surface.fill();
                    ui.painter().fill(place, 12.0, ground);
                    self.show_line_of(ui, place, app.as_ref(), &holder.name, &holder.reason);
                    top += ROW;
                }
                top += self.show_rest_of(ui, area, top, holders.len());
            }
            Step::Open => {
                let windows: Vec<Window> = self.windows.iter().take(MOST).cloned().collect();
                for window in windows {
                    let place = rect(area.min.x, top, area.width(), ROW - 4.0);
                    let app = self.app_of(&window);
                    let ground = ui.surface.fill();
                    ui.painter().fill(place, 12.0, ground);
                    let r = spot(ui, ("open", window.number), place, false);
                    self.show_line_of(ui, place, Some(&app), &window.title, &app.name);
                    if r.clicked {
                        // It asks something, and nobody could answer below this dialog.
                        self.stay();
                        self.wishes.push(Wish::Activate(window.number));
                        return None;
                    }
                    top += ROW;
                }
                top += self.show_rest_of(ui, area, top, self.windows.len());
            }
            _ => {}
        }
        Some(top)
    }

    /// The buttons: to stay, and what else can be done. Says whether one was pressed.
    fn show_answers(&mut self, ui: &mut Ui, area: Rect, top: f32, step: &Step, does: Option<Word>) -> bool {
        let half = (area.width() - 10.0) / 2.0;
        let button =
            |index: f32| self.turn(area, rect(area.min.x + (half + 10.0) * index, top, half, BUTTONS));
        let style = || TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        // The one that Enter presses stands out.
        let is_question = matches!(step, Step::Asking(_));
        if !matches!(step, Step::Going) {
            let (r, ink) = tile(ui, "stay", button(0.0), does.is_some() && !is_question);
            label(ui, button(0.0).shrink(6.0), self.say(Word::Stay), style(), ink, 0.5);
            if r.clicked {
                self.stay();
                return true;
            }
        }
        if let Some(word) = does {
            let (r, ink) = tile(ui, "do it", button(1.0), is_question);
            label(ui, button(1.0).shrink(6.0), self.say(word), style(), ink, 0.5);
            if r.clicked {
                self.go_on(step);
                return true;
            }
        }
        false
    }

    /// The other ways to go. Says whether one was taken.
    fn show_links(&mut self, ui: &mut Ui, area: Rect, top: f32) -> bool {
        let color = ui.surface.text();
        let links = self.links();
        if !links.is_empty() {
            let separator = ui.surface.separator();
            ui.painter().line(vec2(area.min.x, top), vec2(area.max.x, top), 1.0, separator);
        }
        for (index, link) in links.into_iter().enumerate() {
            let place = rect(area.min.x, top + 6.0 + LINK * index as f32, area.width(), LINK - 2.0);
            let r = spot(ui, ("link", index), place, false);
            let (icon, text) = match &link {
                Link::Firmware => (icons::GEAR, self.say(Word::IntoFirmware).to_string()),
                Link::System(_, name) => {
                    (icons::REFRESH, self.say(Word::IntoSystem).replace("{}", &apart(name)))
                }
                Link::Switch => (icons::USER, self.say(Word::SwitchPerson).to_string()),
            };
            self.line(ui, place, icon, &text, color);
            if r.clicked {
                self.follow_link(link);
                return true;
            }
        }
        false
    }

    /// The button of the dialog.
    fn go_on(&mut self, step: &Step) {
        match step {
            Step::Held(_) => {
                if let Some(leave) = &mut self.leaving.now {
                    leave.anyway = true;
                }
                self.close_all();
            }
            Step::Open => self.end_now(),
            _ => self.close_all(),
        }
    }

    fn follow_link(&mut self, link: Link) {
        let into = match link {
            Link::Firmware => "--firmware-setup".to_string(),
            Link::System(entry, _) => format!("--boot-loader-entry={entry}"),
            Link::Switch => {
                self.stay();
                return self.worker.tell("switch", || {
                    // Nobody else finds it open.
                    if !crate::apps::call(&["plumora-lock"]) {
                        return;
                    }
                    if let Err(error) = seat::switch() {
                        eprintln!("the login does not come: {error}");
                    }
                });
            }
        };
        if let Some(leave) = &mut self.leaving.now {
            leave.into = Some(into);
        }
        self.close_all();
    }

    fn show_time_left(&self, ui: &mut Ui, track: Rect, until: Instant) {
        let left = until.saturating_duration_since(Instant::now()).as_secs_f32();
        let all = (self.style.leave_time as f32).max(1.0);
        let (ground, accent) = (ui.surface.strong_fill(), ui.ctx.theme.accent);
        ui.painter().fill(track, Corners::Capsule, ground);
        // A step for each second: a line that always moves would keep the computer busy.
        let part = (left.ceil() / all).clamp(0.0, 1.0);
        let part = if self.still { part } else { ui.ctx.animate(Id::new("time left"), part, Motion::SMOOTH) };
        let full = self.turn(track, rect(track.min.x, track.min.y, (track.width() * part).max(4.0), 4.0));
        ui.painter().fill(full, Corners::Capsule, accent);
    }

    fn show_line_of(&self, ui: &mut Ui, place: Rect, app: Option<&App>, name: &str, about: &str) {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y + 7.0, 28.0, 28.0));
        match app.filter(|app| app.icon.is_some()) {
            Some(app) => show_icon(ui, sign, app),
            None => show_drawing(ui, sign, "program"),
        }
        let line = |top: f32, height: f32| {
            self.turn(place, rect(place.min.x + 50.0, place.min.y + top, place.width() - 62.0, height))
        };
        let style = TextStyle::new(13.5).max_lines(1);
        if about.is_empty() || about == name {
            return self.write(ui, line(0.0, place.height()), name, style, color);
        }
        self.write(ui, line(3.0, 20.0), name, style, color);
        self.write(ui, line(22.0, 16.0), about, TextStyle::new(11.5).max_lines(1), quiet);
    }

    /// How many more there are. Returns the height of that line.
    fn show_rest_of(&self, ui: &mut Ui, area: Rect, top: f32, count: usize) -> f32 {
        if count > MOST {
            let quiet = ui.surface.secondary();
            let place = rect(area.min.x, top, area.width(), 26.0);
            write(ui, place, &format!("+{}", count - MOST), TextStyle::new(12.5), quiet, 0.5);
        }
        rest_height(count)
    }
}

/// The line that says how many more there are, if there are.
fn rest_height(count: usize) -> f32 {
    if count > MOST { 28.0 } else { 0.0 }
}

/// A name that keeps its own direction, so that `6.12-arch` does not become `arch-6.12` in Arabic.
fn apart(name: &str) -> String {
    format!("\u{2068}{name}\u{2069}")
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::*;
    use alovira::input::Event;

    fn shell(seconds: u32, windows: usize) -> Shell {
        let window =
            |number| Window { number: number as u32 + 1, title: "Letter".into(), ..Default::default() };
        let mut shell = Shell { screen: (1366, 768), still: true, ..Default::default() };
        shell.windows = (0..windows).map(window).collect();
        shell.style.leave_time = seconds;
        shell
    }

    fn step(shell: &Shell) -> Option<Step> {
        shell.leaving.now.as_ref().map(|leave| leave.step.clone())
    }

    fn wait(shell: &mut Shell, until: impl Fn(&Shell) -> bool) {
        for _ in 0..400 {
            shell.hear();
            if until(shell) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("nothing happens: {:?}", step(shell));
    }

    #[test]
    fn the_person_can_stay() {
        let mut shell = shell(30, 1);
        shell.leave(End::LogOut, false);
        assert!(matches!(step(&shell), Some(Step::Asking(Some(_)))));
        shell.follow_leave();
        assert!(shell.is_leaving() && shell.open == Some(View::Leave));
        // As the Escape key does it.
        shell.open = None;
        shell.follow_leave();
        assert!(!shell.is_leaving() && shell.wishes.is_empty());
    }

    #[test]
    fn windows_that_stay_are_named_and_the_last_one_ends_it() {
        let mut shell = shell(0, 2);
        shell.leave(End::LogOut, false);
        assert_eq!((step(&shell), shell.open), (Some(Step::Closing), None));
        wait(&mut shell, |shell| !shell.wishes.is_empty());
        assert!(matches!(shell.wishes[..], [Wish::Close(1), Wish::Close(2)]));
        wait(&mut shell, |shell| step(shell) == Some(Step::Open));
        assert_eq!(shell.open, Some(View::Leave));
        let mut ctx = Context::default();
        frame(&mut shell, &mut ctx, View::Leave, Vec::new());
        // Enter does no harm here.
        frame(&mut shell, &mut ctx, View::Leave, vec![Event::Key(Key::Enter)]);
        frame(&mut shell, &mut ctx, View::Leave, Vec::new());
        assert!(!shell.is_leaving());
    }

    #[test]
    fn what_was_meant_for_an_earlier_end_does_nothing() {
        let mut shell = shell(1, 1);
        shell.leave(End::LogOut, false);
        shell.stay();
        shell.leave(End::LogOut, true);
        std::thread::sleep(Duration::from_millis(1200));
        shell.hear();
        assert_eq!(step(&shell), Some(Step::Asking(None)));
    }

    #[test]
    fn the_dialog_is_as_high_as_what_it_shows() {
        let mut shell = shell(30, 9);
        shell.leave(End::Restart, false);
        let plain = shell.leave_size().1;
        let system = ("auto-windows".to_string(), "Windows".to_string());
        shell.leaving.ways = Ways { firmware: true, systems: vec![system], others: true };
        assert_eq!(shell.leave_size().1, plain + 2.0 * LINK + 18.0);
        let holder = |index| Holder { name: format!("Program {index}"), reason: "Because".repeat(40) };
        shell.step(Step::Held((0..9).map(holder).collect()));
        assert_eq!(shell.leave_size().1, plain + MOST as f32 * ROW + 28.0);
        for language in [0, 1, 2] {
            shell.language = Language::new(language);
            frame(&mut shell, &mut Context::default(), View::Leave, Vec::new());
        }
    }

    #[test]
    fn the_commands_are_whole_words() {
        let words = |end: End, into, anyway| end.command(into, anyway).join(" ");
        assert_eq!(words(End::LogOut, Some("--x"), true), "plumora-leave labwc --exit");
        assert_eq!(words(End::ShutDown, None, true), "plumora-leave systemctl poweroff --ignore-inhibitors");
        assert_eq!(
            words(End::Restart, Some("--firmware-setup"), false),
            "plumora-leave systemctl reboot --firmware-setup"
        );
    }

    #[test]
    fn the_dialog_becomes_smaller_with_every_window_that_closes() {
        let mut shell = shell(0, 3);
        shell.leave(End::LogOut, false);
        wait(&mut shell, |shell| step(shell) == Some(Step::Open));
        let before = shell.leave_size();
        shell.leaving.resized = false;
        shell.windows.pop();
        shell.go_when_all_is_closed();
        assert!(shell.leaving.resized && shell.leave_size() != before);
    }
}
