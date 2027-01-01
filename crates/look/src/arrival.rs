//! How something comes on the screen: it grows a little and shows up, and is not there all at once.

use alovira::{Motion, Transform, Ui, Vec2, vec2};
use plumora_surface::{Area, Look};

/// So much smaller it begins.
const SMALLER: f32 = 0.06;
/// What lies behind something is blurred as soon as so much of it is seen.
const BLURS: f32 = 0.5;
/// Short enough that nobody waits for it, and long enough to be seen.
const COMES: Motion = Motion::new(0.3, 1.0);

/// How much of something is there, from 0 at its first picture to 1. With less motion it is there at once.
pub fn arrives(ui: &mut Ui, name: &str) -> f32 {
    let id = ui.name(name);
    let begun = id.with("begun");
    if !ui.ctx.get::<bool>(begun) {
        ui.ctx.set(begun, true);
        // The motion begins where it is told to be first.
        ui.ctx.animate(id, 0.0, COMES);
    }
    ui.ctx.animate(id, 1.0, COMES).clamp(0.0, 1.0)
}

/// Shows a panel that has just been opened. It grows around its own middle, wherever it lies in the area.
pub fn rise(ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> Look) -> Look {
    let there = arrives(ui, "rise");
    let id = ui.name("middle of what rises");
    let middle = ui.ctx.get::<Option<Vec2>>(id).unwrap_or_else(|| ui.area().center());
    let left = SMALLER * (1.0 - there);
    let grows = Transform::scale(1.0 - left).around(Vec2::ZERO).shifted((middle - ui.area().min) * left);
    let mut look = ui.faded(there, |ui| ui.transformed(grows, draw)).inner;
    if let Some(middle) = middle_of(&look.blurred) {
        ui.ctx.set(id, Some(middle));
    }
    if there < BLURS {
        look.blurred.clear();
    }
    look
}

fn middle_of(all: &[Area]) -> Option<Vec2> {
    let left = all.iter().map(|area| area.x).min()?;
    let top = all.iter().map(|area| area.y).min()?;
    let right = all.iter().map(|area| area.x + area.width).max()?;
    let bottom = all.iter().map(|area| area.y + area.height).max()?;
    Some(vec2((left + right) as f32, (top + bottom) as f32) * 0.5)
}

#[cfg(test)]
mod tests {
    use alovira::vec2;
    use plumora_surface::Area;

    use super::middle_of;

    #[test]
    fn a_panel_of_several_parts_has_one_middle() {
        assert_eq!(middle_of(&[]), None);
        let parts = [Area::new(110, 50, 80, 10), Area::new(100, 60, 100, 90)];
        assert_eq!(middle_of(&parts), Some(vec2(150.0, 100.0)));
    }
}
