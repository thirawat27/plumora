//! The page of what starts with a session.

use super::*;
use crate::system::startup::{Entry, LONGEST, add_command, add_program, entries};

/// The seconds on the slider for one that comes later.
const WAITS: [u32; 9] = [0, 5, 10, 20, 30, 60, 120, 300, LONGEST];

/// A row of something with a picture: what it is, what there is to say about it, whether it is on, and what
/// a click on it and on its switch does, if it has one.
pub(super) struct Thing {
    pub name: String,
    pub detail: String,
    pub icon: Option<PathBuf>,
    pub is_on: bool,
    pub open: Act,
    pub turn: Option<Act>,
}

impl Shell {
    pub(super) fn read_startup(&mut self) {
        let language = self.language.clone();
        let ask = move || entries(language.keys());
        self.worker.ask("startup", ask, Self::take_startup);
    }

    fn take_startup(&mut self, entries: Vec<Entry>) {
        // The hand is on a slider, and what it says is newer. When it rests they are read again.
        if !self.settings.waiting.iter().any(|act| matches!(act, Act::StartsLater(_))) {
            self.settings.startup = entries;
        }
    }

    /// Changes something about them away from the thread that draws, and then reads them all again.
    fn after_startup(&mut self, work: impl FnOnce() -> std::io::Result<()> + Send + 'static) {
        self.worker.change("startup", work, |_, done| {
            if let Err(error) = done {
                eprintln!("autostart: {error}");
            }
        });
        self.read_startup();
    }

    pub(super) fn startup_page(&self, card: pages::Add) {
        let mut all: Vec<(bool, Row)> = Vec::new();
        for (index, entry) in self.settings.startup.iter().enumerate() {
            let detail = match entry {
                Entry { is_there: false, .. } => self.name(Word::NoCommand),
                Entry { is_done: true, .. } => self.name(Word::AlreadyDone),
                Entry { delay: 1.., is_on: true, .. } => {
                    format!("{}: {}", self.say(Word::StartLater), self.wait(entry.delay))
                }
                _ => String::new(),
            };
            let (open, turn) = (Act::Startup(index), (!entry.is_done).then_some(Act::StartsIt(index)));
            let (name, icon, is_on) = (entry.app.name.clone(), entry.app.icon.clone(), entry.is_on);
            all.push((entry.is_own, Row::Thing(Thing { name, detail, icon, is_on, open, turn })));
        }
        let (mut own, system): (Vec<_>, Vec<_>) = all.into_iter().partition(|(is_own, _)| *is_own);
        own.push((true, Row::Button(icons::PLUS, Word::OpenApp, Act::StartProgram)));
        own.push((true, Row::Button(icons::PLUS, Word::RunCommand, Act::StartCommand)));
        let rows = |all: Vec<(bool, Row)>| all.into_iter().map(|(_, row)| row).collect::<Vec<_>>();
        card(rows(own), Some(Word::StartupNote));
        if !system.is_empty() {
            card(vec![Row::Heading(Word::OfTheSystem)], None);
            card(rows(system), None);
        }
    }

    fn wait(&self, seconds: u32) -> String {
        self.say(Word::InSeconds).replace("{}", &seconds.to_string())
    }

    /// What there is about one of them.
    pub(super) fn cards_of_startup(&self, index: usize) -> Vec<Card> {
        let Some(entry) = self.settings.startup.get(index) else { return Vec::new() };
        let card = |rows, note| Card { rows, note };
        let place = WAITS.iter().position(|wait| *wait >= entry.delay).unwrap_or(WAITS.len() - 1);
        let place = place as f32 / (WAITS.len() - 1) as f32;
        let mut rows = Vec::new();
        if !entry.is_done {
            rows.push(Row::Switch(Word::AtLogin, entry.is_on, Act::StartsIt(index)));
        }
        if entry.is_on {
            let wait = self.wait(entry.delay);
            rows.push(Row::Slide(Word::StartLater, place, wait, Act::StartsLater(index)));
        }
        let note = entry.is_done.then_some(Word::AlreadyDone);
        let mut cards = vec![card(rows, note)];
        let mut rows = vec![Row::Fact(self.name(Word::AppCommand), entry.command())];
        if entry.is_there {
            rows.push(Row::Button(icons::PLAY, Word::StartNow, Act::StartNow(index)));
        }
        if entry.is_own {
            rows.push(Row::Button(icons::TRASH, Word::Remove, Act::ForgetStart(index)));
        }
        cards.push(card(rows, None));
        cards
    }

    /// Does what a row about these is for. Returns whether it was one.
    pub(super) fn act_on_startup(&mut self, act: Act, index: usize) -> bool {
        match act {
            Act::Startup(_) | Act::StartProgram | Act::StartCommand if self.settings.list != Some(act) => {
                self.settings.list = Some(act);
            }
            Act::StartsIt(place) => {
                let Some(entry) = self.settings.startup.get_mut(place) else { return true };
                entry.is_on = !entry.is_on;
                self.write_startup(place);
            }
            Act::StartNow(place) => {
                if let Some(entry) = self.settings.startup.get(place) {
                    entry.app.start();
                }
            }
            Act::ForgetStart(place) => {
                if place < self.settings.startup.len() {
                    let entry = self.settings.startup.remove(place);
                    self.after_startup(move || entry.forget());
                }
                self.settings.list = None;
            }
            Act::StartProgram => {
                if let Some(id) = self.apps.get(index).map(|app| app.id.clone()) {
                    self.after_startup(move || add_program(&id));
                }
                self.settings.list = None;
            }
            Act::StartCommand => {
                if let Some(command) = self.typed_command() {
                    self.after_startup(move || add_command(&command));
                    self.settings.list = None;
                }
            }
            _ => return false,
        }
        true
    }

    /// The hand is on the slider.
    pub(super) fn start_later(&mut self, index: usize, place: f32) {
        let wait = WAITS[((place * (WAITS.len() - 1) as f32).round() as usize).min(WAITS.len() - 1)];
        let Some(entry) = self.settings.startup.get_mut(index) else { return };
        if std::mem::replace(&mut entry.delay, wait) != wait {
            self.later(Act::StartsLater(index));
        }
    }

    pub(super) fn write_startup(&mut self, index: usize) {
        let Some(mut entry) = self.settings.startup.get(index).cloned() else { return };
        self.after_startup(move || entry.change(entry.is_on, entry.delay));
    }

    pub(super) fn show_starter(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), thing: &Thing) {
        let wide = if thing.turn.is_some() { 72.0 } else { 0.0 };
        let rest = self.turn(row, rect(row.min.x, row.min.y, row.width() - wide, row.height()));
        let r = spot(ui, ("thing", number), rest, false);
        let sign = self.sign_of(row);
        match thing.icon.as_deref().and_then(|path| picture(ui, path)) {
            Some(icon) => ui.painter().image(sign, 0.0, icon),
            None => show_drawing(ui, sign, "program"),
        }
        let ink = if thing.is_on { ui.surface.text() } else { ui.surface.secondary() };
        let text = |top: f32, height: f32| {
            self.turn(row, rect(row.min.x + 58.0, row.min.y + top, row.width() - 90.0 - wide, height))
        };
        let style = TextStyle::new(13.5).max_lines(1);
        if thing.detail.is_empty() {
            self.label(ui, text(0.0, row.height()), &thing.name, style, ink);
        } else {
            self.label(ui, text(7.0, 20.0), &thing.name, style, ink);
            let quiet = ui.surface.secondary();
            self.label(ui, text(27.0, 18.0), &thing.detail, TextStyle::new(12.0).max_lines(1), quiet);
        }
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        let arrow = self.turn(row, rect(row.max.x - 26.0 - wide, row.min.y, 20.0, row.height())).center();
        let color = ui.surface.secondary();
        ui.painter().icon(arrow, 16.0, way, color);
        if r.clicked {
            self.act(thing.open, 0);
        }
        let Some(turn) = thing.turn else { return };
        let switch = self.turn(row, rect(row.max.x - 70.0, row.min.y, 70.0, row.height()));
        let turned = spot(ui, ("turn thing", number), switch, false);
        told::tell(ui, (turned.id, switch), Role::Switch, &thing.name, |node| node.toggled(thing.is_on));
        let place = self.turn(switch, rect(switch.max.x - 58.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, turned.id, place, thing.is_on);
        if turned.clicked {
            self.act(turn, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::frame;
    use super::*;

    #[test]
    fn every_wait_has_a_place() {
        assert!(WAITS.windows(2).all(|two| two[0] < two[1]));
        let mut shell = Shell::default();
        shell.start_later(3, 0.5);
        assert!(shell.settings.startup.is_empty());
    }

    #[test]
    fn what_is_typed_first_is_searched() {
        let mut shell = Shell { open: Some(View::Settings), screen: (1366, 768), ..Default::default() };
        let mut ctx = Context::default();
        frame(&mut shell, &mut ctx, View::Settings, Vec::new());
        frame(&mut shell, &mut ctx, View::Settings, vec![alovira::input::Event::Text("clock".to_string())]);
        assert_eq!(shell.settings.search, "clock");
        // And so it is when the window opens again.
        shell.end_settings();
        ctx.set_focus(None);
        frame(&mut shell, &mut ctx, View::Settings, Vec::new());
        frame(&mut shell, &mut ctx, View::Settings, vec![alovira::input::Event::Text("a".to_string())]);
        assert_eq!(shell.settings.search, "a");
        // Also while the last ones are still on their way out.
        shell.open = None;
        shell.toggle(View::Settings);
        assert!(shell.settings.search.is_empty());
    }

    #[test]
    fn the_page_is_drawn_without_anything() {
        for index in 0..LANGUAGES.len() {
            let mut shell = Shell {
                language: Language::new(index),
                open: Some(View::Settings),
                screen: (1024, 768),
                ..Default::default()
            };
            shell.settings.page = Page::Startup;
            shell.settings.read = Some(Page::Startup);
            let mut ctx = Context::default();
            for list in [None, Some(Act::StartCommand), Some(Act::Startup(4)), Some(Act::StartProgram)] {
                shell.settings.list = list;
                frame(&mut shell, &mut ctx, View::Settings, Vec::new());
            }
        }
    }
}
