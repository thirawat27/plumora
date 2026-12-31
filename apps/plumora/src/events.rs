//! What changes, a line of JSON for each thing.

use std::io::Write;

use plumora_link::{State, Talk, Topic};
use plumora_settings::{ALL, Settings};
use serde_json::json;

use crate::failure::Failure;
use crate::setting::as_json;

pub fn show(out: &mut impl Write) -> Result<(), Failure> {
    let place = plumora_link::socket().map_err(Failure::Failed)?;
    let mut talk = Talk::begin(&place).map_err(|error| Failure::Failed(format!("no desktop answers: {error}")))?;
    talk.follow(&[Topic::Settings])?;
    let mut before: Option<Settings> = None;
    loop {
        let State::Settings(text) = talk.state()? else { continue };
        let now = Settings::read(&text);
        if let Some(before) = &before {
            for setting in ALL {
                let value = as_json(&now.shown(setting));
                if value != as_json(&before.shown(setting)) {
                    writeln!(out, "{}", json!({ "event": "setting", "name": setting.name(), "value": value }))?;
                    out.flush()?;
                }
            }
        }
        before = Some(now);
    }
}
