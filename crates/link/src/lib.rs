//! How the parts of the desktop talk with the daemon: lines of JSON through a socket that only the same person can reach.

mod follower;
mod message;
mod place;
mod talk;
mod wire;

pub use follower::Follower;
pub use message::{Act, Ask, State, Told, Topic, VERSION};
pub use place::socket;
pub use talk::Talk;
pub use wire::{Lines, line};
