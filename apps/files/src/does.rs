//! Everything that somebody can want from the window, whether by a menu, a key or a button.

use std::path::PathBuf;

use plumora_deeds::Archive;
use plumora_look::settings::FileOrder as Order;

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Open,
    OpenInTab,
    OpenBeside,
    OpenWith,
    /// The folder of something that was found.
    ShowThere,
    Preview,
    Cut,
    Copy,
    Paste,
    CopyPath,
    Rename,
    Trash,
    /// For good.
    Erase,
    Restore,
    EmptyTrash,
    NewFolder,
    NewFile,
    All,
    Undo,
    Redo,
    Pack(Archive),
    Unpack,
    About,
    Again,
    Sort(Order),
    Turn,
    AsList(bool),
    Hidden,
    /// The preview beside the files.
    Aside,
    Side,
    TwoSides,
    OtherSide,
    /// To the other one of two sides.
    ToOther {
        moves: bool,
    },
    NewTab,
    CloseTab,
    NextTab {
        is_back: bool,
    },
    Search,
    Path,
    Back,
    On,
    Up,
    Go(PathBuf),
    GoTrash,
    Connect,
    /// One of the own commands.
    Command(usize),
    Commands,
    Terminal,
    /// What is chosen goes to a phone.
    Send,
    /// Shortcuts to what is chosen come onto the desktop.
    OnDesktop,
    /// Files of a phone come into the downloads.
    Receive,
    /// Another menu in the place of this one.
    Menu(Which),
    /// Of a drive, by its id.
    OpenDrive(String),
    LetGo(String),
    Window,
}

/// A menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// Of what is chosen, or of the folder itself if that is nothing.
    Main,
    More,
    Sort,
    Pack,
    Commands,
}
