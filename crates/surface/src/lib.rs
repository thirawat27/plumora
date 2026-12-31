//! Surfaces of Wayland, and the words with the window manager. A program opens layers on the screens, waits for what
//! happens to them, and draws into them with whatever it likes: [`Target`] is what a graphics card needs.

mod client;
mod error;
mod globals;
mod layer;
mod pointer;
mod screens;
mod state;
mod target;

pub use client::Client;
pub use error::Error;
pub use layer::{Depth, Edges, Layer, LayerId, Look};
pub use plumora_base::Area;
pub use pointer::{Button, PointerEvent, Shape};
pub use screens::{Screen, ScreenId};
pub use state::Event;
pub use target::Target;
