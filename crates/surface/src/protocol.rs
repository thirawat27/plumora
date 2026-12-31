//! Our own words with the window manager, made from protocol/luminus-shell-v1.xml, a copy of the one in Luminus.
#![allow(unsafe_code, missing_docs, clippy::all, clippy::pedantic, reason = "it is generated")]

use wayland_client;
use wayland_client::protocol::*;

mod interfaces {
    use wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("../../protocol/luminus-shell-v1.xml");
}
use interfaces::*;

wayland_scanner::generate_client_code!("../../protocol/luminus-shell-v1.xml");
