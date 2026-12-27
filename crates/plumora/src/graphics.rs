//! The second graphics card of a computer that has two, as switcheroo-control knows it.

use std::collections::HashMap;
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

const SERVICE: &str = "net.hadess.SwitcherooControl";

/// The variables with which a program draws on the card that is not the usual one. Waits for the bus. Without
/// the service, or with one card, there are none.
pub fn other_card() -> Option<Vec<(String, String)>> {
    let bus = Builder::system().ok()?.method_timeout(Duration::from_secs(3)).build().ok()?;
    variables(&bus)
}

fn variables(bus: &Connection) -> Option<Vec<(String, String)>> {
    let service = Proxy::new(bus, SERVICE, "/net/hadess/SwitcherooControl", SERVICE).ok()?;
    choose(service.get_property("GPUs").ok()?)
}

/// The first card that is not the usual one: a strong one, if the service says which one is.
fn choose(cards: Vec<HashMap<String, OwnedValue>>) -> Option<Vec<(String, String)>> {
    let yes = |card: &HashMap<String, OwnedValue>, key: &str| {
        card.get(key).is_some_and(|value| bool::try_from(value).unwrap_or(false))
    };
    let others = || cards.iter().filter(|card| !yes(card, "Default"));
    let card = others().find(|card| yes(card, "Discrete")).or_else(|| others().next())?;
    let words: Vec<String> = card.get("Environment")?.try_clone().ok()?.try_into().ok()?;
    pairs(words)
}

/// A name and its value after each other.
fn pairs(words: Vec<String>) -> Option<Vec<(String, String)>> {
    let is_name = |name: &str| {
        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    let (pairs, _) = words.as_chunks::<2>();
    let pairs: Vec<_> = pairs
        .iter()
        .filter(|[name, value]| is_name(name) && !value.contains('\0'))
        .map(|[name, value]| (name.clone(), value.clone()))
        .collect();
    (!pairs.is_empty()).then_some(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn card(is_usual: bool, is_strong: bool, words: &[&str]) -> HashMap<String, OwnedValue> {
        let value = |value: Value| value.try_to_owned().unwrap();
        HashMap::from([
            ("Default".to_string(), value(is_usual.into())),
            ("Discrete".to_string(), value(is_strong.into())),
            ("Environment".to_string(), value(words.to_vec().into())),
        ])
    }

    #[test]
    fn the_other_card_is_found() {
        let pair = |name: &str, value: &str| Some(vec![(name.to_string(), value.to_string())]);
        assert_eq!(choose(Vec::new()), None);
        assert_eq!(choose(vec![card(true, false, &["DRI_PRIME", "0"])]), None);
        let two = vec![card(true, false, &["DRI_PRIME", "0"]), card(false, true, &["DRI_PRIME", "1"])];
        assert_eq!(choose(two), pair("DRI_PRIME", "1"));
        let three = vec![
            card(false, false, &["DRI_PRIME", "1"]),
            card(true, true, &["DRI_PRIME", "0"]),
            card(false, true, &["DRI_PRIME", "2"]),
        ];
        assert_eq!(choose(three), pair("DRI_PRIME", "2"));
    }

    #[test]
    fn nonsense_from_the_service_is_left_out() {
        assert_eq!(choose(vec![HashMap::new()]), None);
        for words in [&["A"][..], &[], &["", "x"], &["A=B", "x"], &["A", "x\0"]] {
            assert_eq!(choose(vec![card(false, true, words)]), None, "{words:?}");
        }
        let odd = HashMap::from([("Environment".to_string(), Value::from(3).try_to_owned().unwrap())]);
        assert_eq!(choose(vec![odd]), None);
    }
}
