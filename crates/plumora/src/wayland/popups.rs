//! The surface for messages that pop up, beside whatever else is open.

use super::*;

/// How the surface was set up last.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PopupsFace {
    corner: (bool, bool),
    /// Others look at this screen, and the messages leave it.
    stage: Option<u32>,
    /// What is open in the middle. Whatever opens last lies above the others.
    middle: Option<View>,
    margin: (i32, i32),
    size: (u32, u32),
    has_keys: bool,
    places: Vec<Rect>,
}

impl Desktop {
    fn popups_face(&self) -> PopupsFace {
        let shell = &self.shell;
        let corner = shell.popups.corner();
        let (is_above, is_right) = corner;
        let style = &shell.style;
        // Beside a bar that goes away there is no room of its own.
        let down = if style.bar_hides && style.bar_above == is_above { BAR_ZONE as i32 } else { 0 };
        // What opens at the bar can need the same place, and nothing shall cover it.
        let is_first = !shell.language.starts_right();
        let beside = match shell.open {
            Some(view @ (View::Start | View::Quick)) if ((view == View::Quick) == is_first) == is_right => {
                let (width, height) = shell.size(view);
                let used: f32 = shell.popups.places.iter().map(|place| place.height() + 8.0).sum();
                let has_room = height as f32 + BAR_ZONE + used < shell.screen.1 as f32;
                if style.bar_above != is_above && has_room { 0 } else { width as i32 }
            }
            _ => 0,
        };
        PopupsFace {
            corner,
            stage: shell.stage,
            middle: shell.open.filter(|view| !matches!(view, View::Start | View::Quick | View::Overview)),
            margin: (beside, down),
            size: shell.size(View::Popups),
            has_keys: shell.popups.has_keys,
            places: shell.popups.places.clone(),
        }
    }

    pub(super) fn popups_anchor(&self) -> Anchor {
        let (is_above, is_right) = self.shell.popups.corner();
        let side = if is_right { Anchor::Right } else { Anchor::Left };
        side | if is_above { Anchor::Top } else { Anchor::Bottom }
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
        let is_elsewhere = (self.popups.corner, self.popups.stage) != (face.corner, face.stage);
        if is_there && (!is_wanted || is_elsewhere || is_covered) {
            self.close(View::Popups.into());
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
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot.view == View::Popups) else { return };
        if is_changed {
            pane.due = Some(Instant::now());
        }
        if self.popups == face {
            return;
        }
        let before = std::mem::replace(&mut self.popups, face);
        let face = &self.popups;
        let (beside, down) = face.margin;
        pane.layer.set_margin(down, beside, down, beside);
        pane.layer.set_size(face.size.0, face.size.1);
        if before.places != face.places {
            let region = self.compositor.create_region(handle, ());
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
            if face.has_keys && !self.shell.is_answering() {
                // The first card gets the focus, and shows it.
                pane.events.push(Event::Key(alovira::input::Key::Tab));
            }
        }
        pane.surface.commit();
    }
}
