//! What changes, a line of JSON for each thing.

use std::io::Write;

use plumora_link::{State, Topic};
use plumora_settings::{ALL, Settings};
use serde_json::json;

use crate::daemon::talk;
use crate::failure::Failure;
use crate::setting::as_json;

pub fn show(out: &mut impl Write) -> Result<(), Failure> {
    let mut talk = talk()?;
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
