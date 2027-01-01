//! What a screen or a window looked like, and the layer that shows it.

use alovira::ImageId;
use plumora_look::Desktop;
use plumora_look::surface::{Depth, Edges, Keys, Layer, ScreenId};

use crate::picture::Picture;

const NAME: &str = "plumora-shot";

/// A layer over everything on this screen, also over the bars.
pub fn cover(screen: ScreenId, has_keys: bool) -> Layer {
    Layer {
        name: NAME,
        screen,
        depth: Depth::Overlay,
        edges: Edges { top: true, bottom: true, left: true, right: true },
        size: (0, 0),
        keeps: -1,
        keys: if has_keys { Keys::Always } else { Keys::Never },
    }
}

/// How a screen looked, or a window, which lies in the middle of its screen then.
pub struct Shot {
    pub screen: ScreenId,
    pub picture: Picture,
    pub is_window: bool,
    /// The same for the graphics card.
    pub image: Option<ImageId>,
}

/// How a program that wants something is called. The portal does not know all that are not in a container.
pub fn called<'a>(desktop: &'a Desktop, who: &'a str) -> &'a str {
    match desktop.programs.called(who) {
        Some(program) => program.name.as_str(),
        None if who.is_empty() => desktop.words.say("A program"),
        None => who,
    }
}
