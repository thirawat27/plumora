//! The graphics cards of a computer with two of them: switcheroo-control.

use super::wires::{self, Service};
use crate::dbus::Connection;
use zbus::{Array, Dict, Variant};

pub const SWITCH: Service =
    ["net.hadess.SwitcherooControl", "/net/hadess/SwitcherooControl", "net.hadess.SwitcherooControl"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    /// Whether it draws the desktop, and every program that asks for nothing else.
    pub is_usual: bool,
    /// Whether the service says that it is a strong one.
    is_strong: bool,
    /// What the surroundings of a program have to say so that this one draws it.
    pub environment: Vec<(String, String)>,
}

/// Which cards there are. A computer with one of them has none to choose from.
pub fn cards(bus: &Connection) -> Vec<Card> {
    let Some(facts) = wires::facts(bus, SWITCH) else { return Vec::new() };
    let all = facts.get("GPUs").map(|value| read(value)).unwrap_or_default();
    if all.len() > 1 { all } else { Vec::new() }
}

fn read(value: &Variant) -> Vec<Card> {
    let Variant::Array(all) = value else { return Vec::new() };
    all.iter()
        .take(8)
        .filter_map(|card| if let Variant::Dict(card) = card { read_card(card) } else { None })
        .collect()
}

fn read_card(card: &Dict) -> Option<Card> {
    let name = card.get::<&str, &str>(&"Name").ok()??;
    let environment = card.get::<&str, Array>(&"Environment").ok()??;
    let words: Vec<&str> = environment.iter().filter_map(|word| word.downcast_ref::<&str>().ok()).collect();
    let is_name = |name: &str| {
        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    let pairs = words.as_chunks().0.iter().filter(|[name, value]| is_name(name) && !value.contains('\0'));
    let is_so = |name: &str| card.get::<&str, bool>(&name).ok().flatten() == Some(true);
    Some(Card {
        name: name.chars().filter(|c| !c.is_control()).take(120).collect(),
        is_usual: is_so("Default"),
        is_strong: is_so("Discrete"),
        environment: pairs.map(|[name, value]| (name.to_string(), value.to_string())).collect(),
    })
}

/// The one for games: any other than that which draws the desktop, and best one that is strong.
pub fn fast_card(cards: &[Card]) -> Option<&Card> {
    let others = || cards.iter().filter(|card| !card.is_usual && !card.environment.is_empty());
    others().find(|card| card.is_strong).or_else(|| others().next())
}

/// A computer with a second card, for tests.
#[cfg(test)]
pub fn two() -> Vec<Card> {
    let usual = Card { name: "Intel".to_string(), is_usual: true, ..Card::default() };
    let environment = vec![("DRI_PRIME".to_string(), "1".to_string())];
    vec![usual, Card { name: "NVIDIA".to_string(), is_strong: true, environment, ..Card::default() }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn card(
        name: &str,
        [usual, strong]: [bool; 2],
        environment: &[&str],
    ) -> HashMap<String, Variant<'static>> {
        HashMap::from([
            ("Name".to_string(), Variant::from(name.to_string())),
            ("Default".to_string(), usual.into()),
            ("Discrete".to_string(), strong.into()),
            (
                "Environment".to_string(),
                environment.iter().map(|word| word.to_string()).collect::<Vec<_>>().into(),
            ),
        ])
    }

    fn found(cards: Vec<HashMap<String, Variant<'static>>>) -> Option<Vec<(String, String)>> {
        fast_card(&read(&Variant::from(cards))).map(|card| card.environment.clone())
    }

    #[test]
    fn the_fast_card_is_the_other_one() {
        let usual = card("Intel UHD Graphics", [true, false], &["DRI_PRIME", "pci-0000_00_02_0"]);
        let words = ["__NV_PRIME_RENDER_OFFLOAD", "1", "__GLX_VENDOR_LIBRARY_NAME", "nvidia", "x"];
        let all = read(&Variant::from(vec![usual, card("NVIDIA RTX", [false, false], &words)]));
        assert_eq!(
            all.iter().map(|card| (&card.name[..], card.is_usual)).collect::<Vec<_>>(),
            [("Intel UHD Graphics", true), ("NVIDIA RTX", false),]
        );
        let pairs = [("__NV_PRIME_RENDER_OFFLOAD", "1"), ("__GLX_VENDOR_LIBRARY_NAME", "nvidia")];
        let pairs = pairs.map(|(name, value)| (name.to_string(), value.to_string()));
        assert_eq!(fast_card(&all).unwrap().environment, pairs);
        assert_eq!(fast_card(&all[..1]), None);
        assert!(read(&Variant::from(3)).is_empty() && read(&Variant::from(vec![1, 2])).is_empty());
    }

    #[test]
    fn a_strong_card_comes_before_another_one() {
        let pair = |name: &str, value: &str| Some(vec![(name.to_string(), value.to_string())]);
        assert_eq!(found(vec![card("a", [true, false], &["DRI_PRIME", "0"])]), None);
        let three = vec![
            card("a", [false, false], &["DRI_PRIME", "1"]),
            card("b", [true, true], &["DRI_PRIME", "0"]),
            card("c", [false, true], &["DRI_PRIME", "2"]),
        ];
        assert_eq!(found(three), pair("DRI_PRIME", "2"));
    }

    #[test]
    fn nonsense_from_the_service_is_left_out() {
        for words in [&["A"][..], &[], &["", "x"], &["A=B", "x"], &["A", "x\0"]] {
            assert_eq!(found(vec![card("a", [false, true], words)]), None, "{words:?}");
        }
        let odd = HashMap::from([("Environment".to_string(), Variant::from(3))]);
        assert_eq!(found(vec![odd]), None);
    }
}
