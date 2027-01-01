//! The shelf for files, pictures and texts on their way.

use crate::kinds::Choice;
use crate::setting::Setting;

/// At which edge of the screens it lies, and whether it comes when somebody pulls something there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfEdge {
    Left,
    Right,
    /// Only a key and the command open it, at the right edge.
    Never,
}

pub static SHELF_EDGE: Setting<Choice<ShelfEdge>> = Setting {
    name: "shelf.edge",
    kind: Choice(&[("left", ShelfEdge::Left), ("right", ShelfEdge::Right), ("never", ShelfEdge::Never)]),
};
