//! Passes on what the window manager tells about windows and workspaces.

use wayland_client::{Connection, Dispatch, QueueHandle, event_created_child};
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

use crate::protocol::luminus_desktop_v1::{self as desktop, LuminusDesktopV1 as Desktop};
use crate::protocol::luminus_window_v1::{self as window, LuminusWindowV1 as Window};
use crate::state::{Event, State};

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
        if let desktop::Event::Window { id } = event {
            state.windows.add(id);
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
