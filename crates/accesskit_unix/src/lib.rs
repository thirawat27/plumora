//! Everything of `nexaccess_unix` with the name of `accesskit_unix`.

#![cfg(all(unix, not(any(target_vendor = "apple", target_os = "android"))))]

pub use nexaccess_unix::*;
