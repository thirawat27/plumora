//! Passes on what the window manager tells about windows and workspaces.

use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    self as listed, ExtForeignToplevelHandleV1 as Listed,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::{
    self as list, ExtForeignToplevelListV1 as List,
};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_group_handle_v1::{
    self as group, ExtWorkspaceGroupHandleV1 as Group,
};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{
    self as handle, ExtWorkspaceHandleV1 as Handle,
};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_manager_v1::{
    self as manager, ExtWorkspaceManagerV1 as Manager,
};

use wayland_protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1 as Sources;
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1 as Source;
use wayland_protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1 as Screens;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{
    self as frame, ExtImageCopyCaptureFrameV1 as Frame,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1 as Copies;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{
    self as session, ExtImageCopyCaptureSessionV1 as Session,
};

use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;

use crate::captures::Hears;
use crate::protocol::luminus_desktop_v1::{self as desktop, LuminusDesktopV1 as Desktop};
use crate::protocol::luminus_window_v1::{self as window, LuminusWindowV1 as Window};
use crate::state::{Event, State};
use crate::times::ScreenTimes;
use crate::windows::{MenuWanted, WindowId};

/// How Luminus calls the menu.
const MENU: &str = "launcher";

impl Dispatch<List, ()> for State {
    fn event(state: &mut Self, _: &List, event: list::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let list::Event::Toplevel { toplevel } = event {
            state.windows.add_named(toplevel);
        }
    }

    event_created_child!(State, List, [list::EVT_TOPLEVEL_OPCODE => (Listed, ())]);
}

impl Dispatch<Listed, ()> for State {
    fn event(state: &mut Self, object: &Listed, event: listed::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if state.windows.told_name(object, event) {
            state.events.push(Event::Windows);
        }
    }
}

impl Dispatch<Desktop, ()> for State {
    fn event(state: &mut Self, _: &Desktop, event: desktop::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            desktop::Event::Window { id } => state.windows.add(id),
            desktop::Event::Ask { action } if action == MENU => state.events.push(Event::Menu),
            desktop::Event::Ask { action } => state.events.push(Event::Asked(action)),
            desktop::Event::Menu { window, output, x, y } => {
                let screen = state.screens.known().find(|screen| screen.name == output).map(|screen| screen.id);
                if let (Some(window), Some(screen)) = (state.windows.id_of(&window), screen) {
                    state.events.push(Event::WindowMenu(MenuWanted { window, screen, at: (x, y) }));
                }
            }
            desktop::Event::CanChoose { window } => state.windows.can_choose(&window),
            desktop::Event::Chosen { window } => {
                state.windows.chosen(&window);
                state.events.push(Event::Choosing);
            }
            desktop::Event::ChoiceEnd => {
                state.windows.choice_end();
                state.events.push(Event::Choosing);
            }
            desktop::Event::Frames { output: screen, room, mean, longest, late, why, .. } => {
                state.times.told(ScreenTimes { screen, room, mean, longest, late, why });
            }
            desktop::Event::FramesDone => {
                state.times.done();
                state.events.push(Event::Times);
            }
        }
    }

    event_created_child!(State, Desktop, [desktop::EVT_WINDOW_OPCODE => (Window, ())]);
}

impl Dispatch<Window, ()> for State {
    fn event(state: &mut Self, object: &Window, event: window::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if state.windows.told(object, event) {
            state.events.push(Event::Windows);
        }
    }
}

impl Dispatch<Manager, ()> for State {
    fn event(state: &mut Self, _: &Manager, event: manager::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if state.spaces.told(event) {
            state.events.push(Event::Spaces);
        }
    }

    event_created_child!(State, Manager, [
        manager::EVT_WORKSPACE_GROUP_OPCODE => (Group, ()),
        manager::EVT_WORKSPACE_OPCODE => (Handle, ()),
    ]);
}

impl Dispatch<Group, ()> for State {
    fn event(state: &mut Self, object: &Group, event: group::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        state.spaces.told_group(object, event);
    }
}

impl Dispatch<Handle, ()> for State {
    fn event(state: &mut Self, object: &Handle, event: handle::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        state.spaces.told_space(object, event);
    }
}

impl Hears for State {}

impl Dispatch<Session, WindowId> for State {
    fn event(
        state: &mut Self,
        session: &Session,
        event: session::Event,
        _: &WindowId,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        state.captures.told(session, event, handle);
    }
}

impl Dispatch<Frame, WindowId> for State {
    fn event(
        state: &mut Self,
        frame: &Frame,
        event: frame::Event,
        window: &WindowId,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.captures.told_frame(frame, &event) {
            state.events.push(Event::Picture(*window));
        }
    }
}

delegate_noop!(State: ZwlrVirtualPointerManagerV1);
delegate_noop!(State: ZwlrVirtualPointerV1);
delegate_noop!(State: Sources);
delegate_noop!(State: Screens);
delegate_noop!(State: Source);
delegate_noop!(State: Copies);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: WlShmPool);
delegate_noop!(State: ignore WlBuffer);
