//! A line for a command, with what was run before and what completes it.

use super::*;
use crate::commands::{self, Line, Ways};
use crate::system::programs;
use alovira::input::{Event, Key};

pub(super) const SIZE: (f32, f32) = (560.0, 372.0);
const HEAD: f32 = 34.0;
const LINE_HIGH: f32 = 34.0;
const FOOT: f32 = 34.0;
/// So many lines from before are offered beside what completes the last word.
const BEFORE: usize = 4;

/// What the Tab key is here. That one itself always goes on to the next button, and never comes to a view.
pub const COMPLETE: Key = Key::PageDown;

#[derive(Default)]
pub(super) struct Runner {
    text: String,
    history: Vec<String>,
    ways: Ways,
    /// The line of the list that stands in the field, and what was typed before the arrows went there.
    marked: Option<usize>,
    typed: String,
    /// Whether the Tab key was pressed before it was known what completes the word.
    completes: bool,
    /// Whether the caret goes behind a text that nobody has typed.
    is_new: bool,
    /// The program that is not there.
    missing: String,
    field: Option<Id>,
}

/// One line of the list: from before, or what the last word can become.
#[derive(Clone, Debug, PartialEq)]
enum Offer {
    Before(String),
    Way(String),
}

impl Runner {
    /// What was run before and begins like this, and then what completes the last word.
    fn offers(&self) -> Vec<Offer> {
        let typed = self.typed.trim_start();
        let most = if typed.is_empty() || self.ways.words.is_empty() { usize::MAX } else { BEFORE };
        let before = self.history.iter().filter(|line| line.starts_with(typed) && line.as_str() != typed);
        let ways = self.ways.words.iter().filter(|word| self.with(word) != self.typed);
        before.take(most).cloned().map(Offer::Before).chain(ways.cloned().map(Offer::Way)).collect()
    }

    /// The line with this in the place of its last word.
    fn with(&self, word: &str) -> String {
        let start = self.ways.start.min(self.typed.len());
        format!("{}{word}", self.typed.get(..start).unwrap_or_default())
    }

    fn line_of(&self, offer: &Offer) -> String {
        match offer {
            Offer::Before(line) => line.clone(),
            Offer::Way(word) => self.with(word),
        }
    }

    fn put(&mut self, line: String) {
        (self.text, self.is_new) = (line, true);
        self.missing.clear();
    }

    /// Goes on with the word as far as it is clear, and then through all that it can be. Whether the line is
    /// another one now, for which there are other ways.
    fn complete(&mut self) -> bool {
        let common = self.with(commands::common(&self.ways.words));
        if self.marked.is_none() && common.len() > self.typed.len() {
            // A word that is whole is followed by the next one. In a folder there is more.
            let is_whole = self.ways.words.len() == 1 && !common.ends_with('/');
            self.put(if is_whole { format!("{common} ") } else { common });
            return true;
        }
        if self.ways.words.len() > 1 {
            let offers = self.offers();
            let first = offers.iter().position(|offer| matches!(offer, Offer::Way(_))).unwrap_or(0);
            let next = self.marked.map_or(first, |marked| marked + 1);
            self.mark(if next < offers.len() { next } else { first }, &offers);
        }
        false
    }

    fn mark(&mut self, index: usize, offers: &[Offer]) {
        if let Some(offer) = offers.get(index) {
            self.marked = Some(index);
            self.put(self.line_of(offer));
        }
    }

    /// The arrows go through the list. Above the first one is what was typed.
    fn step(&mut self, is_down: bool) {
        let offers = self.offers();
        let next = match (self.marked, is_down) {
            (None, true) => Some(0),
            (Some(marked), true) => Some((marked + 1).min(offers.len().saturating_sub(1))),
            (marked, false) => marked.and_then(|marked| marked.checked_sub(1)),
        };
        match next {
            Some(next) => self.mark(next, &offers),
            None => {
                self.marked = None;
                self.put(self.typed.clone());
            }
        }
    }
}

impl Shell {
    pub(super) fn begin_run(&mut self) {
        self.runner = Runner::default();
        self.worker.ask("history", commands::history, |shell, history| shell.runner.history = history);
        self.read_commands();
    }

    /// Looks for what completes the last word. Folders can take long.
    pub(super) fn know_ways(&mut self) {
        if self.open != Some(View::Run) {
            return;
        }
        let (typed, programs) = (self.runner.typed.clone(), self.menu.commands.clone());
        // The names are many, and the other thread needs only those that begin alike.
        let start: String = typed.trim_start().chars().take(1).collect();
        let programs: Vec<String> =
            programs.iter().filter(|name| !start.is_empty() && name.starts_with(&start)).cloned().collect();
        self.worker.ask(
            "ways",
            move || commands::ways(&typed, &programs),
            |shell, ways| {
                let runner = &mut shell.runner;
                (runner.ways, runner.marked) = (ways, None);
                if std::mem::take(&mut runner.completes) && runner.complete() {
                    shell.type_line();
                }
            },
        );
    }

    /// The line was typed, and is not one of the list.
    fn type_line(&mut self) {
        let runner = &mut self.runner;
        (runner.typed, runner.marked) = (runner.text.clone(), None);
        runner.missing.clear();
        self.know_ways();
    }

    pub(super) fn show_run(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let title = rect(area.min.x + 4.0, area.min.y, area.width() - 8.0, HEAD - 8.0);
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, self.say(Word::RunCommand), bold, color);

        let field = rect(area.min.x, area.min.y + HEAD, area.width(), ui.ctx.theme.control_height + 26.0);
        let entered = take_enter(ui, self.runner.field);
        let in_terminal = ui.ctx.input.modifiers.ctrl;
        let field = ui.at(Id::new("line"), field, |ui| self.run_field(ui)).inner;
        if entered {
            self.run_line(self.runner.text.clone(), in_terminal);
        }

        let top = field.rect.max.y + 10.0;
        let list = Rect::from_min_max(vec2(area.min.x, top), vec2(area.max.x, area.max.y - FOOT - 6.0));
        let offers = self.runner.offers();
        let is_empty = offers.is_empty() && self.runner.text.is_empty() && self.runner.history.is_empty();
        if is_empty {
            let middle = list.center();
            ui.painter().icon(middle - vec2(0.0, 18.0), 44.0, icons::TERMINAL, quiet.fade(0.5));
            let note = Rect::from_center_size(middle + vec2(0.0, 30.0), vec2(list.width() - 60.0, 36.0));
            write(ui, note, self.say(Word::RunNote), TextStyle::new(12.5).max_lines(2), quiet, 0.5);
        }
        let mut chosen = None;
        let has_moved = std::mem::take(&mut self.runner.is_new);
        ui.at(Id::new("lines"), list, |ui| {
            ui.spacing = 0.0;
            let scroll = Scroll::vertical().height(list.height()).fade(FADE, FADE);
            match self.runner.marked {
                Some(index) if has_moved => {
                    roll_to(ui, &scroll, list, LINE_HIGH * index as f32, LINE_HIGH);
                }
                Some(_) => {}
                None => roll_to(ui, &scroll, list, 0.0, LINE_HIGH),
            }
            let mut top = list.min.y;
            scroll.show_rows(ui, LINE_HIGH, offers.len(), |ui, rows| {
                let all = ui.allocate(vec2(ui.available_width(), LINE_HIGH * rows.len() as f32));
                top = all.min.y - LINE_HIGH * rows.start as f32;
                for (row, index) in rows.enumerate() {
                    let top = all.min.y + LINE_HIGH * row as f32;
                    let place = rect(all.min.x, top, all.width() - 12.0, LINE_HIGH - 2.0);
                    let r = spot(ui, ("line", index), place, false);
                    if self.runner.marked == Some(index) {
                        told::is_at(ui, r.id);
                        let tint = self.tint();
                        ui.painter().fill(place, 10.0, tint);
                    }
                    let (icon, text) = match &offers[index] {
                        Offer::Before(line) => (icons::HISTORY, line.as_str()),
                        Offer::Way(word) if word.ends_with('/') => (icons::FOLDER, word.as_str()),
                        Offer::Way(word) if word.contains('/') => (icons::DOCUMENT, word.as_str()),
                        Offer::Way(word) => (icons::TERMINAL, word.as_str()),
                    };
                    self.line(ui, place, icon, text, color);
                    named(ui, &r, text);
                    if r.clicked {
                        chosen = Some(index);
                    }
                }
            });
            show_rest(ui, list, top, LINE_HIGH * offers.len() as f32);
        });
        if let Some(index) = chosen {
            self.runner.mark(index, &offers);
            self.type_line();
            ui.ctx.set_focus(self.runner.field);
        }

        let foot = rect(area.min.x, area.max.y - FOOT + 2.0, area.width(), FOOT - 2.0);
        let mut left = foot.width();
        if !self.runner.history.is_empty() {
            let (is_asked, wide) = self.clear_button(ui, foot, 220.0);
            if is_asked {
                self.runner.history.clear();
                self.worker.forget("history");
                self.worker.change("keep history", || commands::keep_history(&[]), |_, ()| {});
            }
            left -= wide + 8.0;
        }
        if is_empty {
            return;
        }
        let note = self.turn(foot, rect(foot.min.x + 4.0, foot.min.y, left - 4.0, foot.height()));
        self.label(ui, note, self.say(Word::RunNote), TextStyle::new(12.0).max_lines(2), quiet);
    }

    /// The button at the end of a line that clears a list. Its text has so much room. Says whether it was pressed,
    /// and how wide it is.
    pub(super) fn clear_button(&self, ui: &mut Ui, foot: Rect, room: f32) -> (bool, f32) {
        let quiet = ui.surface.secondary();
        let word = self.say(Word::ClearList);
        let style = TextStyle::new(12.5).max_lines(1);
        let wide = width_of(ui, word, &style, room) + 48.0;
        let place = self.turn(foot, rect(foot.max.x - wide, foot.min.y, wide, foot.height()));
        let r = spot(ui, "forget", place, false);
        let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y, 18.0, place.height()));
        ui.painter().icon(sign.center(), 16.0, icons::TRASH, quiet);
        let text = self.turn(place, rect(place.min.x + 36.0, place.min.y, wide - 42.0, place.height()));
        self.write(ui, text, word, style, quiet);
        named(ui, &r, word);
        (r.clicked, wide)
    }

    fn run_field(&mut self, ui: &mut Ui) -> Response {
        let name = self.say(Word::RunCommand);
        let id = ui.id().with(("field", name));
        keep_typing(ui, self.runner.field, id);
        if ui.ctx.focus() == Some(id) || self.runner.field.is_none() {
            for (key, is_down) in [(Key::Up, false), (Key::Down, true)] {
                while ui.ctx.input.take_key(key) {
                    self.runner.step(is_down);
                }
            }
        }
        if ui.ctx.input.take_key(COMPLETE) {
            self.complete_line();
        }
        if self.runner.is_new {
            let time = ui.ctx.time();
            ui.ctx.input.apply(&Event::Key(Key::End), time);
        }
        let missing = match self.runner.missing.as_str() {
            "" => String::new(),
            name => self.say(Word::NoProgram).replace("{}", name),
        };
        let width = ui.available_width();
        let glass = std::mem::replace(&mut ui.surface.glass, true);
        let field = TextField::new("", &mut self.runner.text).name(name).icon(icons::TERMINAL);
        let field = ui.add(field.width(width).max_length(2000).error(missing));
        ui.surface.glass = glass;
        self.runner.field = Some(field.id);
        if field.changed {
            self.type_line();
        }
        field
    }

    /// Whether the Tab key has something to complete, or goes on to the buttons.
    pub fn completes_line(&self) -> bool {
        self.open == Some(View::Run) && !self.runner.text.trim().is_empty()
    }

    fn complete_line(&mut self) {
        let runner = &mut self.runner;
        if self.worker.is_busy("ways") || runner.typed != runner.text && runner.marked.is_none() {
            runner.completes = true;
        } else if runner.complete() {
            self.type_line();
        }
    }

    /// Runs a line that was typed, or opens what it names. It stays where it is if there is no such program.
    pub(super) fn run_line(&mut self, line: String, in_terminal: bool) {
        let read = line.clone();
        self.worker.ask(
            "run",
            move || commands::read(&read),
            move |shell, read| {
                let words = match read {
                    Line::Nothing => return,
                    Line::Missing(name) => {
                        if shell.open != Some(View::Run) {
                            shell.toggle(View::Run);
                            shell.runner.put(line.clone());
                            shell.type_line();
                        }
                        shell.runner.missing = name;
                        return;
                    }
                    Line::Open(address) => ["gio", "open", &address].map(str::to_string).to_vec(),
                    // The window stays, so that the answer can be read.
                    Line::Program(words) if in_terminal => programs::in_open_terminal(&words),
                    Line::Program(words) => words,
                };
                apps::start(&words);
                if matches!(shell.open, Some(View::Run | View::Start)) {
                    shell.open = None;
                }
                // Each of them counts, also when two come at once.
                let keep = move || {
                    let mut history = commands::history();
                    commands::remember(&mut history, &line);
                    commands::keep_history(&history);
                };
                shell.worker.change("keep history", keep, |_, ()| {});
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner(typed: &str, start: usize, words: &[&str], history: &[&str]) -> Runner {
        let list = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        Runner {
            text: typed.to_string(),
            typed: typed.to_string(),
            ways: Ways { start, words: list(words) },
            history: list(history),
            ..Default::default()
        }
    }

    #[test]
    fn the_tab_key_goes_on_as_far_as_it_is_clear() {
        let mut one = runner("fire", 0, &["firefox"], &[]);
        assert!(one.complete());
        assert_eq!(one.text, "firefox ");
        let mut folder = runner("ls ~/Mu", 3, &["~/Music/"], &[]);
        assert!(folder.complete());
        assert_eq!(folder.text, "ls ~/Music/");

        let mut many = runner("m", 0, &["mpv", "mv"], &["mv a"]);
        // Nothing more is clear, so that it goes through all of them and begins again.
        let texts: Vec<String> = (0..3)
            .map(|_| {
                assert!(!many.complete());
                many.text.clone()
            })
            .collect();
        assert_eq!(texts, ["mpv", "mv", "mpv"]);
        assert!(!runner("no", 0, &[], &[]).complete());
    }

    #[test]
    fn the_arrows_bring_back_what_was_run() {
        let mut runner = runner("", 0, &[], &["foot", "ls -l"]);
        let mut step = |is_down: bool| {
            runner.step(is_down);
            runner.text.clone()
        };
        assert_eq!(
            [true, true, true, false, false, false].map(&mut step),
            ["foot", "ls -l", "ls -l", "foot", "", ""]
        );
        runner.history.clear();
        runner.step(true);
        assert_eq!(runner.text, "");
    }

    #[test]
    fn a_line_from_before_must_begin_alike() {
        let runner = runner("ls", 0, &["ls", "lsblk"], &["foot", "ls -l", "ls"]);
        assert_eq!(runner.offers(), [Offer::Before("ls -l".into()), Offer::Way("lsblk".into())]);
    }

    #[test]
    fn a_program_that_is_not_there_is_named() {
        let mut shell = Shell { open: Some(View::Run), ..Default::default() };
        let wait = |shell: &mut Shell| {
            while shell.worker.is_busy("run") {
                std::thread::sleep(Duration::from_millis(5));
            }
            shell.hear();
        };
        shell.run_line("undora-no-such-program -x".to_string(), false);
        wait(&mut shell);
        assert_eq!((shell.runner.missing.as_str(), shell.open), ("undora-no-such-program", Some(View::Run)));
        shell.run_line(" ".to_string(), false);
        wait(&mut shell);
        assert_eq!(shell.open, Some(View::Run));
    }

    #[test]
    fn what_the_arrows_have_marked_is_heard() {
        let mut shell = told::tests::desktop();
        (shell.open, shell.runner) = (Some(View::Run), runner("m", 0, &["mpv", "mv"], &["mv a"]));
        told::tests::go_through(&mut shell, View::Run);
        shell.runner.step(true);
        let parts = told::tests::go_through(&mut shell, View::Run);
        assert!(parts.iter().any(|part| part.is_at && part.node.name == "mv a"), "{parts:?}");
    }

    #[test]
    fn enter_and_space_press_what_the_tab_key_has_reached() {
        use crate::shell::tests::frame;
        for keys in [vec![Event::Key(Key::Enter)], vec![Event::Key(Key::Space), Event::Text(" ".into())]] {
            let mut shell = Shell { open: Some(View::Run), ..Default::default() };
            shell.runner = runner("m", 0, &[], &["mv a"]);
            let mut ctx = Context::default();
            frame(&mut shell, &mut ctx, View::Run, Vec::new());
            // From the field to the first line of the list.
            frame(&mut shell, &mut ctx, View::Run, vec![Event::Key(Key::Tab)]);
            frame(&mut shell, &mut ctx, View::Run, keys);
            assert_eq!((shell.runner.text.as_str(), shell.worker.is_busy("run")), ("mv a", false));
        }
    }
}
