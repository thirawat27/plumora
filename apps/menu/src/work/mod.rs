//! Sets of work: the panel on which somebody chooses one, and what happens until all of it is there. The windows that
//! do not belong to it are asked to close, as at leaving, and nothing is ever closed against a question.

mod place;
mod view;

use std::time::Instant;

use alovira::Ui;
use alovira::input::Key;
use plumora_base::complain;
use plumora_look::link::{Act, WorkAct};
use plumora_look::settings::{PROGRAM_SETS, ProgramSet, QUIET, WALLPAPER, Work};
use plumora_look::surface::{Keys, Layer, Look, ScreenId, Window, WindowId, Wish};
use plumora_look::{Desktop, Field, edged, rise};

use self::place::Placing;
use crate::leave::{Does, MOMENT, question, stay};
use crate::leave_view::{CORNERS, Sheet};
use crate::leaving::{area, go, over_all};
use crate::sets::{begin, put};
use crate::used::Used;
use crate::veil::Veil;

pub const NAME: &str = "plumora-work";
/// Of the name of a set.
const LETTERS: usize = 40;

#[derive(Default)]
pub struct Works {
    open: Option<Open>,
    /// The programs of the last one that are still starting.
    placing: Option<Placing>,
    closed: Option<Instant>,
}

struct Open {
    screen: Option<ScreenId>,
    stage: Stage,
    marked: usize,
    /// Of the edged, as it was drawn the last time.
    high: f32,
    veil: Veil,
}

enum Stage {
    Choose,
    /// Somebody writes under which name everything is kept.
    Names(Field),
    /// These windows were asked to close at that time.
    Closes(ProgramSet, Vec<WindowId>, Instant),
}

/// What a key wants, as in `super+f1 = ask sets Work`.
pub fn asked(what: &str) -> Option<WorkAct> {
    match what.strip_prefix("sets")? {
        "" => Some(WorkAct::Choose),
        name => name.strip_prefix(' ').map(|name| WorkAct::Switch(name.trim().into())),
    }
}

/// The windows that do not belong to it.
fn others(set: &ProgramSet, desktop: &Desktop) -> Vec<Window> {
    let called = set.programs.iter().filter_map(|id| desktop.programs.called(id));
    let own: Vec<&str> = called.map(|program| program.id.as_str()).collect();
    let is_own = |window: &&Window| {
        desktop.programs.of_window(&window.program).is_some_and(|program| own.contains(&program.id.as_str()))
    };
    desktop.windows.iter().filter(|window| !is_own(window)).cloned().collect()
}

impl Works {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Also when nothing of it is on the screen.
    pub fn is_busy(&self) -> bool {
        self.is_open() || self.placing.as_ref().is_some_and(|placing| !placing.is_over(Instant::now()))
    }

    pub fn close(&mut self) {
        self.closed = self.open.take().map(|_| Instant::now()).or(self.closed);
    }

    pub fn closed(&self) -> Option<Instant> {
        self.closed.max(self.placing.as_ref().map(Placing::until))
    }

    pub fn act(&mut self, does: WorkAct, desktop: &mut Desktop) {
        match does {
            WorkAct::Choose => self.show(Stage::Choose, desktop),
            WorkAct::Switch(name) => self.switch(&name, desktop),
            WorkAct::Save(name) => save(&name, desktop),
        }
    }

    fn show(&mut self, stage: Stage, desktop: &Desktop) {
        let screen = desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id);
        let screen = self.open.as_ref().and_then(|open| open.screen).or(screen);
        self.open = Some(Open { screen, stage, marked: 0, high: 0.0, veil: Veil::default() });
    }

    fn switch(&mut self, name: &str, desktop: &mut Desktop) {
        let sets = desktop.settings.get(&PROGRAM_SETS);
        let Some(set) = sets.into_iter().find(|set| set.name == name) else {
            complain!("plumora-menu: there is no set {name}");
            return self.show(Stage::Choose, desktop);
        };
        if set.work.is_none() {
            crate::sets::open_set(name, desktop, &mut Used::of_session());
            return self.close();
        }
        let others: Vec<WindowId> = others(&set, desktop).iter().map(|window| window.id).collect();
        if others.is_empty() {
            return self.begin(&set, desktop);
        }
        others.iter().for_each(|window| desktop.wish(*window, Wish::Close));
        self.show(Stage::Closes(set, others, Instant::now()), desktop);
    }

    /// Nothing is in its way any more.
    fn begin(&mut self, set: &ProgramSet, desktop: &mut Desktop) {
        let work = set.work.clone().unwrap_or_default();
        let mut words = Vec::new();
        if let Some(paper) = work.wallpaper.filter(|paper| *paper != desktop.settings.get(&WALLPAPER)) {
            words.push((WALLPAPER.name, paper));
        }
        if let Some(quiet) = work.quiet.filter(|quiet| *quiet != desktop.settings.get(&QUIET)) {
            words.push((QUIET.name, quiet.to_string()));
        }
        for (name, word) in words {
            if !desktop.act(Act::Set { name: name.into(), word }) {
                complain!("plumora-menu: nothing can be changed without plumora-daemon");
            }
        }
        let here = crate::sets::programs_of(&desktop.windows, desktop);
        let started = begin(set, &here, desktop, &mut Used::of_session());
        let spaces = set.programs.iter().zip(work.spaces).filter(|(_, space)| *space > 0);
        let spaces = spaces.filter_map(|(id, space)| Some((desktop.programs.called(id)?.id.clone(), space))).collect();
        let screen = self.open.as_ref().and_then(|open| open.screen);
        let mut placing = Placing::new(spaces, started, screen, desktop);
        placing.go_on(desktop);
        self.placing = Some(placing);
        self.close();
    }

    pub fn see_windows(&mut self, desktop: &mut Desktop) {
        if let Some(placing) = &mut self.placing {
            placing.go_on(desktop);
            if placing.is_over(Instant::now()) {
                // The time until this program rests counts from here.
                self.closed = self.closed.max(Some(Instant::now()));
                self.placing = None;
            }
        }
    }

    pub fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        self.open.as_ref().map(|open| over_all(NAME, open.screen, desktop)).unwrap_or_default()
    }

    pub fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if let Some(open) = &mut self.open {
            open.veil.draw(ui, layer.screen, desktop);
        }
        rise(ui, |ui| self.draw_panel(layer, ui, desktop))
    }

    fn draw_panel(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        let Some(open) = &mut self.open else { return Look::default() };
        let now = Instant::now();
        let is_choosing = matches!(open.stage, Stage::Choose);
        if layer.keys == Keys::Never {
            if ui.ctx.input.pressed && is_choosing {
                self.close();
            }
            return Look::default();
        }
        if let Stage::Closes(set, _, since) = &open.stage {
            if others(set, desktop).is_empty() {
                let set = set.clone();
                self.begin(&set, desktop);
                ui.ctx.request_repaint();
                return Look::default();
            }
            if let Some(rest) = (*since + MOMENT).checked_duration_since(now) {
                ui.ctx.request_repaint_after(rest);
            }
        }
        let place = view::place(all, open.high);
        let input = &ui.ctx.input;
        let is_outside = input.pressed && input.pointer.is_some_and(|pointer| !place.contains(pointer));
        let does = open.draw(ui, place, all.height(), desktop);
        let does = does.or((is_outside && is_choosing).then_some(Wanted::Close));
        if let Some(does) = does {
            self.does(does, desktop);
            ui.ctx.request_repaint();
        }
        Look { input: None, blurred: area(place).rounded(CORNERS as i32) }
    }

    fn does(&mut self, does: Wanted, desktop: &mut Desktop) {
        match does {
            Wanted::Close => self.close(),
            Wanted::Switch(name) => self.switch(&name, desktop),
            Wanted::Name => self.show(Stage::Names(Field::new(None, LETTERS)), desktop),
            Wanted::Save(name) => {
                save(&name, desktop);
                self.close();
            }
            Wanted::Window(window) => {
                let asked = match self.open.as_ref().map(|open| &open.stage) {
                    Some(Stage::Closes(_, asked, _)) => asked.as_slice(),
                    _ => &[],
                };
                desktop.wish(question(asked, window, &desktop.windows), Wish::Use);
                self.close();
            }
            Wanted::Anyway => {
                if let Some(Stage::Closes(set, ..)) = self.open.as_ref().map(|open| &open.stage) {
                    let set = set.clone();
                    self.begin(&set, desktop);
                }
            }
        }
    }
}

/// What somebody has chosen on the panel.
enum Wanted {
    Close,
    Switch(String),
    Name,
    Save(String),
    Window(WindowId),
    /// The windows that are still there stay open beside it.
    Anyway,
}

impl Open {
    fn draw(&mut self, ui: &mut Ui, place: alovira::Rect, screen: f32, desktop: &Desktop) -> Option<Wanted> {
        let is_mirrored = desktop.words.is_from_right();
        let sets = desktop.settings.get(&PROGRAM_SETS);
        let windows = match &self.stage {
            Stage::Closes(set, ..) => others(set, desktop),
            _ => Vec::new(),
        };
        let stay = match &self.stage {
            Stage::Closes(_, asked, since) => stay(asked, *since, &windows, Instant::now()),
            _ => Vec::new(),
        };
        let all = match &self.stage {
            Stage::Choose => sets.len() + 1,
            Stage::Names(_) => 0,
            Stage::Closes(..) => view::count(&stay),
        };
        self.marked = self.marked.min(all.saturating_sub(1));
        let mut is_chosen = false;
        if let Stage::Names(field) = &self.stage {
            if ui.ctx.input.take_key(Key::Escape) {
                return Some(Wanted::Close);
            }
            if ui.ctx.input.take_key(Key::Enter) {
                let name = field.text().trim();
                return (!name.is_empty()).then(|| Wanted::Save(name.into()));
            }
        } else {
            for key in ui.ctx.input.take_keys() {
                match key {
                    Key::Escape => return Some(Wanted::Close),
                    Key::Enter | Key::Space => is_chosen = true,
                    key => self.marked = go(self.marked, key, (all, 1), is_mirrored),
                }
            }
        }
        edged(ui, place, CORNERS);
        let mut sheet = Sheet::new(ui, desktop, place);
        let wanted = match &mut self.stage {
            Stage::Choose => {
                let clicked = view::choose(&mut sheet, &sets, self.marked, screen);
                clicked.or(is_chosen.then_some(self.marked)).map(|one| match sets.get(one) {
                    Some(set) => Wanted::Switch(set.name.clone()),
                    None => Wanted::Name,
                })
            }
            Stage::Names(field) => view::name(&mut sheet, field).and_then(|does| match does {
                Does::Stay => Some(Wanted::Close),
                _ => Some(field.text().trim()).filter(|name| !name.is_empty()).map(|name| Wanted::Save(name.into())),
            }),
            Stage::Closes(set, ..) => {
                view::closes(&mut sheet, set, &stay, (self.marked, is_chosen)).map(|does| match does {
                    Does::Window(window) => Wanted::Window(window),
                    Does::Anyway => Wanted::Anyway,
                    _ => Wanted::Close,
                })
            }
        };
        let high = sheet.high();
        if (high - self.high).abs() > 0.5 {
            self.high = high;
            ui.ctx.request_relayout();
        }
        wanted
    }
}

/// Keeps how everything is now. Those that are seen come first, because switching goes to the workspace of the first one.
fn save(name: &str, desktop: &mut Desktop) {
    let used = desktop.windows.iter().find(|window| window.active);
    let screen = used.map(|window| window.screen.clone()).unwrap_or_default();
    let seen = desktop.spaces.iter().find(|space| {
        space.active
            && desktop.screens.iter().any(|it| it.id == space.screen && (screen.is_empty() || it.name == screen))
    });
    let seen = seen.map(|space| space.number);
    let mut windows: Vec<&Window> = desktop.windows.iter().filter(|window| !window.aside).collect();
    windows.sort_by_key(|window| Some(window.space) != seen);
    let programs = windows.into_iter().filter_map(|window| {
        let space = if window.everywhere { 0 } else { window.space };
        Some((desktop.programs.of_window(&window.program)?.id.as_str(), space))
    });
    let wallpaper = Some(desktop.settings.get(&WALLPAPER));
    let work = Work { wallpaper, quiet: Some(desktop.settings.get(&QUIET)), ..Work::default() };
    match ProgramSet::of_work(name, programs, work) {
        Some(set) => put(set, desktop),
        None => complain!("plumora-menu: {name:?} is no name for a set"),
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::link::WorkAct;

    use super::asked;

    #[test]
    fn a_key_names_one_or_none() {
        assert_eq!(asked("sets"), Some(WorkAct::Choose));
        assert_eq!(asked("sets My work"), Some(WorkAct::Switch("My work".into())));
        assert_eq!((asked("setsquare"), asked("clips")), (None, None));
    }
}
