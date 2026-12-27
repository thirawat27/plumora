//! The time in other towns, from the files of the system.

use super::*;
use crate::shell::Now;
use crate::things::name_of_zone;

/// More towns than this fit nowhere.
const MOST: usize = 8;

#[derive(Default)]
pub(super) struct World;

/// The zones for what somebody has typed: those whose town begins with it, and then those that have it inside.
fn find(zones: &[String], wanted: &str, most: usize) -> Vec<String> {
    let wanted = wanted.trim().to_lowercase();
    if wanted.chars().count() < 3 {
        return Vec::new();
    }
    let town = |zone: &&String| name_of_zone(zone).to_lowercase();
    let first = zones.iter().filter(|zone| town(zone).starts_with(&wanted));
    let others = zones.iter().filter(|zone| !town(zone).starts_with(&wanted) && town(zone).contains(&wanted));
    first.chain(others).take(most).cloned().collect()
}

/// What stands after "time" or before it, or all of it.
fn town_in(text: &str) -> &str {
    let text = text.trim();
    let is_time = |word: &str| word.eq_ignore_ascii_case("time");
    match (text.split_once(' '), text.rsplit_once(' ')) {
        (Some((first, rest)), _) if is_time(first) => rest.trim_start().trim_start_matches("in "),
        (_, Some((rest, last))) if is_time(last) => rest,
        _ => text,
    }
}

/// The name of a town, its time, and the day if that is another one.
fn time_in(zone: &str, about: &About) -> Option<(String, String, String)> {
    let (now, here) = (Now::in_zone(crate::system::offset_of(zone)?), Now::read());
    let day = if now.number() == here.number() { "" } else { about.language.day(now.weekday()) };
    Some((name_of_zone(zone), now.time(about.half_days), day.to_string()))
}

impl Own for World {
    fn hear(&mut self, about: &About, event: &Value) -> Vec<Value> {
        let zones = crate::system::zones();
        match event["type"].as_str() {
            Some("search") => {
                let found = find(&zones, town_in(event["text"].as_str().unwrap_or_default()), 3);
                let result = |zone: &String| {
                    let (town, time, day) = time_in(zone, about)?;
                    let title = format!("{town}  {time}");
                    Some(json!({ "id": zone, "icon": "globe-clock", "title": title, "text": day }))
                };
                let results: Vec<Value> = found.iter().filter_map(result).collect();
                vec![json!({ "type": "results", "number": event["number"], "results": results })]
            }
            Some("hello" | "update" | "settings" | "opened") => {
                let towns = about.settings["towns"].as_str().unwrap_or_default().split(',');
                let towns = towns.filter_map(|town| find(&zones, town, 1).pop()).take(MOST);
                let row = |zone: String| {
                    let (town, time, day) = time_in(&zone, about)?;
                    Some(json!({ "type": "item", "icon": "clock", "title": town, "text": day, "end": time }))
                };
                let rows: Vec<Value> = towns.filter_map(row).collect();
                let hint = about.say(Word::WorldTime);
                vec![
                    json!({ "type": "bar", "icon": "globe-clock", "hint": hint }),
                    json!({ "type": "view", "title": hint, "rows": rows }),
                    json!({ "type": "desktop", "title": hint, "rows": rows }),
                ]
            }
            _ => Vec::new(),
        }
    }

    fn is_done(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towns_are_found_by_their_names() {
        let zones = ["America/New_York", "Asia/Bangkok", "Asia/Tokyo", "Europe/Paris"].map(String::from);
        assert_eq!(find(&zones, town_in("time tokyo"), 3), ["Asia/Tokyo"]);
        assert_eq!(find(&zones, town_in("new york time"), 3), ["America/New_York"]);
        assert_eq!(find(&zones, town_in("time in Paris"), 3), ["Europe/Paris"]);
        assert_eq!(find(&zones, "york", 3), ["America/New_York"]);
        assert!(find(&zones, "to", 3).is_empty() && find(&zones, town_in("time"), 3).is_empty());
    }
}
