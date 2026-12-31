//! The programs that are installed: what they are called, whose windows they are, their icons, and how they start.

mod changes;
mod choose;
mod command;
mod edit;
mod entry;
mod exec;
mod files;
mod folders;
mod icons;
mod kinds;
mod own;
mod program;
mod sessions;
mod start;
mod startup;
mod terminal;
mod theme;
mod usual;
mod window;

pub use changes::Changes;
pub use choose::{choose, choose_kind};
pub use command::{can_run, commands, run_line};
pub use edit::Edit;
pub use exec::Target;
pub use files::text_of;
pub use folders::{Folders, home};
pub use icons::Icons;
pub use icons::themes;
pub use kinds::{Kind, kinds};
pub use own::{named_folder, own_folder};
pub use program::{Action, Program, installed};
pub use sessions::{Session, sessions};
pub use start::{Start, StartError, open, run};
pub use startup::{Startup, add_startup, startup};
pub use usual::{Defaults, Role};
pub use window::of_window;
