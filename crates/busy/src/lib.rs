//! What runs on the computer, and how much each program needs of it.

mod end;
mod part;
mod process;
mod reader;
mod watch;
mod whole;
mod work;

pub use end::{How, end};
pub use part::{percent, tenths};
pub use process::Process;
pub use reader::{Need, Reader, Reading};
pub use watch::{Look, Watch};
pub use whole::Whole;
pub use work::{Of, Work, works};
