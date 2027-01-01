//! All windows and workspaces at a glance. A window is pulled to another workspace, to another screen, or between two
//! workspaces to have one of its own.

use std::collections::HashMap;
use std::time::Instant;

use alovira::Ui;
use alovira::input::Key;
use plumora_look::link::WorkAct;
use plumora_look::settings::PROGRAM_SETS;
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, ScreenId, Space, Window, WindowId, Wish};
use plumora_look::{Desktop, Field, arrives};

use super::order::make_room;
use super::overview_view as view;
use super::plan::{Way, go};
use super::sheet::{Does, Goal, Pull, Seen, Sheet};
use super::shelf;
use crate::entries::Goes;
use crate::gone::Gone;
use crate::sets::{forget_set, keep_set, open_set, programs_of};
use crate::used::Used;
use crate::veil::Veil;

pub const NAME: &str = "plumora-overview";

/// So far the pointer goes before a click becomes a pull.
const FAR: f32 = 8.0;

#[derive(Default)]
pub struct Overview {
    open: Option<Open>,
    closed: Option<Instant>,
    /// A set of work, or a closed window, that somebody has chosen on the shelf.
    goes: Option<Goes>,
}

struct Open {
    /// The one with the keyboard.
    screen: Option<ScreenId>,
    marked: Option<WindowId>,
    pull: Option<Pull>,
    /// How large each window is shown, in pixels.
    sizes: HashMap<WindowId, (u32, u32)>,
    /// A workspace to go to as soon as it is there.
    next: Option<(ScreenId, u32)>,
    /// The name of a new set of programs, while somebody writes it.
    naming: Option<Field>,
    veil: Veil,
}

impl Overview {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn closed(&self) -> Option<Instant> {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = self.open.take().map(|_| Instant::now()).or(self.closed);
    }

    /// What comes after it, once.
    pub fn goes(&mut self) -> Option<Goes> {
        self.goes.take()
    }

    /// By the words of a key, as in `super+tab = ask overview`. Says whether they were for it.
    pub fn ask(&mut self, what: &str, desktop: &Desktop) -> bool {
        match (what, self.is_open()) {
            ("overview", true) | ("overview close", _) => self.close(),
            ("overview" | "overview open", false) => {
                let screen = desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id);
                let marked = desktop.windows.iter().find(|window| window.active).map(|window| window.id);
                self.open = Some(Open {
                    screen,
                    marked,
                    pull: None,
                    sizes: HashMap::new(),
                    next: None,
                    naming: None,
                    veil: Veil::default(),
                });
            }
            ("overview open", true) => {}
            _ => return false,
        }
        true
    }

    pub fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let Some(open) = &self.open else { return Vec::new() };
        let mut screens: Vec<ScreenId> = desktop.screens.iter().map(|screen| screen.id).collect();
        if screens.is_empty() {
            screens.push(ScreenId::default());
        }
        // The one with the keyboard may have been unplugged.
        let with_keys = open.screen.filter(|screen| screens.contains(screen)).unwrap_or(screens[0]);
        let layer = |screen| Layer {
            name: NAME,
            screen,
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: -1,
            keys: if screen == with_keys { Keys::Always } else { Keys::Never },
        };
        screens.into_iter().map(layer).collect()
    }

    /// `last` is the window that was closed last.
    pub fn draw(&mut self, layer: &Layer, ui: &mut Ui, last: Option<&Gone>, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        let whole = Area::new(0, 0, all.width().round() as i32, all.height().round() as i32);
        let Some(open) = &mut self.open else { return Look { input: Some(Vec::new()), blurred: Vec::new() } };
        open.follow(desktop);
        let has_keys = layer.keys == Keys::Always;
        let mut seen = Seen::new(layer.screen, desktop);
        let sets: Vec<String> = desktop.settings.get(&PROGRAM_SETS).into_iter().map(|set| set.name).collect();
        let programs = programs_of(&seen.windows, desktop);
        let again = last.and_then(|gone| desktop.programs.all().iter().find(|program| program.id == gone.program));
        let again = again.map(|program| program.name.clone());
        let has_shelf = again.is_some() || !sets.is_empty() || !programs.is_empty();
        let sheet = Sheet::new(all, &seen, has_shelf, desktop.words.is_from_right());
        let number = if has_keys { desktop.number.take() } else { None };
        // Whoever writes a name has all keys.
        let is_free = has_keys && open.naming.is_none();
        let mut does = if is_free { open.keys(ui, (&seen, sheet.columns()), (desktop, number)) } else { None };
        if let Some(pull) = open.pull.as_mut().filter(|pull| pull.screen == layer.screen) {
            pull.at = ui.ctx.input.pointer.unwrap_or(pull.at);
            pull.is_far |= (pull.at - pull.from).length() > FAR;
        }
        let pull = open.pull.filter(|pull| pull.screen == layer.screen);
        seen.paper = open.veil.draw(ui, layer.screen, desktop);
        let there = arrives(ui, "windows");
        let shown = ui.faded(there, |ui| view::draw(ui, (&sheet, &seen), (open.marked, pull), desktop));
        does = shown.does.or(does);
        for (window, size) in shown.sizes {
            // It can be there twice, small and large.
            let own = open.sizes.entry(window).or_default();
            *own = size;
        }
        if let Some(pull) = pull.filter(|_| !ui.ctx.input.down) {
            open.pull = None;
            does = if pull.is_far {
                sheet
                    .goal(pull.at, &seen)
                    .into_iter()
                    .for_each(|goal| open.let_go((pull.window, goal), &seen, desktop));
                None
            } else {
                Some(Does::Use(pull.window))
            };
            ui.ctx.request_repaint();
        }
        let sizes = desktop.windows.iter().filter_map(|window| Some((window.id, *open.sizes.get(&window.id)?)));
        let sizes = sizes.collect();
        desktop.watch(sizes);
        let naming = if has_keys { open.naming.as_mut() } else { None };
        let act = sheet.shelf.and_then(|row| {
            let shown = (sets.as_slice(), !programs.is_empty(), again.as_deref());
            ui.faded(there, |ui| shelf::show(ui, row, shown, naming, &desktop.words))
        });
        if let (Some(shelf::Act::Reopen), Some(gone)) = (&act, last) {
            self.goes = Some(Goes::Reopen(gone.clone()));
            self.close();
        } else if let Some(act) = act {
            self.shelve(act, layer.screen, &programs, desktop);
            ui.ctx.request_repaint();
        } else if let Some(does) = does {
            self.act(does, layer.screen, desktop);
            ui.ctx.request_repaint();
        }
        Look { input: Some(vec![whole]), blurred: vec![whole] }
    }

    fn shelve(&mut self, act: shelf::Act, screen: ScreenId, programs: &[String], desktop: &mut Desktop) {
        let Some(open) = &mut self.open else { return };
        open.naming = None;
        match act {
            // The keyboard goes with it to another screen.
            shelf::Act::Name => (open.naming, open.screen) = (Some(shelf::new_field()), Some(screen)),
            shelf::Act::Keep(name) => keep_set(&name, programs, desktop),
            shelf::Act::Forget(name) => forget_set(&name, desktop),
            shelf::Act::Stop | shelf::Act::Reopen => {}
            shelf::Act::Open(name) if is_of_work(&name, desktop) => {
                self.goes = Some(Goes::Work(WorkAct::Switch(name)));
                self.close();
            }
            shelf::Act::Open(name) => {
                open_set(&name, desktop, &mut Used::of_session());
                self.close();
            }
        }
    }

    fn act(&mut self, does: Does, screen: ScreenId, desktop: &mut Desktop) {
        match does {
            // First only the field for a name goes.
            Does::Close if self.open.as_mut().is_some_and(|open| open.naming.take().is_some()) => {}
            Does::Close => self.close(),
            Does::Use(window) => {
                desktop.wish(window, Wish::Use);
                self.close();
            }
            Does::End(window) => desktop.wish(window, Wish::Close),
            Does::Take(pull) => {
                if let Some(open) = &mut self.open {
                    (open.pull, open.marked) = (Some(Pull { screen, ..pull }), Some(pull.window));
                }
            }
            Does::Go(space) => match desktop.spaces.iter().find(|it| it.id == space) {
                Some(Space { active: true, .. }) => self.close(),
                _ => desktop.go_to(space),
            },
            Does::Add => {
                desktop.add_space(screen);
                let count = desktop.spaces.iter().filter(|space| space.screen == screen).count() as u32;
                if let Some(open) = &mut self.open {
                    open.next = Some((screen, count + 1));
                }
            }
            Does::Remove(space) => desktop.remove_space(space),
        }
    }
}

fn is_of_work(name: &str, desktop: &Desktop) -> bool {
    desktop.settings.get(&PROGRAM_SETS).iter().any(|set| set.name == name && set.work.is_some())
}

impl Open {
    fn follow(&mut self, desktop: &mut Desktop) {
        let space = |(screen, number)| desktop.spaces.iter().find(|it| it.screen == screen && it.number == number);
        if let Some(id) = self.next.and_then(space).map(|space| space.id) {
            self.next = None;
            desktop.go_to(id);
        }
        if self.pull.is_some_and(|pull| !desktop.windows.iter().any(|window| window.id == pull.window)) {
            self.pull = None;
        }
    }

    fn keys(&mut self, ui: &mut Ui, (seen, columns): (&Seen, usize), on: (&Desktop, Option<u8>)) -> Option<Does> {
        let (desktop, number) = on;
        let is_mirrored = desktop.words.is_from_right();
        let mut does = None;
        // The workspaces have their keys in every layout.
        let number = number.map(|number| Key::Char(char::from(b'0' + number)));
        for key in ui.ctx.input.take_keys().into_iter().chain(number) {
            let place = seen.windows.iter().position(|window| Some(window.id) == self.marked);
            let way = match key {
                Key::Left | Key::Right if (key == Key::Left) == is_mirrored => Way::On,
                Key::Left | Key::Right => Way::Back,
                Key::Up => Way::Up,
                Key::Down => Way::Down,
                Key::Tab => Way::On,
                Key::Escape if self.pull.is_some() => {
                    self.pull = None;
                    continue;
                }
                other => {
                    does = wanted(seen, other, place).or(does);
                    continue;
                }
            };
            // Tab begins again after the last one.
            let next = go(place, way, columns, seen.windows.len());
            let next = if key == Key::Tab && place.is_some() && next == place { Some(0) } else { next };
            self.marked = next.and_then(|next| seen.windows.get(next)).map(|window| window.id);
        }
        does
    }

    fn let_go(&mut self, (pulled, goal): (WindowId, Goal), seen: &Seen, desktop: &mut Desktop) {
        match goal {
            Goal::Screen(screen) => desktop.wish(pulled, Wish::ToScreen(screen)),
            Goal::Space(number) => desktop.wish(pulled, Wish::ToSpace(number)),
            Goal::Between(at) => {
                desktop.add_space(seen.screen);
                let here: Vec<&Window> = desktop.windows.iter().filter(|window| window.screen == seen.name).collect();
                let moves = make_room(&here, pulled, at);
                for (window, space) in moves {
                    desktop.wish(window, Wish::ToSpace(space));
                }
                // The windows that are seen stay so.
                if let Some(active) = seen.spaces.iter().find(|space| space.active).filter(|space| space.number >= at) {
                    self.next = Some((seen.screen, active.number + 1));
                }
            }
        }
    }
}

/// What a key wants.
fn wanted(seen: &Seen, key: Key, marked: Option<usize>) -> Option<Does> {
    let marked = marked.and_then(|marked| seen.windows.get(marked)).map(|window| window.id);
    let active = seen.spaces.iter().position(|space| space.active);
    let space = |place: Option<usize>| place.and_then(|place| seen.spaces.get(place)).map(|space| Does::Go(space.id));
    match key {
        Key::Escape => Some(Does::Close),
        Key::Enter | Key::Space => marked.map(Does::Use),
        Key::Delete => marked.map(Does::End),
        Key::PageDown => space(active.map(|active| active + 1)),
        Key::PageUp => space(active.and_then(|active| active.checked_sub(1))),
        Key::Char(sign @ '1'..='9') => {
            let place = sign as usize - '1' as usize;
            // It is seen already.
            space(Some(place)).filter(|_| active != Some(place))
        }
        _ => None,
    }
}
