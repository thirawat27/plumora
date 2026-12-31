//! Where new windows open, and the workspaces.

use toml_edit::Value;

use crate::kinds::{Choice, Kind, Lines, Number, Switch};
use crate::setting::Setting;

/// Where a window opens that has no place yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Middle,
    /// Where it covers the least of the others.
    Free,
    Pointer,
}

pub static PLACE: Setting<Choice<Place>> = Setting {
    name: "windows.place",
    kind: Choice(&[("middle", Place::Middle), ("free", Place::Free), ("pointer", Place::Pointer)]),
};

/// How many workspaces there are from the beginning.
pub static SPACES: Setting<Number> = Setting { name: "windows.spaces", kind: Number { usual: 4, least: 1, most: 12 } };

/// Whether they come when they are needed, and go when they are empty.
pub static OWN_SPACES: Setting<Switch> = Setting { name: "windows.own_spaces", kind: Switch(false) };

/// The names of workspaces, by their numbers.
pub static SPACE_NAMES: Setting<SpaceNames> = Setting { name: "windows.space_names", kind: SpaceNames };

/// More than so many workspaces no screen can have.
pub const MOST_SPACES: u32 = 32;

/// Lines such as `2 = Mail`, one for each workspace that has a name.
pub struct SpaceNames;

impl SpaceNames {
    /// Whether the window manager takes this as a name.
    pub fn can_be(name: &str) -> bool {
        const MOST: usize = 60;
        !name.is_empty() && name.len() <= MOST && !name.contains(',') && !name.contains(char::is_control)
    }
}

impl Kind for SpaceNames {
    type Is = Vec<(u32, String)>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let line = |(number, name): (String, String)| {
            let number = number.parse().ok().filter(|number| (1..=MOST_SPACES).contains(number))?;
            Self::can_be(&name).then_some((number, name))
        };
        Lines.read(value)?.into_iter().map(line).collect()
    }

    fn write(&self, is: &Self::Is) -> Value {
        Lines.write(&is.iter().map(|(number, name)| (number.to_string(), name.clone())).collect())
    }

    fn typed(&self, word: &str) -> Option<Self::Is> {
        self.read(&word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        "a list of numbers with names of up to 60 letters and no comma, such as [\"2 = Mail\"]".into()
    }
}
