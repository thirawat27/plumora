//! The surface for messages that pop up, beside whatever else is open.

use super::*;
use crate::bars::Edge;
use crate::shell::BAR_ZONE;

/// How the surface was set up last.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PopupsFace {
    corner: (bool, bool),
    /// Others look at this screen, and the messages leave it.
    stage: Option<u32>,
    /// What is open in the middle. Whatever opens last lies above the others.
    middle: Option<View>,
    margin: [i32; 4],
    size: (u32, u32),
    has_keys: bool,
    places: Vec<Rect>,
}

impl Desktop {
    fn popups_face(&self) -> PopupsFace {
        let shell = &self.shell;
        let corner = shell.popups.corner();
        let (is_above, is_right) = corner;
        let screen = self.popup_screen().unwrap_or(shell.bars.used);
        // Beside a bar that goes away there is no room of its own.
        let mut away = shell.stand(View::Popups, screen).away;
        // What opens at the bar can need the same place, and nothing shall cover it.
        if let Some(view @ (View::Start | View::Quick)) = shell.open {
            let stand = shell.stand(view, screen);
            let side = if is_right { Edge::Right } else { Edge::Left };
            let (width, height) = shell.size(view);
            let used: f32 = shell.popups.places.iter().map(|place| place.height() + 8.0).sum();
            let has_room = height as f32 + BAR_ZONE + used < shell.screen.1 as f32;
            let is_there = stand.edges.contains(&if is_above { Edge::Top } else { Edge::Bottom });
            if stand.edges.contains(&side) && (is_there || !has_room) {
                *away.at(side) += width as f32;
            }
        }
        PopupsFace {
            corner,
            stage: shell.stage,
            middle: shell.open.filter(|view| !matches!(view, View::Start | View::Quick | View::Overview)),
            margin: away.whole(),
            size: shell.size(View::Popups),
            has_keys: shell.popups.has_keys,
            places: shell.popups.places.clone(),
        }
    }

    pub(super) fn follow_popups(&mut self, handle: &QueueHandle<Self>) {
        let touched = self.touched.as_ref().map(|(spot, ..)| *spot);
        let is_at = |spot: Option<Spot>| spot.is_some_and(|spot| spot.view == View::Popups);
        // The compositor does not always say that a card below the pointer has gone.
        let is_below = |place: &Rect| place.contains(self.pointer_at);
        let is_pointed = is_at(self.pointed) && self.shell.popups.places.iter().any(is_below);
        self.shell.popups.is_held = is_pointed || is_at(touched);
        for (id, key) in std::mem::take(&mut self.shell.notices.wanted) {
            self.tell_program(id, key, handle);
        }
        self.shell.follow_notices();
        if std::mem::take(&mut self.shell.popups.wants_tab) {
            self.tell(Some(View::Quick.into()), Event::Key(alovira::input::Key::Tab));
        }
        // Without a screen the compositor would close it again and again.
        let is_wanted = !self.shell.popups.is_empty() && !self.screens.is_empty();
        let is_there = self.panes.iter().any(|pane| pane.spot.view == View::Popups);
        let face = self.popups_face();
        let is_covered = face.middle.is_some() && self.popups.middle != face.middle;
        let is_elsewhere = self.popups.stage != face.stage;
        // The next surface goes on with the focus of the one before.
        let mut had_keys = false;
        if is_there && (!is_wanted || is_elsewhere) {
            self.close(View::Popups.into());
        } else if is_there && is_covered {
            had_keys = self.popups.has_keys;
            // It comes again above what covers it.
            self.retire(&[View::Popups.into()], vec![View::Popups.into()], handle);
        }
        if !is_wanted {
            return;
        }
        if !self.panes.iter().any(|pane| pane.spot.view == View::Popups) {
            self.popups = PopupsFace {
                corner: face.corner,
                stage: face.stage,
                middle: face.middle,
                ..Default::default()
            };
            self.open(View::Popups.into(), handle);
            // The clicks of a pointer that rests have to be reached above them too.
            if self.shell.access.hover {
                self.close(View::Clicks.into());
                self.follow_views(handle);
            }
        }
        let is_changed = std::mem::take(&mut self.shell.popups.is_changed);
        if is_changed {
            self.redraw(|view| view == View::Popups);
        }
        if self.popups == face {
            return;
        }
        let before = std::mem::replace(&mut self.popups, face);
        self.fit(View::Popups.into(), |desktop, pane| {
            let face = &desktop.popups;
            if before.corner != face.corner {
                desktop.stand(&pane.layer, View::Popups, pane.screen);
            }
            let [top, right, bottom, left] = face.margin;
            pane.layer.set_margin(top, right, bottom, left);
            if before.places != face.places {
                let region = desktop.compositor.create_region(handle, ());
                for place in &face.places {
                    let (from, size) = (place.min * pane.layer.zoom, place.size() * pane.layer.zoom);
                    region.add(from.x as i32, from.y as i32, size.x.ceil() as i32, size.y.ceil() as i32);
                }
                pane.surface.set_input_region(Some(&region));
                region.destroy();
            }
            if before.has_keys != face.has_keys {
                pane.layer.set_keyboard_interactivity(if face.has_keys {
                    KeyboardInteractivity::Exclusive
                } else {
                    KeyboardInteractivity::None
                });
            }
        });
        if !before.has_keys && !had_keys && self.popups.has_keys && !self.shell.is_answering() {
            // The first card gets the focus, and shows it.
            self.tell(Some(View::Popups.into()), Event::Key(alovira::input::Key::Tab));
        }
    }
}
