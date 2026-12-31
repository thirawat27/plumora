//! Our own words with the window manager, made from protocol/plumora-shell-v1.xml.
#![allow(unsafe_code, missing_docs, clippy::all, clippy::pedantic, reason = "it is generated")]

use wayland_client;
use wayland_client::protocol::*;

mod interfaces {
    use wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("../../protocol/plumora-shell-v1.xml");
}
use interfaces::*;

wayland_scanner::generate_client_code!("../../protocol/plumora-shell-v1.xml");
