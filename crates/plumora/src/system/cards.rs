//! The graphics cards of a computer with two of them: switcheroo-control.

use super::wires::{self, Service};
use crate::apps::App;
use zbus::blocking::Connection;
use zbus::zvariant::{Array, Dict, Value};

pub const SWITCH: Service =
    ["net.hadess.SwitcherooControl", "/net/hadess/SwitcherooControl", "net.hadess.SwitcherooControl"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    /// Whether it draws the desktop, and every program that asks for nothing else.
    pub is_usual: bool,
    /// What the surroundings of a program have to say so that this one draws it: `NAME=value`.
    environment: Vec<String>,
}

/// Which cards there are. A computer with one of them has none to choose from.
pub fn cards(bus: &Connection) -> Vec<Card> {
    let Some(facts) = wires::facts(bus, SWITCH) else { return Vec::new() };
    let all = facts.get("GPUs").map(|value| read(value)).unwrap_or_default();
    if all.len() > 1 { all } else { Vec::new() }
}

fn read(value: &Value) -> Vec<Card> {
    let Value::Array(all) = value else { return Vec::new() };
    all.iter()
        .take(8)
        .filter_map(|card| if let Value::Dict(card) = card { read_card(card) } else { None })
        .collect()
}

fn read_card(card: &Dict) -> Option<Card> {
    let name = card.get::<&str, &str>(&"Name").ok()??;
    let environment = card.get::<&str, Array>(&"Environment").ok()??;
    let words: Vec<&str> = environment.iter().filter_map(|word| word.downcast_ref::<&str>().ok()).collect();
    let pairs = words.as_chunks().0.iter().filter(|[name, _]| !name.is_empty() && !name.contains(['=', '-']));
    Some(Card {
        name: name.chars().filter(|c| !c.is_control()).take(120).collect(),
        is_usual: card.get::<&str, bool>(&"Default").ok().flatten() == Some(true),
        environment: pairs.map(|[name, value]| format!("{name}={value}")).collect(),
    })
}

/// The one for games: any other than that which draws the desktop.
pub fn fast_card(cards: &[Card]) -> Option<&Card> {
    cards.iter().find(|card| !card.is_usual && !card.environment.is_empty())
}

impl Card {
    /// The program, drawn by this card once it starts.
    pub fn with(&self, app: &App) -> App {
        let before = std::iter::once("env".to_string()).chain(self.environment.iter().cloned());
        let mut app = app.clone();
        app.command = before.chain(app.command).collect();
        app
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn card(name: &str, usual: bool, environment: &[&str]) -> HashMap<String, Value<'static>> {
        HashMap::from([
            ("Name".to_string(), Value::from(name.to_string())),
            ("Default".to_string(), usual.into()),
            (
                "Environment".to_string(),
                environment.iter().map(|word| word.to_string()).collect::<Vec<_>>().into(),
            ),
        ])
    }

    #[test]
    fn the_fast_card_is_the_other_one() {
        let usual = card("Intel UHD Graphics", true, &["DRI_PRIME", "pci-0000_00_02_0"]);
        let fast = card(
            "NVIDIA RTX",
            false,
            &["__NV_PRIME_RENDER_OFFLOAD", "1", "__GLX_VENDOR_LIBRARY_NAME", "nvidia", "x"],
        );
        let all = read(&Value::from(vec![usual, fast]));
        assert_eq!(
            all.iter().map(|card| (&card.name[..], card.is_usual)).collect::<Vec<_>>(),
            [("Intel UHD Graphics", true), ("NVIDIA RTX", false),]
        );
        let mut game = App::unknown("game", "Game", None);
        game.command = vec!["game".to_string(), "--full".to_string()];
        let words =
            ["env", "__NV_PRIME_RENDER_OFFLOAD=1", "__GLX_VENDOR_LIBRARY_NAME=nvidia", "game", "--full"];
        assert_eq!(fast_card(&all).unwrap().with(&game).command, words);
        assert_eq!(fast_card(&all[..1]), None);
        assert!(read(&Value::from(3)).is_empty() && read(&Value::from(vec![1, 2])).is_empty());
    }
}
