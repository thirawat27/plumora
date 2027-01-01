//! What all parts of Plumora share.

mod always;
mod bell;
mod complaint;
mod files;
pub mod inputs;
pub mod manager;
mod programs;
pub mod reader;
mod secret;
mod shape;
mod text;
mod tokens;
mod users;
mod waits;

pub use always::always;
pub use bell::{Bell, Heard, bell};
pub use complaint::complain;
pub use files::write_whole;
pub use programs::{place_of, prefix};
pub use secret::forget;
pub use shape::Area;
pub use text::{address_of, clean, clean_to, escaped, file_of, plain, unescaped};
pub use tokens::{has_token, is_token, keep_tokens, tokens};
pub use users::User;
pub use waits::wait_until;

/// Like `eprintln!`, but goes on when nobody reads it any more, such as after the terminal was closed or while the journal
/// starts anew. That one ends the program then.
#[macro_export]
macro_rules! complain {
    ($($words:tt)*) => {
        $crate::complain(::core::format_args!($($words)*))
    };
}
