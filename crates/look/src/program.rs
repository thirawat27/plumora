//! What each program of the desktop is for the loop that runs it.

use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::time::Instant;

use alovira::Ui;
use plumora_link::{State, Topic};
use plumora_surface::{Brought, Carried, CarryEvent, Client, Layer, Look, MenuWanted, OwnWindow};

use crate::desktop::Desktop;
use crate::window::Popup;

/// What only the window manager can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Copies files for other programs, as after Ctrl+C.
    Copy(Vec<PathBuf>),
    /// Whoever pastes these takes them from where they are.
    Cut(Vec<PathBuf>),
    /// Those that were cut have gone to another place.
    EndCut,
    CopyText(String),
    /// Files that were copied or cut anywhere come to [`pasted`](Program::pasted).
    Paste,
    /// Lets files follow the pointer or the finger that is down.
    Carry(Carried),
}

/// What is on the screens, and how it looks.
pub trait Program {
    /// The layers that belong on the screens now.
    fn layers(&self, _: &Desktop) -> Vec<Layer> {
        Vec::new()
    }

    /// Draws a layer and says what it is like for the window manager.
    fn draw(&mut self, _: &Layer, _: &mut Ui, _: &mut Desktop) -> Look {
        Look::default()
    }

    /// The ordinary window that it has. The program ends when somebody closes it. Only its title can change later.
    fn window(&self, _: &Desktop) -> Option<OwnWindow> {
        None
    }

    /// Draws what is in it, in all of its area. At its top lie its [buttons](crate::Buttons).
    fn draw_window(&mut self, _: &mut Ui, _: &mut Desktop) {}

    /// Whether somebody is to press the keys for something now. Then none of them does anything else.
    fn wants_keys(&self) -> bool {
        false
    }

    /// Those that were pressed, such as `super+shift+left`.
    fn keys(&mut self, _: &str) {}

    /// How much larger everything on a layer is than usual.
    fn zoom(&self, _: &Layer, _: &Desktop) -> f32 {
        1.0
    }

    /// Whether it locks the screens as it begins. Then its layers are those of [`Depth::Lock`](plumora_surface::Depth), and
    /// only [`unlock`](Desktop::unlock) shows everything again and ends it.
    fn locks(&self) -> bool {
        false
    }

    /// Nobody sees anything else any more.
    fn locked(&mut self) {}

    /// Whether it has to know the windows and the workspaces.
    fn follows_windows(&self) -> bool {
        false
    }

    /// Whether it asks the window manager how long its pictures take while somebody wants to know that. One program is
    /// enough, and it has to follow the windows.
    fn asks_for_times(&self) -> bool {
        false
    }

    /// Whether something else may be seen after a change of the windows or a key. One with a large picture that has nothing
    /// to do with them is not drawn again for that. Layers that come are drawn all the same.
    fn shows_change(&self, _: &Desktop) -> bool {
        true
    }

    /// A window or a workspace has come, has changed or has gone, also while nothing is on the screen.
    fn see_windows(&mut self, _: &mut Desktop) {}

    /// What is open beside a layer now, such as a menu.
    fn popup(&self) -> Option<Popup> {
        None
    }

    /// Draws that popup, whose size is its own.
    fn draw_popup(&mut self, _: &mut Ui, _: &mut Desktop) -> Look {
        Look::default()
    }

    /// Somebody has clicked beside it, or its layer has gone.
    fn popup_closed(&mut self) {}

    /// What the daemon tells has to be known now, beside the settings.
    fn topics(&self) -> &[Topic] {
        &[]
    }

    /// Something of that is new. Everything is drawn again after it.
    fn hear(&mut self, _: State, _: &mut Desktop) {}

    /// Somebody wants the menu, or no longer. Only a program that follows the windows hears it.
    fn ask_for_menu(&mut self, _: &mut Desktop) {}

    /// When it ends because nobody needs it, for the session to start a fresh one. That one takes less memory.
    fn rests(&self, _: &Desktop) -> Option<Instant> {
        None
    }

    /// Whether somebody is done with it.
    fn is_done(&self) -> bool {
        false
    }

    /// Somebody wants the menu of a window. Many hear it, and one of them shows it.
    fn ask_for_window_menu(&mut self, _: MenuWanted, _: &mut Desktop) {}

    /// Whether one of its layers shows windows small now, and not only a popup.
    fn shows_windows(&self, _: &Desktop) -> bool {
        false
    }

    /// A key asks for something else, by its name. Many hear it, and only one of them knows it.
    fn ask_for(&mut self, _: &str, _: &mut Desktop) {}

    /// What the window manager has to do for it after a picture. It is asked once after each.
    fn asks(&mut self) -> Option<Ask> {
        None
    }

    /// Somebody writes in any program from now on, or no longer. Only after
    /// [`follow_writing`](Desktop::follow_writing).
    fn writes(&mut self, _: bool, _: &mut Desktop) {}

    /// About the files that it carries, or that lie over its layer.
    fn carried(&mut self, _: &Layer, _: CarryEvent, _: &mut Desktop) {}

    /// The same for its window.
    fn carried_in_window(&mut self, _: CarryEvent, _: &mut Desktop) {}

    /// Whether other programs can let go files over it.
    fn takes_files(&self) -> bool {
        false
    }

    /// Whether other programs can let go files, texts and pictures over this layer.
    fn takes_everything(&self, _: &Layer) -> bool {
        false
    }

    fn brought(&mut self, _: Brought, _: &mut Desktop) {}

    /// The files that it has asked for, and whether they are to go from where they are.
    fn pasted(&mut self, _: Vec<PathBuf>, _: bool, _: &mut Desktop) {}

    /// Something else that it waits for, beside the window manager and the daemon.
    fn bell(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    /// The same for a program that waits for several.
    fn bells(&self) -> Vec<BorrowedFd<'_>> {
        self.bell().into_iter().collect()
    }

    /// Hears what that has to tell. Everything is drawn again if it says that something is new.
    fn listen(&mut self, _: &mut Desktop) -> bool {
        false
    }
}

/// When it rests. What was copied in it would go with it.
pub(crate) fn rests(client: &Client, desktop: &Desktop, program: &mut impl Program) -> Option<Instant> {
    program.rests(desktop).filter(|_| !client.has_copied())
}
