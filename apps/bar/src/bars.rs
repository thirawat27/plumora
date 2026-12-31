//! The bars as docs/screenshots/desktop-light.png and bars.png show them.

use std::collections::HashMap;
use std::time::Instant;

use alovira::{Motion, Rect, Response, Sense, Ui, vec2};
use plumora_look::settings::{BARS, Bar, Edge, Hides, Part};
use plumora_look::surface::{Depth, Layer, Look, Screen, WindowId};
use plumora_look::{Answer, Desktop, Menu, Picture, Popup, Program, Tips, button, panel, show_picture};

use crate::away::{Away, goes};
use crate::order::Order;
use crate::parts::{Placed, arrange};
use crate::programs::{self, DESKTOP, Does, LOGO, OVERVIEW};
use crate::rail::{BUTTON, CORNERS, DEPTH, MARGIN, Rail, area, edges, place, reach};
use crate::teller::{Teller, side};
use crate::windows::Row;
use crate::{clock, spaces, windows};

/// The button of the menu is a little wider.
const START: f32 = 48.0;
/// Of a line and of a space.
const GROUP: f32 = 16.0;

#[derive(Default)]
pub struct Bars {
    away: HashMap<(String, Edge), Away>,
    /// The windows of each screen that were put away together.
    hidden: HashMap<String, Vec<WindowId>>,
    tips: Tips,
    order: Order,
    /// Of a program.
    menu: Option<Menu<Does>>,
}

/// Which bars each screen has. The first one at an edge counts, and somewhere there is always one.
fn bars(desktop: &Desktop) -> Vec<(&Screen, Bar)> {
    let wanted = desktop.settings.get(&BARS);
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
            }
        };
        bars(desktop).into_iter().map(layer).collect()
    }

    fn zoom(&self, layer: &Layer, desktop: &Desktop) -> f32 {
        bar_of(layer, desktop).map_or(1.0, |(_, bar)| bar.zoom())
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        // Its layer goes as soon as the window manager has heard it.
        let Some((screen, bar)) = bar_of(layer, desktop) else { return Look::default() };
        let whole = ui.area();
        let away = self.away.entry((screen.name.clone(), bar.edge)).or_default();
        // It stays as long as its menu is open, or its windows are looked at.
        let is_used = self.menu.as_ref().is_some_and(|menu| menu.popup().on == *layer) || self.tips.holds(layer);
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
        panel(ui, ground, CORNERS);
        let rail = Rail::new(ground, bar.edge, desktop.words.is_from_right());
        let mut teller = Teller { tips: &mut self.tips, on: layer, rail, edge: bar.edge };
        let hidden = self.hidden.entry(screen.name.clone()).or_default();
        let menu = show_parts(ui, (&mut teller, &mut self.order), &screen, &bar, desktop, hidden);
        self.tips.end(layer);
        if let Some(menu) = menu {
            self.tips.close();
            self.menu = Some(menu);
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
        let (look, answer) = menu.draw(ui, desktop.words.is_from_right());
        match answer {
            Answer::Open => return look,
            Answer::Closed => {}
            Answer::Chosen(does) => programs::act(does, desktop),
        }
        self.menu = None;
        look
    }

    fn popup_closed(&mut self) {
        self.tips.close();
        self.menu = None;
    }
}

/// Says which menu somebody has opened.
fn show_parts(
    ui: &mut Ui,
    (teller, order): (&mut Teller, &mut Order),
    screen: &Screen,
    bar: &Bar,
    desktop: &mut Desktop,
    hidden: &mut Vec<WindowId>,
) -> Option<Menu<Does>> {
    let mut menu = None;
    let rail = &teller.rail.clone();
    // A small bar has no room for a second line.
    let lines = if rail.is_upright || bar.zoom() >= 0.9 { 2 } else { 1 };
    let clock = clock::Shown::new(ui, desktop, rail, lines);
    let mut row: Option<Row> = None;
    let placed = arrange(&bar.parts, rail.long(), |part, most| match part {
        Part::Start => START,
        Part::Overview | Part::Desktop => BUTTON,
        Part::Line | Part::Space => GROUP,
        Part::Workspaces => spaces::long(screen.id, desktop),
        Part::Clock => clock.long(),
        Part::Programs => row.insert(windows::row(ui, order, screen, desktop, (most, rail.is_upright))).long(),
    });
    for Placed { part, start, long } in placed {
        let place = rail.place(start, long);
        match part {
            // What these two open does not exist yet.
            Part::Start => {
                let response = show_button(ui, LOGO, place, 32.0);
                teller.tell(ui, &response, place, desktop.words.say("Start menu"));
            }
            Part::Overview => {
                let response = show_button(ui, OVERVIEW, place, 30.0);
                teller.tell(ui, &response, place, desktop.words.say("All windows"));
            }
            Part::Desktop => {
                let response = show_button(ui, DESKTOP, place, 30.0);
                teller.tell(ui, &response, place, desktop.words.say("Show the desktop"));
                if response.clicked {
                    windows::show_desktop(screen, desktop, hidden);
                }
            }
            Part::Line => {
                let ((from, to), color) = (rail.line(start + long / 2.0), ui.surface.separator());
                ui.painter().line(from, to, 1.0, color);
            }
            Part::Space => {}
            Part::Workspaces => spaces::show(ui, teller, start, screen.id, desktop),
            Part::Clock => {
                clock.show(ui, place);
                let id = ui.name("clock");
                let response = ui.interact(id, place, Sense::Hover);
                teller.tell(ui, &response, place, &clock.whole);
            }
            Part::Programs => {
                let wanted = row.as_ref().and_then(|row| windows::show(ui, (teller, order), start, row, desktop));
                if let Some((entry, place)) = wanted {
                    let items = programs::menu(&entry.program, &entry.windows, desktop);
                    let around = teller.rail.across(place);
                    let on = (teller.on, side(teller.edge));
                    menu = (!items.is_empty()).then(|| Menu::new(ui, on, around, items));
                }
            }
        }
    }
    menu
}

fn show_button(ui: &mut Ui, picture: Picture, place: Rect, size: f32) -> Response {
    let response = button(ui, picture.name, place, false);
    show_picture(ui, Rect::from_center_size(place.center(), vec2(size, size)), picture);
    response
}
