//! The bars as docs/screenshots/desktop-light.png and bars.png show them.

use std::collections::HashMap;
use std::time::Instant;

use alovira::{Motion, Rect, Response, Sense, Ui, vec2};
use plumora_look::settings::{BARS, Bar, Edge, Hides, Part};
use plumora_look::surface::{Depth, Layer, Look, Screen, WindowId};
use plumora_look::{Desktop, Picture, Popup, Program, Tips, button, panel, show_picture};

use crate::away::{Away, goes};
use crate::parts::{Placed, arrange};
use crate::programs::{DESKTOP, LOGO, OVERVIEW};
use crate::rail::{BUTTON, CORNERS, DEPTH, MARGIN, Rail, area, edges, place, reach};
use crate::teller::Teller;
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
        let goes = goes(bar.hides, &screen, &desktop.windows, &desktop.spaces);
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
        show_parts(ui, &mut teller, &screen, &bar, desktop, hidden);
        self.tips.end(layer);
        Look { input, blurred: area(ground).rounded(CORNERS as i32) }
    }

    fn popup(&self) -> Option<Popup> {
        self.tips.popup()
    }

    fn draw_popup(&mut self, ui: &mut Ui, _: &mut Desktop) -> Look {
        self.tips.draw(ui)
    }

    fn popup_closed(&mut self) {
        self.tips.close();
    }
}

fn show_parts(
    ui: &mut Ui,
    teller: &mut Teller,
    screen: &Screen,
    bar: &Bar,
    desktop: &mut Desktop,
    hidden: &mut Vec<WindowId>,
) {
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
        Part::Programs => row.insert(windows::row(ui, screen, desktop, most, rail.is_upright)).long(),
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
                if let Some(row) = &row {
                    windows::show(ui, teller, start, row, desktop);
                }
            }
        }
    }
}

fn show_button(ui: &mut Ui, picture: Picture, place: Rect, size: f32) -> Response {
    let response = button(ui, picture.name, place, false);
    show_picture(ui, Rect::from_center_size(place.center(), vec2(size, size)), picture);
    response
}
