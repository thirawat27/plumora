//! What all parts of Plumora share.

mod always;
mod complaint;
mod files;
mod programs;
mod secret;
mod shape;
mod text;

pub use always::always;
pub use complaint::complain;
pub use files::write_whole;
pub use programs::{place_of, prefix};
pub use secret::forget;
pub use shape::Area;
pub use text::{clean, clean_to, file_of, plain};

/// Like `eprintln!`, but goes on when nobody reads it any more, such as after the terminal was closed or while the journal
/// starts anew. That one ends the program then.
#[macro_export]
macro_rules! complain {
    ($($words:tt)*) => {
        $crate::complain(::core::format_args!($($words)*))
    };
}
