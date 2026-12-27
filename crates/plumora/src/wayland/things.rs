//! The things on the desktop as surfaces. Each has one of its own above the icons, so that nothing is drawn
//! between them, and only what has changed.

use super::*;
use crate::shell::{GHOST, ThingFace};
use crate::things::CLOCK;

/// So long after their last picture nobody uses them any more.
const REST: Duration = Duration::from_secs(1);

/// How a surface was set up last: its edges, the distances to them, its size, whether clicks go through it,
/// and whether it takes the keyboard.
type Setup = (Anchor, (i32, i32), (u32, u32), bool, bool);

#[derive(Default)]
pub(super) struct Things {
    setups: HashMap<Spot, Setup>,
    faces: HashMap<u32, ThingFace>,
    /// When what draws them can be given back.
    pub(super) rest: Option<Instant>,
}

impl Things {
    pub(super) fn rest_later(&mut self, now: Instant) {
        self.rest = Some(now + REST);
    }
}

pub(super) fn is_thing(view: View) -> bool {
    matches!(view, View::Clock | View::Thing(_))
}

impl Desktop {
    /// Tells the shell which screens there are, and how much room each has.
    fn measure_rooms(&mut self) {
        let bar = if self.shell.style.bar_hides { 0.0 } else { BAR_ZONE };
        let stage = self.shell.stage;
        let papers =
            self.panes.iter().filter(|pane| pane.spot.view == View::Wallpaper && pane.wallpaper.is_some());
        let papers = papers.filter(|pane| Some(pane.spot.screen) != stage);
        let rooms: HashMap<u32, Vec2> = papers
            .map(|pane| (pane.spot.screen, vec2(pane.size.0 as f32, pane.size.1 as f32 - bar)))
            .collect();
        let names = self.screens.iter().map(|(screen, _, name)| (*screen, name.clone())).collect();
        // Without an answer yet, nothing stands anywhere.
        let first = self.icons_screen().filter(|screen| rooms.contains_key(screen));
        self.shell.give_rooms(rooms, names, first);
    }

    pub(super) fn follow_things(&mut self, handle: &QueueHandle<Self>) {
        self.measure_rooms();
        self.shell.follow_notes(false);
        let mut wanted: Vec<Spot> =
            self.shell.things.screens.iter().map(|(id, screen)| spot_of(*id, *screen)).collect();
        if let Some((id, screen)) = self.shell.moved_thing() {
            wanted.push(spot_of(id | GHOST, screen));
        }
        let there: Vec<Spot> = self
            .panes
            .iter()
            .map(|pane| pane.spot)
            .filter(|spot| matches!(spot.view, View::Thing(_)))
            .collect();
        for spot in there.iter().filter(|spot| !wanted.contains(spot)) {
            self.close(*spot);
            self.things.setups.remove(spot);
        }
        for spot in wanted.iter().filter(|spot| !there.contains(spot)) {
            self.things.setups.remove(spot);
            self.open(*spot, handle);
        }
        self.things.setups.retain(|spot, _| self.panes.iter().any(|pane| pane.spot == *spot));
        for pane in self.panes.iter_mut().filter(|pane| is_thing(pane.spot.view)) {
            let id = if let View::Thing(id) = pane.spot.view { id } else { CLOCK };
            if !self.shell.things.rooms.contains_key(&pane.spot.screen) {
                continue;
            }
            let size = self.shell.thing_size(id);
            let (anchor, margin) = self.shell.thing_edges(id, pane.spot.screen);
            let takes_keys =
                self.shell.takes_thing_keys(id) && pane.drawn.is_some() && pane.layer.version() >= 4;
            let through = self.shell.is_thing_let_through(id);
            let sides = [(anchor.0, Anchor::Right, Anchor::Left), (anchor.1, Anchor::Bottom, Anchor::Top)];
            let anchor = sides
                .iter()
                .fold(Anchor::empty(), |all, (end, last, first)| all | if *end { *last } else { *first });
            let setup = (anchor, margin, size, through, takes_keys);
            let before = self.things.setups.insert(pane.spot, setup);
            if before == Some(setup) {
                continue;
            }
            pane.layer.set_anchor(anchor);
            pane.layer.set_margin(margin.1, margin.0, margin.1, margin.0);
            if before.is_none_or(|before| before.2 != size) {
                pane.layer.set_size(size.0, size.1);
            }
            if before.is_none_or(|before| before.3 != through) {
                let nothing = self.compositor.create_region(handle, ());
                pane.surface.set_input_region(through.then_some(&nothing));
                nothing.destroy();
            }
            if takes_keys {
                pane.layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
            }
            pane.surface.commit();
        }
        // Each is drawn again only when it would look different.
        let mut faces = HashMap::new();
        for pane in self.panes.iter_mut() {
            let View::Thing(id) = pane.spot.view else { continue };
            let face = self.shell.thing_face(id);
            if self.things.faces.get(&id) != Some(&face) {
                pane.due = Some(Instant::now());
            }
            faces.insert(id, face);
        }
        self.things.faces = faces;
    }

    /// The thing that has the keyboard, if something can be typed there.
    pub(super) fn typed_thing(&self) -> Option<Spot> {
        let id = self.shell.things.has_keyboard?;
        self.panes.iter().map(|pane| pane.spot).find(|spot| spot.view == View::Thing(id))
    }

    /// Gives back what draws them while somebody uses them.
    pub(super) fn rest_things(&mut self) {
        if self.things.rest.is_none_or(|due| due > Instant::now()) {
            return;
        }
        self.things.rest = None;
        let touched = self.touched.as_ref().map(|(spot, ..)| *spot);
        let (pointed, typed) = (self.pointed, self.typed_thing());
        for pane in self.panes.iter_mut().filter(|pane| is_thing(pane.spot.view)) {
            let spot = Some(pane.spot);
            if [pointed, touched, typed].contains(&spot) || !pane.events.is_empty() {
                continue;
            }
            let Some(canvas) = &mut pane.canvas else { continue };
            let Some(mut ui) = canvas.ui.take() else { continue };
            self.tidy.get_or_insert(Instant::now() + TIDY);
            if let (None, Some((_, kind))) = (&self.spare, &self.usual) {
                shell::forget_thing(&mut ui.ctx);
                forget(&mut ui, (canvas.config.width, canvas.config.height), pane.scale as f32);
                self.spare = Some((*kind, ui));
            }
        }
    }

    /// What has opened is as high as what stands in it, once that is known.
    pub(super) fn fit_extra(&mut self) {
        if !std::mem::take(&mut self.shell.extras.resized) {
            return;
        }
        if let Some(pane) = self.panes.iter().find(|pane| pane.spot.view == View::Extra && !pane.leaving) {
            let size = self.shell.size(View::Extra);
            pane.layer.set_size(size.0, size.1);
            let beside = if self.shell.style.bar_hides { BAR_ZONE as i32 } else { 0 };
            pane.layer.set_margin(
                self.shell.popup_top().unwrap_or(beside),
                0,
                beside,
                self.shell.popup_left(),
            );
            pane.surface.commit();
        }
    }
}

fn spot_of(id: u32, screen: u32) -> Spot {
    Spot { view: View::Thing(id), screen }
}
