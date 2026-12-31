//! The windows, for what shows them. What a window is called comes from one protocol, and how it is
//! from our own; both name it with the same identifier.

use wayland_client::globals::GlobalList;
use wayland_client::{Dispatch, QueueHandle, WEnum};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    self as listed, ExtForeignToplevelHandleV1 as Listed,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1 as List;

use crate::protocol::luminus_desktop_v1::LuminusDesktopV1;
use crate::protocol::luminus_window_v1::{self, LuminusWindowV1, State as Flags};

/// Never used again for another window, as long as the program runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WindowId(pub u32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub id: WindowId,
    pub title: String,
    /// The name of its program, as its file with the ending `.desktop` has it.
    pub program: String,
    /// It has the keyboard.
    pub active: bool,
    /// Somebody should look at it.
    pub calls: bool,
    /// It was put away.
    pub hidden: bool,
    /// It fills the screen beside the bars.
    pub filled: bool,
    pub fullscreen: bool,
    /// It was put aside, and belongs to no workspace until it is called.
    pub aside: bool,
    /// It is on all workspaces.
    pub everywhere: bool,
    /// The name of its screen, or nothing while there is none.
    pub screen: String,
    /// The number of its workspace on that screen, from 1, or 0.
    pub space: u32,
}

/// What somebody can want from a window on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// To see it, wherever it is.
    Use,
    Hide,
    /// To have it back where it was, without the keyboard.
    Show,
    Close,
}

#[derive(Debug, Default)]
pub(crate) struct Windows {
    desktop: Option<LuminusDesktopV1>,
    named: Vec<Named>,
    known: Vec<Known>,
    last: u32,
}

#[derive(Debug)]
struct Named {
    object: Listed,
    identifier: String,
    title: String,
    program: String,
    /// All of it is told.
    whole: bool,
}

#[derive(Debug)]
struct Known {
    object: LuminusWindowV1,
    identifier: String,
    id: WindowId,
    flags: Flags,
    screen: String,
    space: u32,
    whole: bool,
}

impl Windows {
    /// Nothing happens with a window manager that does not have both, and then there are no windows.
    pub(crate) fn follow<S>(&mut self, list: &GlobalList, handle: &QueueHandle<S>)
    where
        S: Dispatch<List, ()> + Dispatch<LuminusDesktopV1, ()> + 'static,
    {
        if self.desktop.is_some() {
            return;
        }
        let names = list.bind::<List, _, _>(handle, 1..=1, ());
        self.desktop = names.and_then(|_| list.bind(handle, 1..=1, ())).ok();
    }

    /// In the order in which they came.
    pub(crate) fn all(&self) -> impl Iterator<Item = Window> {
        self.known.iter().filter(|known| known.whole).filter_map(|known| {
            let named = self.named.iter().find(|named| named.whole && named.identifier == known.identifier)?;
            let has = |flag| known.flags.contains(flag);
            Some(Window {
                id: known.id,
                title: named.title.clone(),
                program: named.program.clone(),
                active: has(Flags::Active),
                calls: has(Flags::Calls),
                hidden: has(Flags::Hidden),
                filled: has(Flags::Filled),
                fullscreen: has(Flags::Fullscreen),
                aside: has(Flags::Aside),
                everywhere: has(Flags::Everywhere),
                screen: known.screen.clone(),
                space: known.space,
            })
        })
    }

    /// The name by which others know it.
    pub(crate) fn listed(&self, id: WindowId) -> Option<&Listed> {
        let known = self.known.iter().find(|known| known.id == id)?;
        self.named.iter().find(|named| named.identifier == known.identifier).map(|named| &named.object)
    }

    pub(crate) fn wish(&self, id: WindowId, wish: Wish) {
        // It may have been closed just now.
        let Some(known) = self.known.iter().find(|known| known.id == id) else { return };
        match wish {
            Wish::Use => known.object._use(),
            Wish::Hide => known.object.set(Flags::Hidden, 1),
            Wish::Show => known.object.set(Flags::Hidden, 0),
            Wish::Close => known.object.close(),
        }
    }

    pub(crate) fn add_named(&mut self, object: Listed) {
        let nothing = String::new;
        let (identifier, title, program) = (nothing(), nothing(), nothing());
        self.named.push(Named { object, identifier, title, program, whole: false });
    }

    /// Says whether something is new now.
    pub(crate) fn told_name(&mut self, object: &Listed, event: listed::Event) -> bool {
        let Some(place) = self.named.iter().position(|named| named.object == *object) else { return false };
        let named = &mut self.named[place];
        match event {
            listed::Event::Title { title } => named.title = title,
            listed::Event::AppId { app_id } => named.program = app_id,
            listed::Event::Identifier { identifier } => named.identifier = identifier,
            listed::Event::Done => {
                named.whole = true;
                return true;
            }
            listed::Event::Closed => {
                self.named.remove(place).object.destroy();
                return true;
            }
            _ => {}
        }
        false
    }

    pub(crate) fn add(&mut self, object: LuminusWindowV1) {
        self.last += 1;
        self.known.push(Known {
            object,
            identifier: String::new(),
            id: WindowId(self.last),
            flags: Flags::empty(),
            screen: String::new(),
            space: 0,
            whole: false,
        });
    }

    /// Says whether something is new now.
    pub(crate) fn told(&mut self, object: &LuminusWindowV1, event: luminus_window_v1::Event) -> bool {
        let Some(place) = self.known.iter().position(|known| known.object == *object) else { return false };
        let known = &mut self.known[place];
        match event {
            luminus_window_v1::Event::Identifier { identifier } => known.identifier = identifier,
            luminus_window_v1::Event::State { state: flags, .. } => {
                // A newer window manager may know more.
                known.flags = match flags {
                    WEnum::Value(flags) => flags,
                    WEnum::Unknown(flags) => Flags::from_bits_truncate(flags),
                };
            }
            luminus_window_v1::Event::Place { output, space } => (known.screen, known.space) = (output, space),
            luminus_window_v1::Event::Done => {
                known.whole = true;
                return true;
            }
            luminus_window_v1::Event::Gone => {
                self.known.remove(place).object.destroy();
                return true;
            }
        }
        false
    }
}
