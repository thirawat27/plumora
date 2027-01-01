//! What changes when the computer comes into a Wi-Fi network that somebody knows, such as that of the office.

use toml_edit::{InlineTable, Value};

use crate::kinds::Kind;
use crate::setting::Setting;

pub static NETWORK_PLACES: Setting<Places> = Setting { name: "network.places", kind: Places };

/// What is missing stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetworkPlace {
    /// The name of the network, as people read it.
    pub network: String,
    /// In percent. 0 switches the sound off.
    pub volume: Option<u16>,
    /// The id of what plays the sound.
    pub output: Option<String>,
    /// The id of the usual printer.
    pub printer: Option<String>,
    /// The name of a set of programs.
    pub open: Option<String>,
    /// Whether nothing pops up.
    pub quiet: Option<bool>,
}

impl NetworkPlace {
    pub fn of(network: &str) -> Self {
        Self { network: network.into(), ..Self::default() }
    }

    /// Nothing changes there.
    pub fn is_empty(&self) -> bool {
        *self == Self::of(&self.network)
    }

    fn of_table(table: &InlineTable) -> Option<Self> {
        let known = ["network", "volume", "output", "printer", "open", "quiet"];
        if table.iter().any(|(name, _)| !known.contains(&name)) {
            return None;
        }
        // A value of another kind is a mistake, and not as good as none.
        let word = |name| match table.get(name) {
            None => Some(None),
            Some(value) => value.as_str().filter(|word| !word.is_empty()).map(|word| Some(word.to_string())),
        };
        let volume = match table.get("volume") {
            None => None,
            Some(value) => Some(value.as_integer().and_then(|it| u16::try_from(it).ok()).filter(|it| *it <= 100)?),
        };
        let quiet = match table.get("quiet") {
            None => None,
            Some(value) => Some(value.as_bool()?),
        };
        let network = word("network")??;
        Some(Self { network, volume, output: word("output")?, printer: word("printer")?, open: word("open")?, quiet })
    }

    fn to_table(&self) -> InlineTable {
        let mut table = InlineTable::new();
        table.insert("network", self.network.as_str().into());
        if let Some(volume) = self.volume {
            table.insert("volume", i64::from(volume).into());
        }
        for (name, word) in [("output", &self.output), ("printer", &self.printer), ("open", &self.open)] {
            if let Some(word) = word {
                table.insert(name, word.as_str().into());
            }
        }
        if let Some(quiet) = self.quiet {
            table.insert("quiet", quiet.into());
        }
        table
    }
}

/// Puts it in the place of the one for the same network, or behind the others. One that changes nothing goes.
pub fn keep_place(places: &mut Vec<NetworkPlace>, place: NetworkPlace) {
    match places.iter().position(|known| known.network == place.network) {
        Some(number) if place.is_empty() => drop(places.remove(number)),
        Some(number) => places[number] = place,
        None if place.is_empty() => {}
        None => places.push(place),
    }
}

/// One table for each network.
pub struct Places;

impl Kind for Places {
    type Is = Vec<NetworkPlace>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let mut places = Vec::new();
        for value in value.as_array()? {
            keep_place(&mut places, NetworkPlace::of_table(value.as_inline_table()?)?);
        }
        Some(places)
    }

    fn write(&self, is: &Self::Is) -> Value {
        is.iter().map(|place| Value::from(place.to_table())).collect::<toml_edit::Array>().into()
    }

    fn typed(&self, word: &str) -> Option<Self::Is> {
        self.read(&word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        "a list of networks with what changes there, such as [{ network = \"Office\", volume = 0, quiet = true }]"
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::{NetworkPlace, Places, keep_place};
    use crate::kinds::Kind;

    #[test]
    fn a_place_is_read_as_it_is_written() {
        let office = NetworkPlace {
            volume: Some(0),
            output: Some("alsa.\"a\"".into()),
            printer: Some("Laser".into()),
            open: Some("งาน".into()),
            quiet: Some(true),
            ..NetworkPlace::of("Office = \"2\"")
        };
        let mut places = vec![office.clone()];
        keep_place(&mut places, NetworkPlace { quiet: Some(false), ..NetworkPlace::of("Home") });
        assert_eq!(Places.typed(&Places.write(&places).to_string()), Some(places.clone()));
        keep_place(&mut places, NetworkPlace::of("Home"));
        keep_place(&mut places, NetworkPlace::of("Cafe"));
        assert_eq!(places, [office]);
    }

    #[test]
    fn a_mistake_is_not_taken_for_nothing() {
        for wrong in [
            "[{ volume = 0 }]",
            "[{ network = \"\", volume = 0 }]",
            "[{ network = \"a\", volume = 200 }]",
            "[{ network = \"a\", volume = \"off\" }]",
            "[{ network = \"a\", quiet = 1 }]",
            "[{ network = \"a\", sound = 1 }]",
            "[\"a\"]",
        ] {
            assert_eq!(Places.typed(wrong), None, "{wrong}");
        }
    }
}
