//! Somebody who needs large letters gets the views as a whole larger, and not only their text: that is done here,
//! between them and the compositor. A view itself never knows, it only has less room.

use super::*;

/// What a view needs at least, whatever the size of the letters.
const ROOM: (f32, f32) = (900.0, 512.0);

/// How much larger than usual, for letters of so many percent, on a screen of this size.
fn zoom_for(letters: u32, screen: Option<(u32, u32)>) -> f32 {
    let wanted = if letters == 0 { 1.0 } else { letters.clamp(75, 250) as f32 / 100.0 };
    let Some((width, height)) = screen.filter(|_| wanted > 1.0) else { return wanted };
    wanted.min(width as f32 / ROOM.0).min(height as f32 / ROOM.1).max(1.0)
}

/// The place of a view on the screen. It is told in the points of the view.
pub(super) struct Larger {
    layer: layer_surface::ZwlrLayerSurfaceV1,
    pub(super) zoom: f32,
}

impl std::ops::Deref for Larger {
    type Target = layer_surface::ZwlrLayerSurfaceV1;

    fn deref(&self) -> &Self::Target {
        &self.layer
    }
}

impl Larger {
    pub(super) fn new(layer: layer_surface::ZwlrLayerSurfaceV1, zoom: f32) -> Self {
        Self { layer, zoom }
    }

    fn grow(&self, points: i32) -> i32 {
        (points as f32 * self.zoom).round() as i32
    }

    /// As the compositor counts it.
    pub(super) fn grown(&self, size: (u32, u32)) -> (u32, u32) {
        (self.grow(size.0 as i32) as u32, self.grow(size.1 as i32) as u32)
    }

    pub(super) fn set_size(&self, width: u32, height: u32) {
        let (width, height) = self.grown((width, height));
        self.layer.set_size(width, height);
    }

    pub(super) fn set_margin(&self, top: i32, right: i32, bottom: i32, left: i32) {
        let [top, right, bottom, left] = [top, right, bottom, left].map(|side| self.grow(side));
        self.layer.set_margin(top, right, bottom, left);
    }

    /// Less than nothing means something else, and stays.
    pub(super) fn set_exclusive_zone(&self, zone: i32) {
        self.layer.set_exclusive_zone(if zone > 0 { self.grow(zone) } else { zone });
    }
}

impl Pane {
    /// How large it is in its own points.
    pub(super) fn room(&self) -> (u32, u32) {
        let shrink = |size: u32| (size as f32 / self.layer.zoom) as u32;
        (shrink(self.size.0), shrink(self.size.1))
    }

    /// How many pixels one of its points has.
    pub(super) fn pixels(&self) -> f32 {
        self.scale as f32 * self.layer.zoom * self.zoom
    }
}

impl Desktop {
    /// The person wants larger letters, or a screen has not enough room for them any more: everything opens again.
    pub(super) fn follow_letters(&mut self, handle: &QueueHandle<Self>) {
        let papers = self.panes.iter().filter(|pane| pane.wallpaper.is_some()).map(|pane| pane.size);
        let smallest = papers.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1)));
        let zoom = zoom_for(self.shell.letters, smallest);
        if zoom == self.shell.zoom {
            return;
        }
        self.shell.zoom = zoom;
        let mut spots = Vec::new();
        for pane in &mut self.panes {
            pane.layer.zoom = zoom;
            if pane.spot.view != View::Wallpaper {
                spots.push(pane.spot);
            }
        }
        self.measure();
        for spot in spots {
            self.close(spot);
            // The others come again by themselves, if they are still wanted.
            if matches!(spot.view, View::Bar | View::Clock) {
                self.open(spot, handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_letters_leave_room_for_the_views() {
        let laptop = Some((1366, 768));
        assert_eq!([0, 100, 125, 150].map(|letters| zoom_for(letters, laptop)), [1.0, 1.0, 1.25, 1.5]);
        assert_eq!(zoom_for(250, laptop), 1.5);
        assert_eq!(zoom_for(250, Some((3840, 2160))), 2.5);
        // Smaller ones always fit, and a small screen makes nothing smaller.
        assert_eq!(zoom_for(80, laptop), 0.8);
        assert_eq!(zoom_for(150, Some((800, 480))), 1.0);
        assert_eq!(zoom_for(150, None), 1.5);
    }
}
