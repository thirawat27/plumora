//! The bars.

use std::collections::HashMap;
use std::time::Instant;

use alovira::{Motion, Rect, Response, Ui, vec2};
use plumora_base::complain;
use plumora_look::corner;
use plumora_look::link::{Act, Badge, Happening, State, Topic};
use plumora_look::settings::{Bar, Edge, Hides, Part, USAGE_COUNT};
use plumora_look::surface::{Depth, Keys, Layer, Look, Screen, WindowId, Wish};
use plumora_look::{
    Answer, Desktop, Item, Menu, Picture, Popup, Program, Tips, button, panel as ground, rise, show_picture, told,
};

use crate::away::{Away, goes};
use crate::casts::{self, Casts};
use crate::keys::{self, Typing};
use crate::notices::{self, Notices};
use crate::order::Order;
use crate::panel::{self, Panel};
use crate::parts::{Placed, arrange};
use crate::programs::{self, DESKTOP, LOGO, OVERVIEW};
use crate::rail::{BUTTON, CORNERS, DEPTH, MARGIN, Rail, area, edges, place, reach};
use crate::spare::Spare;
use crate::status::{Opens, Status};
use crate::teller::{Teller, side};
use crate::tray::{self, Spot, Tray};
use crate::windows::Row;
use crate::{clock, spaces, windows};

/// The button of the menu is a little wider.
const START: f32 = 48.0;
/// Of a line and of a space.
const GROUP: f32 = 16.0;

/// What the menu that is open does.
#[derive(Clone, Debug)]
pub enum Does {
    Program(programs::Does),
    Tray(tray::Does),
    Cast(casts::Does),
}

#[derive(Default)]
pub struct Bars {
    away: HashMap<(String, Edge), Away>,
    /// The windows of each screen that were put away together.
    hidden: HashMap<String, Vec<WindowId>>,
    spare: Spare,
    tips: Tips,
    order: Order,
    signs: Signs,
    notices: Notices,
    /// Of a program or of a sign.
    menu: Option<Menu<Does>>,
    /// The program whose window somebody wants to see.
    raised: Option<String>,
    /// The screen on which the start menu is open. Without a name it can be any.
    start_on: Option<String>,
    /// The program that is used now, if somebody counts how long.
    used: Option<String>,
    /// The control panel, as long as it is open.
    panel: Option<Panel>,
}

/// Where somebody has opened a menu, and what is in it.
type Opened = (Spot, Vec<Item<Does>>);

/// What programs and the computer itself show on the bar beside the windows.
#[derive(Default)]
struct Signs {
    tray: Tray,
    badges: Vec<Badge>,
    /// The next events, for the clock.
    coming: Vec<Happening>,
    casts: Casts,
    status: Status,
    typing: Typing,
}

/// Which bars each screen has. The first one at an edge counts, and somewhere there is always one.
fn bars(desktop: &Desktop) -> Vec<(&Screen, Bar)> {
    let wanted = desktop.bars();
    let mut all: Vec<(&Screen, Bar)> = Vec::new();
    for screen in &desktop.screens {
        for bar in wanted.iter().filter(|bar| bar.is_on(&screen.name)) {
            if !all.iter().any(|(other, known)| other.id == screen.id && known.edge == bar.edge) {
                all.push((screen, bar.clone()));
            }
        }
    }
    if all.is_empty() {
        all.extend(desktop.screens.first().map(|screen| (screen, Bar::default())));
    }
    all
}

fn bar_of(layer: &Layer, desktop: &Desktop) -> Option<(Screen, Bar)> {
    let is_it = |(screen, bar): &(&Screen, Bar)| screen.id == layer.screen && edges(bar.edge) == layer.edges;
    bars(desktop).into_iter().find(is_it).map(|(screen, bar)| (screen.clone(), bar))
}

impl Program for Bars {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let layer = |(screen, bar): (&Screen, Bar)| {
            let points = |long: f32| (long * bar.zoom()).round() as u32;
            let deep = points(DEPTH + 2.0 * MARGIN);
            Layer {
                name: "plumora-bar",
                screen: screen.id,
                depth: Depth::Top,
                edges: edges(bar.edge),
                size: if bar.edge.is_upright() { (deep, 0) } else { (0, deep) },
                // The shadow on the other side lies on the windows. A bar that goes away lies on them as a whole.
                keeps: if bar.hides == Hides::Never { points(DEPTH + MARGIN).cast_signed() } else { 0 },
                keys: Keys::Never,
            }
        };
        // The panel has all of the notices in it.
        let more = match &self.panel {
            Some(panel) => Some(panel.layer(desktop)),
            None => self.notices.layer(desktop),
        };
        bars(desktop).into_iter().map(layer).chain(more).chain(self.signs.typing.layer()).collect()
    }

    fn zoom(&self, layer: &Layer, desktop: &Desktop) -> f32 {
        if layer.name == keys::NAME { 1.0 } else { bar_of(layer, desktop).map_or(1.0, |(_, bar)| bar.zoom()) }
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn asks_for_times(&self) -> bool {
        true
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if layer.name == keys::NAME {
            return rise(ui, |ui| self.signs.typing.draw(ui, desktop));
        }
        if layer.name == notices::NAME {
            let on = |(screen, bar): (&Screen, Bar)| (screen.id == layer.screen).then_some(bar);
            let bars: Vec<Bar> = bars(desktop).into_iter().filter_map(on).collect();
            return self.notices.draw(ui, desktop, &bars);
        }
        if layer.name == panel::NAME {
            let Some(panel) = &mut self.panel else { return Look { input: Some(Vec::new()), blurred: Vec::new() } };
            let bars = corner::bars(desktop.bars(), &panel.screen);
            let mut is_done = false;
            let look = rise(ui, |ui| {
                let look;
                (look, is_done) = panel.draw(ui, desktop, &bars, &mut self.signs.status);
                look
            });
            if is_done {
                self.close_panel(desktop);
                ui.ctx.request_repaint();
            }
            return look;
        }
        // Its layer goes as soon as the window manager has heard it.
        let Some((screen, bar)) = bar_of(layer, desktop) else { return Look::default() };
        if let Some(program) = self.raised.take()
            && let Some(window) = desktop.windows.iter().find(|window| window.program == program)
        {
            desktop.wish(window.id, Wish::Use);
        }
        self.spare.follow(desktop);
        self.signs.typing.follow(ui, desktop);
        self.tell_program(desktop);
        let whole = ui.area();
        let away = self.away.entry((screen.name.clone(), bar.edge)).or_default();
        // It stays as long as its menu is open, or its windows are looked at.
        let has_start = self.start_on.as_ref().is_some_and(|name| name.is_empty() || *name == screen.name);
        let is_used =
            self.menu.as_ref().is_some_and(|menu| menu.popup().on.as_ref() == Some(layer)) || self.tips.holds(layer);
        let has_panel = self.panel.as_ref().is_some_and(|it| it.screen.is_empty() || it.screen == screen.name);
        let is_used = is_used || has_start || has_panel;
        let goes = !is_used && goes(bar.hides, &screen, &desktop.windows, &desktop.spaces);
        let (is_away, rest) = away.follow(goes, ui.ctx.input.pointer.is_some(), Instant::now());
        if let Some(rest) = rest {
            ui.ctx.request_repaint_after(rest);
        }
        let id = ui.name("away");
        let far = ui.ctx.animate(id, if is_away { 1.0 } else { 0.0 }, Motion::SMOOTH);
        let input = Some(vec![reach(whole, bar.edge, is_away)]);
        if far > 0.999 {
            self.tips.end(layer);
            return Look { input, blurred: Vec::new() };
        }
        let ground = place(whole, bar.edge, far);
        self::ground(ui, ground, CORNERS);
        let rail = Rail::new(ground, bar.edge, desktop.words.is_from_right());
        let mut teller = Teller { tips: &mut self.tips, on: layer, rail, edge: bar.edge };
        let hidden = self.hidden.entry(screen.name.clone()).or_default();
        self.signs.tray.tell(desktop);
        let shown = (&mut self.order, &mut self.signs, (has_start, has_panel));
        let (mut opened, opens) = show_parts(ui, &mut teller, shown, (&screen, &bar), desktop, hidden);
        self.tips.end(layer);
        // Its button does that by itself.
        let has_button = bar.parts.iter().flatten().any(|part| *part == Part::Start);
        if has_start && !has_button && is_pressed(ui) {
            desktop.act(Act::Menu(None));
        }
        if opens.is_clicked {
            if self.panel.is_some() {
                self.close_panel(desktop)
            } else {
                self.open_panel(screen.name, desktop)
            }
            ui.ctx.request_repaint();
        } else if self.panel.is_some() && !opens.is_hovered && is_pressed(ui) {
            self.close_panel(desktop);
            ui.ctx.request_repaint();
        }
        if self.menu.is_none() && opened.is_none() {
            // The program has only now told what is in it.
            opened = self.signs.tray.open(layer, desktop).map(|(spot, items)| (spot, all(items, Does::Tray)));
        }
        if let Some((spot, items)) = opened.filter(|(_, items)| !items.is_empty()) {
            self.tips.close();
            self.menu = Some(Menu::new(ui, (&spot.on, spot.side), spot.around, items));
        }
        Look { input, blurred: area(ground).rounded(CORNERS as i32) }
    }

    fn popup(&self) -> Option<Popup> {
        self.menu.as_ref().map_or_else(|| self.tips.popup(), |menu| Some(menu.popup()))
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let Some(menu) = &mut self.menu else {
            let (look, wish) = self.tips.draw(ui, desktop);
            if let Some((window, wish)) = wish {
                desktop.wish(window, wish);
            }
            return look;
        };
        let tray = &mut self.signs.tray;
        if let Some(items) = tray.changed(desktop) {
            menu.fill(ui, all(items, Does::Tray));
        }
        let (look, answer) = menu.draw(ui, desktop.words.is_from_right());
        match answer {
            Answer::Open => return look,
            Answer::Closed => tray.close(),
            Answer::Chosen(Does::Cast(does)) => casts::act(does, desktop),
            Answer::Chosen(Does::Program(does)) => programs::act(does, desktop),
            Answer::Chosen(Does::Tray(does)) => {
                let Popup { on, side, around, .. } = menu.popup();
                if on.is_some_and(|on| tray.act(does, Spot { on, side, around }, desktop)) {
                    ui.ctx.request_repaint();
                    return look;
                }
            }
        }
        tray.tell(desktop);
        self.menu = None;
        look
    }

    fn writes(&mut self, is: bool, desktop: &mut Desktop) {
        self.signs.typing.writes(is, desktop);
    }

    fn popup_closed(&mut self) {
        self.tips.close();
        self.signs.tray.close();
        self.menu = None;
    }

    fn topics(&self) -> &[Topic] {
        // What only the panel shows costs nothing while it is closed.
        if self.panel.is_some() { &WITH_PANEL } else { &WITH_PANEL[..USUAL.len()] }
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
        match state {
            State::Signs(signs) => self.signs.tray.hear_signs(signs),
            State::SignMenu(menu) => {
                if self.signs.tray.hear_menu(menu) {
                    self.menu = None;
                }
            }
            State::Casts(casts) => self.signs.casts.hear(casts),
            State::Coming(coming) => self.signs.coming = coming,
            State::Badges(badges) => self.signs.badges = badges,
            State::Raise(program) => self.raised = Some(program),
            State::Menu(screen) => {
                if screen.is_some() {
                    self.close_panel(desktop);
                }
                self.start_on = screen;
            }
            State::Keypad(is) => self.signs.typing.turn(is, desktop),
            State::Panel if self.panel.is_some() => self.close_panel(desktop),
            State::Panel => {
                let screen = desktop.used_screen().map(|screen| screen.name.clone());
                self.open_panel(screen.unwrap_or_default(), desktop);
            }
            State::Popups(popups) => self.notices.hear(popups, self.panel.is_some(), desktop),
            other => {
                if let Some(panel) = &mut self.panel {
                    panel.hear(&other);
                }
                self.signs.status.hear(other);
            }
        }
    }
}

const USUAL: [Topic; 15] = [
    Topic::Signs,
    Topic::SignMenu,
    Topic::Badges,
    Topic::Network,
    Topic::Sound,
    Topic::Power,
    Topic::Raise,
    Topic::Menu,
    Topic::Popups,
    Topic::Panel,
    Topic::Keypad,
    Topic::Coming,
    Topic::Camera,
    Topic::Airplane,
    Topic::Casts,
];

const WITH_PANEL: [Topic; USUAL.len() + panel::TOPICS.len()] = {
    let mut all = [Topic::Panel; USUAL.len() + panel::TOPICS.len()];
    let mut at = 0;
    while at < all.len() {
        all[at] = if at < USUAL.len() { USUAL[at] } else { panel::TOPICS[at - USUAL.len()] };
        at += 1;
    }
    all
};

impl Bars {
    fn tell_program(&mut self, desktop: &mut Desktop) {
        let id = |window: &str| desktop.programs.of_window(window).map_or(window, |program| &program.id).to_string();
        let used = desktop.windows.iter().find(|window| window.active).map(|window| id(&window.program));
        let used = desktop.settings.get(&USAGE_COUNT).then(|| used.unwrap_or_default());
        if let Some(program) = used.clone().filter(|_| used != self.used) {
            desktop.act(Act::Using(program));
        }
        self.used = used;
    }

    fn open_panel(&mut self, screen: String, desktop: &mut Desktop) {
        self.popup_closed();
        self.notices.leave(desktop);
        if self.start_on.is_some() {
            desktop.act(Act::Menu(None));
        }
        self.panel = Some(Panel::new(screen));
    }

    /// Its layer goes, and the bar no longer lights the way to it.
    fn close_panel(&mut self, desktop: &mut Desktop) {
        if let Some(panel) = self.panel.take() {
            panel.close(desktop);
        }
    }
}

fn all<T>(items: Vec<Item<T>>, does: impl Fn(T) -> Does) -> Vec<Item<Does>> {
    items.into_iter().map(|item| item.map(&does)).collect()
}

/// Says which menu somebody has opened and where, and what happens with the parts that open the panel.
fn show_parts(
    ui: &mut Ui,
    teller: &mut Teller,
    (order, signs, (has_start, has_panel)): (&mut Order, &mut Signs, (bool, bool)),
    (screen, bar): (&Screen, &Bar),
    desktop: &mut Desktop,
    hidden: &mut Vec<WindowId>,
) -> (Option<Opened>, Opens) {
    let (mut menu, mut opens) = (None, Opens::default());
    let rail = &teller.rail.clone();
    // A small bar has no room for a second line.
    let lines = if rail.is_upright || bar.zoom() >= 0.9 { 2 } else { 1 };
    let clock = clock::Shown::new(ui, desktop, rail, lines, &signs.coming);
    let status = signs.status.measure(ui, rail, lines, desktop);
    let typing = if signs.typing.has_button(desktop) { BUTTON } else { 0.0 };
    let casts = signs.casts.long(rail);
    let mut row: Option<Row> = None;
    let placed = arrange(&bar.parts, rail.long(), |part, most| match part {
        Part::Start => START,
        Part::Overview | Part::Desktop => BUTTON,
        Part::Line | Part::Space => GROUP,
        Part::Workspaces => spaces::long(screen.id, desktop),
        Part::Tray => signs.tray.long(ui, rail) + typing,
        Part::Status => casts + status.long(rail),
        Part::Clock => clock.long(),
        Part::Programs => row.insert(windows::row(ui, order, screen, desktop, (most, rail.is_upright))).long(),
    });
    for (number, Placed { part, start, long }) in placed.iter().copied().enumerate() {
        let place = rail.place(start, long);
        match part {
            Part::Start => {
                let response = show_button(ui, LOGO, place, 32.0, has_start);
                teller.tell(ui, &response, place, desktop.words.say("Start menu"));
                if response.clicked {
                    let screen = (!has_start).then(|| screen.name.clone());
                    if !desktop.act(Act::Menu(screen)) {
                        complain!("plumora-bar: the menu cannot open without plumora-daemon");
                    }
                } else if has_start && !response.hovered && is_pressed(ui) {
                    // Everything else on the bar is beside the menu.
                    desktop.act(Act::Menu(None));
                }
            }
            Part::Overview => {
                let response = show_button(ui, OVERVIEW, place, 30.0, false);
                teller.tell(ui, &response, place, desktop.words.say("All windows"));
                if response.clicked {
                    desktop.act(Act::Overview);
                }
            }
            Part::Desktop => {
                let response = show_button(ui, DESKTOP, place, 30.0, false);
                teller.tell(ui, &response, place, desktop.words.say("Show the desktop"));
                if response.clicked {
                    windows::show_desktop(screen, desktop, hidden);
                }
            }
            Part::Line => line(ui, rail, start + long / 2.0),
            Part::Space => {}
            Part::Workspaces => spaces::show(ui, teller, start, screen.id, desktop),
            Part::Tray => {
                if typing > 0.0 {
                    signs.typing.button(ui, teller, rail.place(start, typing), desktop);
                }
                if let Some(place) = signs.tray.show(ui, teller, start + typing, desktop) {
                    let pixels = (20.0 * ui.ctx.pixels_per_point()).round() as u32;
                    menu = Some((spot(teller, place), all(signs.tray.others(rail, pixels, desktop), Does::Tray)));
                }
            }
            Part::Status => {
                if let Some((place, video)) = signs.casts.show(ui, teller, start, desktop) {
                    menu = Some((spot(teller, place), all(signs.casts.menu(video, desktop), Does::Cast)));
                }
                if has_panel && long > casts {
                    let light = ui.surface.fill();
                    let place = rail.place(start + casts, long - casts);
                    ui.painter().fill(place, 12.0, light);
                }
                opens.join(signs.status.show(ui, teller, &status, start + casts, desktop));
                if let Some(Placed { part: Part::Clock, start: next, .. }) = placed.get(number + 1) {
                    line(ui, rail, (start + long + next) / 2.0);
                }
            }
            Part::Clock => {
                let response = button(ui, "clock", place, has_panel);
                clock.show(ui, place);
                opens.add(&response);
                // The first name of a button counts.
                told(ui, &response, place, &clock.said);
                teller.tell(ui, &response, place, &clock.whole);
            }
            Part::Programs => {
                let Some(row) = &row else { continue };
                let wanted =
                    windows::show(ui, (teller, order), start, (row, &signs.badges, &mut signs.status), desktop);
                if let Some((entry, place)) = wanted {
                    let items = programs::menu(&entry.program, &entry.windows, desktop);
                    menu = Some((spot(teller, place), all(items, Does::Program)));
                }
            }
        }
    }
    (menu, opens)
}

fn is_pressed(ui: &Ui) -> bool {
    ui.ctx.input.pressed || ui.ctx.input.secondary_clicked
}

fn line(ui: &mut Ui, rail: &Rail, at: f32) {
    let ((from, to), color) = (rail.line(at), ui.surface.separator());
    ui.painter().line(from, to, 1.0, color);
}

/// Beside a button.
fn spot(teller: &Teller, place: Rect) -> Spot {
    Spot { on: teller.on.clone(), side: side(teller.edge), around: teller.rail.across(place) }
}

fn show_button(ui: &mut Ui, picture: Picture, place: Rect, size: f32, on: bool) -> Response {
    let response = button(ui, picture.name, place, on);
    show_picture(ui, Rect::from_center_size(place.center(), vec2(size, size)), picture);
    response
}
