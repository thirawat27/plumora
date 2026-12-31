//! What the window manager cannot draw itself: the menu of a window, the windows from which somebody chooses with Alt
//! and Tab, and all windows and workspaces at a glance.

pub mod menu;
pub mod order;
pub mod overview;
mod overview_view;
mod plan;
mod sheet;
mod shelf;
pub mod switcher;

use alovira::{Color, Rect, TextStyle, Ui};
use plumora_look::layout;

/// Writes a line into the middle of a room.
fn write_centered(ui: &mut Ui, room: Rect, text: &str, style: &TextStyle, ink: Color) {
    let mut line = layout(ui, text, style, None);
    // One that got a width is written at its beginning, also when there is more room.
    if line.size.x > room.width() {
        line = layout(ui, text, style, Some(room.width().max(1.0)));
    }
    ui.painter().text_centered(room, &line, ink, 1.0);
}
