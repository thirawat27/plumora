//! The programs that are installed: what they are called, whose windows they are, their icons, and how they start.

mod changes;
mod entry;
mod exec;
mod files;
mod folders;
mod icons;
mod program;
mod start;
mod terminal;
mod theme;
mod usual;
mod window;

pub use changes::Changes;
pub use exec::Target;
pub use folders::Folders;
pub use icons::Icons;
pub use program::{Action, Program, installed};
pub use start::{Start, StartError};
pub use usual::{Defaults, Role};
pub use window::of_window;
