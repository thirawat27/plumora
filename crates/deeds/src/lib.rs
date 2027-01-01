//! What is done with files and folders: copying, moving, removing and giving names. The first rule is that no original is
//! ever lost, whatever happens in the middle: a file gets its name only when all of it is on the disk, nothing that is
//! there already is written over, and an original goes only after its copy was read back.

mod attributes;
mod data;
mod history;
mod job;
mod journal;
mod names;
mod one;
mod pack;
mod partner;
mod place;
mod remove;
mod take;
mod walk;
mod work;
mod worker;

pub use history::{Deed, Failure, History, Undone};
pub use job::{Item, Job, Kind, Report};
pub use journal::{Journal, Left, folder_of_journals, left};
pub use names::{Change, Pattern, Wrong, changes, give};
pub use pack::{Archive, Packer, Tools, archive_of, pack, unpack};
pub use partner::{Answer, Choice, Conflict, Control, Partner, Progress, Step, There, Trouble};
pub use remove::{remove, throw_away};
pub use walk::{Sum, sum};
pub use work::{resume, run};
