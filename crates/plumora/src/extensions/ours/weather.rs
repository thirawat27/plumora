//! The weather in a town, from Open-Meteo.com. It needs no key there; its data is under CC BY 4.0, and using it
//! is free as long as nobody earns money with it. The view names the source, as the terms ask for.

use super::*;
use std::time::{Duration, SystemTime};

/// Nobody asks more often than that. The service computes a new forecast once an hour.
const FRESH: Duration = Duration::from_secs(25 * 60);
/// So old a forecast is still shown if there is no network.
const OLD: Duration = Duration::from_secs(12 * 3600);
const DAYS: usize = 5;
const SOURCE: &str = "https://open-meteo.com/";

#[derive(Default)]
pub(super) struct Weather {
    is_done: bool,
}

/// Where a town is, as the service knows it.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    name: String,
    /// With two digits behind the point: about a kilometre. Nobody has to know it better.
    at: (f64, f64),
}

/// Asks with what the system has. The address has only what is meant to be sent.
fn fetch(about: &About, address: &str) -> Result<Value, String> {
    let curl =
        ["--silent", "--fail", "--proto", "=https", "--max-time", "20", "--max-filesize", "1000000", address];
    let wget = ["--quiet", "--https-only", "--timeout=20", "--tries=1", "--output-document=-", address];
    let ask = |program: &str, words: &[&str]| std::process::Command::new(program).args(words).output();
    let answer = ask("curl", &curl).or_else(|_| ask("wget", &wget));
    let answer = answer.map_err(|_| format!("curl: {}", about.say(Word::Missing)))?;
    let read = answer.status.success().then(|| serde_json::from_slice(&answer.stdout).ok()).flatten();
    read.ok_or_else(|| format!("open-meteo.com: {}", about.say(Word::NotConnected)))
}

/// A text as a part of an address.
fn escape(text: &str) -> String {
    let letter = |byte: u8| match byte {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
        _ => format!("%{byte:02X}"),
    };
    text.bytes().map(letter).collect()
}

fn read_place(answer: &Value) -> Option<Place> {
    let first = &answer["results"][0];
    let round = |value: &Value| Some((value.as_f64()? * 100.0).round() / 100.0);
    let at = (round(&first["latitude"])?, round(&first["longitude"])?);
    let name = first["name"].as_str()?.chars().take(60).collect();
    (at.0.abs() <= 90.0 && at.1.abs() <= 180.0).then_some(Place { name, at })
}

/// A file that keeps an answer. It is asked again when it is too old, or when it is about something else.
fn kept(about: &About, name: &str, address: &str, fresh: Duration) -> Result<Value, String> {
    let file = about.data.join(name);
    let read = || {
        let since = file.metadata().and_then(|about| about.modified()).ok()?;
        let age = SystemTime::now().duration_since(since).unwrap_or_default();
        let kept: Value = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
        (kept["address"] == address).then(|| (age, kept["answer"].clone()))
    };
    let known = read();
    if let Some((age, answer)) = &known
        && *age < fresh
    {
        return Ok(answer.clone());
    }
    match fetch(about, address) {
        Ok(answer) => {
            let text = json!({ "address": address, "answer": answer }).to_string();
            if let Err(error) = std::fs::write(&file, text) {
                eprintln!("{}: {error}", file.display());
            }
            Ok(answer)
        }
        Err(error) => known.filter(|(age, _)| *age < OLD).map(|(_, answer)| answer).ok_or(error),
    }
}

/// The codes of the World Meteorological Organization.
fn sky(code: u64, is_day: bool) -> (&'static str, Word) {
    match code {
        0 | 1 if is_day => ("sun", Word::SkyClear),
        0 | 1 => ("moon", Word::SkyClear),
        2 => ("cloud-sun", Word::SkyPartly),
        45 | 48 => ("cloud-fog", Word::SkyFog),
        51..=67 | 80..=82 => ("cloud-rain", Word::SkyRain),
        71..=77 | 85 | 86 => ("cloud-snow", Word::SkySnow),
        95..=99 => ("cloud-lightning", Word::SkyStorm),
        _ => ("cloud", Word::SkyCloudy),
    }
}

fn show(about: &About, place: &Place, answer: &Value) -> Option<Vec<Value>> {
    let now = &answer["current"];
    let degrees = |value: &Value| Some(format!("{:.0}°", value.as_f64()?.round() + 0.0));
    let code = |value: &Value| value.as_u64().unwrap_or(3);
    let warm = degrees(&now["temperature_2m"])?;
    let (icon, word) = sky(code(&now["weather_code"]), now["is_day"] != 0);
    let unit = |name: &str| answer["current_units"][name].as_str().unwrap_or_default();
    let fact = |icon: &str, word: Word, name: &str| {
        let end = format!("{:.0} {}", now[name].as_f64().unwrap_or(0.0), unit(name));
        json!({ "type": "item", "icon": icon, "title": about.say(word), "end": end })
    };
    let daily = &answer["daily"];
    let day = |index: usize| {
        let (icon, word) = sky(code(&daily["weather_code"][index]), true);
        let (least, most) =
            (degrees(&daily["temperature_2m_min"][index])?, degrees(&daily["temperature_2m_max"][index])?);
        let weekday = weekday(daily["time"][index].as_str()?)?;
        let name = about.language.day(weekday).to_string();
        Some(json!({
            "type": "item", "icon": icon, "title": name, "text": about.say(word), "end": format!("{least}  {most}")
        }))
    };
    let days: Vec<Value> = (0..DAYS).filter_map(day).collect();
    let value = json!({ "type": "value", "icon": icon, "text": warm, "note": about.say(word) });
    let source = json!({
        "type": "item", "id": "source", "icon": "globe", "title": "Open-Meteo.com", "end": "CC BY 4.0"
    });
    let facts =
        [fact("wind", Word::Wind, "wind_speed_10m"), fact("drop", Word::Humidity, "relative_humidity_2m")];
    Some(vec![
        json!({ "type": "bar", "icon": icon, "text": warm, "hint": place.name }),
        json!({ "type": "view", "title": place.name, "rows": [
            value, { "type": "list", "rows": facts }, { "type": "list", "rows": days }, source
        ] }),
        json!({ "type": "desktop", "title": place.name, "rows": [value, { "type": "list", "rows": days }, source] }),
    ])
}

/// Of a date such as `2026-12-28`, from Monday.
fn weekday(date: &str) -> Option<usize> {
    let mut parts = date.split('-').map(|part| part.parse::<i64>());
    let (year, month, day) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    let is_date = (1..=9999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day);
    // The first of January 1970 was a Thursday.
    let from_then = |number: i64| (number - crate::dates::days(1970, 1, 1) + 3).rem_euclid(7) as usize;
    is_date.then(|| from_then(crate::dates::days(year, month as u32, day)))
}

/// Says that there is nothing to show, and why.
fn excuse(about: &About, why: &str) -> Vec<Value> {
    let title = about.say(Word::Weather);
    let rows = json!([{ "type": "text", "text": why, "color": "quiet" }]);
    vec![
        json!({ "type": "bar", "icon": "cloud", "hint": title }),
        json!({ "type": "view", "title": title, "rows": rows }),
        json!({ "type": "desktop", "title": title, "rows": rows }),
    ]
}

fn look(about: &About) -> Vec<Value> {
    let town = about.settings["town"].as_str().unwrap_or_default().trim();
    if town.is_empty() {
        return excuse(about, about.say(Word::TownMissing));
    }
    let code = about.language.code();
    let address = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&format=json&language={}",
        escape(town),
        escape(code)
    );
    let place = match kept(about, "place.json", &address, Duration::from_secs(90 * 86_400)) {
        Ok(answer) => read_place(&answer),
        Err(error) => return excuse(about, &error),
    };
    let Some(place) = place else {
        return excuse(about, &format!("{town}: {}", about.say(Word::NothingFound)));
    };
    let units = if about.settings["fahrenheit"] == true {
        "&temperature_unit=fahrenheit&wind_speed_unit=mph"
    } else {
        ""
    };
    let address = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}\
         &current=temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days={DAYS}{units}",
        place.at.0, place.at.1
    );
    match kept(about, "forecast.json", &address, FRESH) {
        Ok(answer) => show(about, &place, &answer).unwrap_or_else(|| excuse(about, "open-meteo.com: ?")),
        Err(error) => excuse(about, &error),
    }
}

impl Own for Weather {
    fn hear(&mut self, about: &About, event: &Value) -> Vec<Value> {
        match event["type"].as_str() {
            Some("hello" | "update" | "settings") => look(about),
            Some("click") if event["id"] == "source" => vec![json!({ "type": "open", "address": SOURCE })],
            _ => Vec::new(),
        }
    }

    fn is_done(&self) -> bool {
        self.is_done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::talk::Said;

    /// Cut from an answer of the service.
    const ANSWER: &str = r#"{"latitude":13.75,"longitude":100.5,"current_units":{"temperature_2m":"°C",
        "relative_humidity_2m":"%","wind_speed_10m":"km/h"},"current":{"time":"2026-12-28T09:00",
        "temperature_2m":27.4,"relative_humidity_2m":61,"weather_code":2,"wind_speed_10m":9.7,"is_day":1},
        "daily":{"time":["2026-12-28","2026-12-29"],"weather_code":[80,95],
        "temperature_2m_max":[32.1,31.0],"temperature_2m_min":[22.9,-0.4]}}"#;

    #[test]
    fn the_answer_becomes_rows() {
        let about = super::super::tests::about(json!({}));
        let place = Place { name: "Bangkok".to_string(), at: (13.75, 100.5) };
        let said = show(&about, &place, &serde_json::from_str(ANSWER).unwrap()).unwrap();
        let read = |said: &Value| Said::read(said.to_string().as_bytes());
        assert!(
            matches!(read(&said[0]), Said::Bar(Some(sign)) if sign.text == "27°" && sign.icon == "cloud-sun")
        );
        let text = said[1].to_string();
        assert!(!text.contains("-0°") && text.contains("Mon") && text.contains("Open-Meteo.com"), "{text}");
        assert!(matches!(read(&said[1]), Said::View(board) if board.rows.len() == 4));
        assert!(matches!(read(&said[2]), Said::Desktop(Some(_))));
        // Whatever the service says, nothing breaks.
        for broken in [
            "{}",
            "[]",
            r#"{"current":{"temperature_2m":"x"}}"#,
            r#"{"current":{"temperature_2m":1},"daily":7}"#,
        ] {
            _ = show(&about, &place, &serde_json::from_str(broken).unwrap());
        }
    }

    #[test]
    fn a_town_is_a_place() {
        let answer =
            json!({ "results": [{ "name": "Bangkok", "latitude": 13.754_12, "longitude": 100.501_4 }] });
        assert_eq!(read_place(&answer), Some(Place { name: "Bangkok".to_string(), at: (13.75, 100.5) }));
        for nothing in [
            json!({}),
            json!({ "results": [] }),
            json!({ "results": [{ "name": "x", "latitude": 1e9, "longitude": 0 }] }),
        ] {
            assert_eq!(read_place(&nothing), None);
        }
        assert_eq!(escape("São Paulo&x=1"), "S%C3%A3o%20Paulo%26x%3D1");
        assert_eq!(
            [weekday("2026-12-28"), weekday("1970-01-01"), weekday("2026-13-01"), weekday("x")],
            [Some(0), Some(3), None, None]
        );
    }

    #[test]
    fn without_a_town_nobody_is_asked() {
        let said = super::super::tests::answer(
            &mut Weather::default(),
            json!({ "town": " " }),
            json!({ "type": "hello" }),
        );
        assert!(matches!(&said[1], Said::View(board) if board.rows.len() == 1));
    }
}
