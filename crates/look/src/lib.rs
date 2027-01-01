//! What Plumora looks like: its colors, its pictures and its layers on the screen, drawn with Alovira.

mod access;
mod arrival;
mod arrows;
mod asked;
mod backdrop;
mod buttons;
mod canvas;
mod carried;
mod chosen;
pub mod corner;
mod desktop;
pub mod door;
mod door_keys;
mod field;
pub mod files;
mod graphics;
mod heard;
mod inputs;
mod installed;
mod keypad;
mod late;
mod light;
mod mend;
mod menu;
mod name;
mod one_of;
mod opens;
mod paper;
mod parts;
mod photos;
mod pictures;
mod previews;
mod program;
mod rolls;
mod ruled;
mod shown;
mod stage;
mod text;
mod theme;
mod themed;
mod tips;
mod told;
mod video_styles;
mod widgets;
mod window;
mod xpm;

pub use arrival::{arrives, rise, turn};
pub use arrows::{follow_arrows, spot};
pub use backdrop::Backdrop;
pub use buttons::Buttons;
pub use canvas::{Canvas, Image};
pub use carried::carried;
pub use chosen::Chosen;
pub use desktop::{Desktop, hours, second_calendar, space_name};
pub use door_keys::{DoorKeys, KEYBOARD};
pub use field::Field;
pub use installed::{OTHER_CARD, Programs, start};
pub use keypad::{ABOVE, Keypad};
pub use light::Light;
pub use mend::Mender;
pub use menu::{Answer, Before, Choice, Item, Menu, arrow};
pub use name::shortened;
pub use one_of::{one_of, one_of_said};
pub use opens::{open_drawing, open_folder, open_settings, open_tasks};
pub use parts::{around, button, card, edge, edged, ground, mark, panel};
pub use photos::{Photos, Seen};
pub use pictures::{
    Icon, PROGRAM, Picture, icon_pixels, png, portrait, show_cover, show_face, show_icon, show_picture, show_sign,
};
pub use plumora_link as link;
pub use plumora_programs as programs;
pub use plumora_settings as settings;
pub use plumora_surface as surface;
pub use plumora_words as words;
pub use previews::{Small, show_window};
pub use program::{Ask, Program};
pub use rolls::rolls;
pub use ruled::{RULED_HIGH, ruled};
pub use stage::{run, run_on};
pub use text::{layout, layout_line};
pub use theme::{CALLS, GROUND, TitleColors, accent_colors, theme, title_colors};
pub use tips::Tips;
pub use told::{told, told_choice, told_heading, told_text};
pub use video_styles::{VIDEO_STYLES_HIGH, video_styles};
pub use window::Popup;

/// A drawing of the folder `assets`, by its folder in there and its name. Only for crates in `apps`.
#[macro_export]
macro_rules! picture {
    ($folder:literal, $name:literal) => {
        $crate::Picture {
            name: $name,
            svg: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/", $folder, "/", $name, ".svg")),
        }
    };
}
