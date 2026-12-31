//! What several programs do with files: they get other names and places, they go into the trash, and old ones go for good.

mod moves;
mod old;
mod size;
#[cfg(test)]
mod testing;
mod trash;

pub use moves::{halves, is_name, make_folder, numbered, put};
pub use old::{Kind, Old, Places, Rules, clean, old};
pub use size::{shown, size_of};
pub use trash::{Trashed, restore, trash};
