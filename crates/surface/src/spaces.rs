//! The workspaces. Each screen has its own.

use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_output::WlOutput;
use wayland_client::{Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_group_handle_v1::{
    self as group, ExtWorkspaceGroupHandleV1 as Group,
};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::{
    self as handle, ExtWorkspaceHandleV1 as Handle, State as Flags,
};
use wayland_protocols::ext::workspace::v1::client::ext_workspace_manager_v1::{
    self as manager, ExtWorkspaceManagerV1 as Manager,
};

use crate::screens::ScreenId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpaceId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Space {
    pub id: SpaceId,
    pub screen: ScreenId,
    /// The first one of its screen has the number 1.
    pub number: u32,
    pub name: String,
    /// The screen shows it.
    pub active: bool,
    /// A window there calls for somebody.
    pub calls: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Spaces {
    manager: Option<Manager>,
    groups: Vec<(Group, Vec<Handle>, Option<ScreenId>)>,
    known: Vec<Known>,
    last: u32,
}

#[derive(Debug)]
struct Known {
    object: Handle,
    id: SpaceId,
    name: String,
    /// Where it is among the others of its screen.
    place: Vec<u32>,
    flags: Flags,
}

impl Spaces {
    pub(crate) fn follow<S>(&mut self, list: &GlobalList, handle: &QueueHandle<S>)
    where
        S: Dispatch<Manager, ()> + 'static,
    {
        if self.manager.is_none() {
            self.manager = list.bind(handle, 1..=1, ()).ok();
        }
    }

    /// One screen after the other, and there from the first to the last.
    pub(crate) fn all(&self) -> Vec<Space> {
        let mut all = Vec::new();
        for (_, members, screen) in &self.groups {
            let Some(screen) = *screen else { continue };
            let mut here: Vec<&Known> = self.known.iter().filter(|known| members.contains(&known.object)).collect();
            here.sort_by(|one, other| one.place.cmp(&other.place));
            all.extend((1..).zip(here).map(|(number, known)| Space {
                id: known.id,
                screen,
                number,
                name: known.name.clone(),
                active: known.flags.contains(Flags::Active),
                calls: known.flags.contains(Flags::Urgent),
            }));
        }
        all
    }

    pub(crate) fn go_to(&self, id: SpaceId) {
        if let (Some(manager), Some(known)) = (&self.manager, self.known.iter().find(|known| known.id == id)) {
            known.object.activate();
            manager.commit();
        }
    }

    /// Makes another one after the last one of this screen. What is asked for afterwards can already count on it.
    pub(crate) fn add(&self, screen: ScreenId) {
        let group = self.groups.iter().find(|(_, _, of)| *of == Some(screen)).map(|(group, ..)| group);
        if let (Some(manager), Some(group)) = (&self.manager, group) {
            group.create_workspace(String::new());
            manager.commit();
        }
    }

    /// Its windows go to the one before it.
    pub(crate) fn remove(&self, id: SpaceId) {
        if let (Some(manager), Some(known)) = (&self.manager, self.known.iter().find(|known| known.id == id)) {
            known.object.remove();
            manager.commit();
        }
    }

    /// Says whether something is new now.
    pub(crate) fn told(&mut self, event: manager::Event) -> bool {
        match event {
            manager::Event::WorkspaceGroup { workspace_group } => self.groups.push((workspace_group, Vec::new(), None)),
            manager::Event::Workspace { workspace } => {
                self.last += 1;
                self.known.push(Known {
                    object: workspace,
                    id: SpaceId(self.last),
                    name: String::new(),
                    place: Vec::new(),
                    flags: Flags::empty(),
                });
            }
            manager::Event::Done => return true,
            manager::Event::Finished => self.manager = None,
            _ => {}
        }
        false
    }

    pub(crate) fn told_group(&mut self, object: &Group, event: group::Event) {
        let Some(place) = self.groups.iter().position(|(group, ..)| group == object) else { return };
        let (_, members, screen) = &mut self.groups[place];
        let id_of = |output: &WlOutput| output.data::<ScreenId>().copied();
        match event {
            group::Event::OutputEnter { output } => *screen = id_of(&output),
            group::Event::OutputLeave { output } if *screen == id_of(&output) => *screen = None,
            group::Event::WorkspaceEnter { workspace } => members.push(workspace),
            group::Event::WorkspaceLeave { workspace } => members.retain(|member| *member != workspace),
            group::Event::Removed => self.groups.remove(place).0.destroy(),
            _ => {}
        }
    }

    pub(crate) fn told_space(&mut self, object: &Handle, event: handle::Event) {
        let Some(place) = self.known.iter().position(|known| known.object == *object) else { return };
        let known = &mut self.known[place];
        match event {
            handle::Event::Name { name } => known.name = name,
            handle::Event::Coordinates { coordinates } => {
                known.place = coordinates.as_chunks().0.iter().map(|one| u32::from_ne_bytes(*one)).collect();
            }
            handle::Event::State { state: WEnum::Value(flags) } => known.flags = flags,
            handle::Event::Removed => self.known.remove(place).object.destroy(),
            _ => {}
        }
    }
}
