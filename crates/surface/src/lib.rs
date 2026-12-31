//! Surfaces of Wayland, and the words with the window manager. A program opens layers on the screens, waits for what
//! happens to them, and draws into them with whatever it likes: [`Target`] is what a graphics card needs.

mod captures;
mod client;
mod clipboard;
mod combination;
mod coming;
mod copies;
mod desktop;
mod error;
mod frames;
mod globals;
mod keyboard;
mod layer;
mod lock;
mod monitors;
mod own;
mod passes;
mod pointer;
mod popup;
mod protocol;
mod screens;
mod spaces;
mod state;
mod target;
mod waiting;
mod warmth;
mod windows;

pub use captures::WindowPicture;
pub use client::Client;
pub use combination::Held;
pub use copies::{Copied, Copies, Happened};
pub use error::Error;
pub use frames::{Frame, FrameButton, FrameEvent, FrameId, FrameStyle, FrameTab, Frames, TitlePicture};
pub use keyboard::{Key, KeyEvent, Typing};
pub use layer::{Depth, Edges, Keys, Layer, LayerId, Look, SHADOW};
pub use monitors::{Mode, Monitor, monitors};
pub use own::{Deed, OwnWindow};
pub use plumora_base::Area;
pub use pointer::{Button, PointerEvent, Shape};
pub use popup::{Popup, Side};
pub use screens::{Screen, ScreenId};
pub use spaces::{Space, SpaceId};
pub use state::Event;
pub use target::Target;
pub use warmth::{DAY, Warmth};
pub use windows::{Can, Choosing, MenuWanted, Part, Window, WindowId, Wish};
