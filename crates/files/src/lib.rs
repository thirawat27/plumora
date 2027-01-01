//! What several programs do with files: they get other names and places, they go into the trash, and old ones go for good.

mod disks;
mod ears;
mod lying;
mod mounts;
mod moves;
mod names;
mod old;
mod size;
#[cfg(test)]
mod testing;
mod trash;

pub use disks::{Disk, disks};
pub use ears::Ears;
pub use lying::{Lying, lying, trashes};
pub use mounts::{Mount, distant, mounts};
pub use moves::{are_on_one_disk, halves, is_name, make_folder, numbered, put};
pub use names::{as_people_read, parts, title};
pub use old::{Kind, Old, Places, Rules, clean, old};
pub use size::{shown, size_of};
pub use trash::{Trashed, restore, trash};
