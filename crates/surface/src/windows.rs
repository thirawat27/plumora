//! The windows, for what shows them. What a window is called comes from one protocol, and how it is
//! from our own; both name it with the same identifier.

use wayland_client::globals::GlobalList;
use wayland_client::{Dispatch, QueueHandle, WEnum};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::{
    self as listed, ExtForeignToplevelHandleV1 as Listed,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1 as List;

use crate::protocol::luminus_desktop_v1::LuminusDesktopV1;
use crate::protocol::luminus_window_v1::{self, Can as Cans, LuminusWindowV1, State as Flags};
use crate::screens::ScreenId;
use crate::times::{SINCE, ask};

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
    /// It lies in front of all windows that do not.
    pub on_top: bool,
    /// Only its title is seen.
    pub rolled: bool,
    /// It does not take part when the windows arrange themselves.
    pub loose: bool,
    pub can: Can,
    /// The name of its screen, or nothing while there is none.
    pub screen: String,
    /// The number of its workspace on that screen, from 1, or 0.
    pub space: u32,
}

/// What cannot be done with every window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    /// It can have other sizes.
    pub resize: bool,
    /// It has a title that would be left.
    pub roll: bool,
    /// The windows of its workspace arrange themselves.
    pub loosen: bool,
}

/// A part of the screen that a window can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// What somebody can want from a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// To see it, wherever it is.
    Use,
    Hide,
    /// To have it back where it was, without the keyboard.
    Show,
    Close,
    /// To have it as large as the screen beside the bars, or as before.
    Fill(bool),
    Fullscreen(bool),
    OnTop(bool),
    Everywhere(bool),
    Roll(bool),
    /// To put it aside, from where a key calls it on any workspace.
    Aside(bool),
    Loose(bool),
    Take(Part),
    /// To have it on the workspace with this number of its screen.
    ToSpace(u32),
    ToScreen(ScreenId),
    /// To move it with the arrow keys from now on.
    Move,
    /// To change its size with them.
    Resize,
}

/// Somebody wants the menu of a window, at a place of a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuWanted {
    pub window: WindowId,
    pub screen: ScreenId,
    pub at: (i32, i32),
}

/// From which windows somebody chooses while Alt is held.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choosing {
    /// The one that was used last comes first.
    pub windows: Vec<WindowId>,
    pub chosen: WindowId,
}

#[derive(Debug, Default)]
pub(crate) struct Windows {
    desktop: Option<LuminusDesktopV1>,
    /// Those that can be chosen, as far as they are told.
    coming: Vec<WindowId>,
    choosing: Option<Choosing>,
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
    can: Can,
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
        self.desktop = names.and_then(|_| list.bind(handle, 1..=SINCE, ())).ok();
    }

    pub(crate) fn ask_for_times(&self) {
        self.desktop.iter().for_each(ask);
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
                on_top: has(Flags::OnTop),
                rolled: has(Flags::Rolled),
                loose: has(Flags::Loose),
                can: known.can,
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

    /// `screen` is the name of the one that the wish is about.
    pub(crate) fn wish(&self, id: WindowId, wish: Wish, screen: Option<&str>) {
        // It may have been closed just now.
        let Some(known) = self.known.iter().find(|known| known.id == id) else { return };
        let set = |flag, on: bool| known.object.set(flag, u32::from(on));
        match wish {
            Wish::Use => known.object._use(),
            Wish::Hide => set(Flags::Hidden, true),
            Wish::Show => set(Flags::Hidden, false),
            Wish::Close => known.object.close(),
            Wish::Fill(on) => set(Flags::Filled, on),
            Wish::Fullscreen(on) => set(Flags::Fullscreen, on),
            Wish::OnTop(on) => set(Flags::OnTop, on),
            Wish::Everywhere(on) => set(Flags::Everywhere, on),
            Wish::Roll(on) => set(Flags::Rolled, on),
            Wish::Aside(on) => set(Flags::Aside, on),
            Wish::Loose(on) => set(Flags::Loose, on),
            Wish::Take(part) => known.object.take_side(sides(part)),
            Wish::ToSpace(number) => known.object.go_to_space(number),
            Wish::ToScreen(_) => screen.into_iter().for_each(|name| known.object.go_to_output(name.to_string())),
            Wish::Move => known.object._move(),
            Wish::Resize => known.object.resize(),
        }
    }

    pub(crate) fn id_of(&self, object: &LuminusWindowV1) -> Option<WindowId> {
        self.known.iter().find(|known| known.object == *object).map(|known| known.id)
    }

    pub(crate) fn choosing(&self) -> Option<&Choosing> {
        self.choosing.as_ref()
    }

    /// One of those that can be chosen. They count when the chosen one is told.
    pub(crate) fn can_choose(&mut self, object: &LuminusWindowV1) {
        self.coming.extend(self.id_of(object));
    }

    pub(crate) fn chosen(&mut self, object: &LuminusWindowV1) {
        let windows = std::mem::take(&mut self.coming);
        self.choosing = self.id_of(object).map(|chosen| Choosing { windows, chosen });
    }

    pub(crate) fn choice_end(&mut self) {
        (self.coming, self.choosing) = (Vec::new(), None);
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
            can: Can::default(),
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
            luminus_window_v1::Event::State { state: flags, can } => {
                // A newer window manager may know more.
                known.flags = match flags {
                    WEnum::Value(flags) => flags,
                    WEnum::Unknown(flags) => Flags::from_bits_truncate(flags),
                };
                let can = match can {
                    WEnum::Value(can) => can,
                    WEnum::Unknown(can) => Cans::from_bits_truncate(can),
                };
                let has = |what| can.contains(what);
                known.can = Can { resize: has(Cans::Resize), roll: has(Cans::Roll), loosen: has(Cans::Loosen) };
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

/// As the protocol counts them: 1 above, 2 below, 4 on the left, 8 on the right.
fn sides(part: Part) -> u32 {
    match part {
        Part::Top => 1,
        Part::Bottom => 2,
        Part::Left => 4,
        Part::Right => 8,
        Part::TopLeft => 1 | 4,
        Part::TopRight => 1 | 8,
        Part::BottomLeft => 2 | 4,
        Part::BottomRight => 2 | 8,
    }
}
