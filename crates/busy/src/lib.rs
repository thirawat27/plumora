//! What runs on the computer, how much each program needs of it, where it may run, and how warm it gets.

mod allowed;
mod end;
mod ledger;
mod part;
mod process;
mod rank;
mod reader;
mod sensors;
mod watch;
mod whole;
mod work;

pub use allowed::{allow, allowed, every_processor, is_ours, processors};
pub use end::{How, end};
pub use ledger::{Ledger, Spent};
pub use part::{percent, tenths};
pub use process::{Process, State};
pub use rank::{can_rank, first_allowed, rank};
pub use reader::{Need, Reader, Reading};
pub use sensors::{Fan, Flow, Heat, Place, Sensed, Sensors, Watts};
pub use watch::{Look, Watch};
pub use whole::Whole;
pub use work::{Of, Work, is_runner, works};
