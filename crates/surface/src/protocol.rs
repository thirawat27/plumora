//! The words that no crate has: our own with the window manager, made from protocol/luminus-shell.xml, a copy of the one in
//! Luminus, and those of a keyboard on the screen, copies of what others have written.
#![allow(unsafe_code, missing_docs, clippy::all, clippy::pedantic, reason = "it is generated")]

use wayland_client;
use wayland_client::protocol::*;

mod interfaces {
    use wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("../../protocol/luminus-shell.xml");
}
use interfaces::*;

wayland_scanner::generate_client_code!("../../protocol/luminus-shell.xml");

/// Presses keys for other programs.
pub(crate) mod typing {
    use wayland_client;
    use wayland_client::protocol::*;

    mod interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("../../protocol/virtual-keyboard-unstable-v1.xml");
    }
    use interfaces::*;

    wayland_scanner::generate_client_code!("../../protocol/virtual-keyboard-unstable-v1.xml");
}

/// Knows where somebody writes.
pub(crate) mod writing {
    use wayland_client;
    use wayland_client::protocol::*;
    use wayland_protocols::wp::text_input::zv3::client::*;

    mod interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("../../protocol/input-method-unstable-v2.xml");
    }
    use interfaces::*;

    wayland_scanner::generate_client_code!("../../protocol/input-method-unstable-v2.xml");
}
