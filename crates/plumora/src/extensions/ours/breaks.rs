//! Reminds people to stand up.

use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// Without an update for so long, the computer was asleep, and nobody sat before it.
const AWAY: u64 = 300;
/// How often it is said again if nobody does it.
const AGAIN: u64 = 600;

#[derive(Default)]
pub(super) struct Breaks {
    /// When the last break ended, when it was looked last, and when it was said last. In seconds.
    since: u64,
    seen: u64,
    said: u64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

impl Breaks {
    fn at(&mut self, now: u64, about: &About, event: &Value) -> Vec<Value> {
        let is_done = event["type"] == "click" && event["id"] == "done";
        // The clock of the computer can also go back.
        if self.since == 0 || is_done || now < self.seen || now - self.seen > AWAY {
            (self.since, self.said) = (now, 0);
        }
        self.seen = now;
        let after = about.settings["after"].as_str().and_then(|text| text.parse::<u64>().ok()).unwrap_or(45);
        let past = (now - self.since) / 60;
        let is_due = past >= after;
        let mut all = Vec::new();
        if is_due && now - self.said >= AGAIN {
            self.said = now;
            let (title, text) = (about.say(Word::BreakNow), about.say(Word::BreakText));
            all.push(json!({ "type": "message", "title": title, "text": text }));
        }
        if is_done {
            all.push(json!({ "type": "close" }));
        }
        let part = past.min(after) as f64 / after.max(1) as f64;
        all.push(
            json!({ "type": "bar", "icon": "coffee", "progress": part, "hint": about.say(Word::Breaks) }),
        );
        let title = if is_due { about.say(Word::BreakNow) } else { about.say(Word::Breaks) };
        let minutes = format!("{past} / {after}");
        all.push(json!({ "type": "view", "title": title, "rows": [
            { "type": "value", "icon": "coffee", "text": minutes, "note": about.say(Word::Minutes) },
            { "type": "progress", "value": part },
            { "type": "text", "text": about.say(Word::BreakText), "color": "quiet" },
            { "type": "button", "id": "done", "icon": "check", "text": about.say(Word::BreakDone), "strong": true },
        ] }));
        all
    }
}

impl Own for Breaks {
    fn hear(&mut self, about: &About, event: &Value) -> Vec<Value> {
        match event["type"].as_str() {
            Some("hello" | "update" | "settings" | "click") => self.at(now(), about, event),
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
    use crate::extensions::talk::Said;

    #[test]
    fn it_says_it_once_and_then_again_later() {
        let mut own = Breaks::default();
        let about = super::super::tests::about(json!({ "after": "30" }));
        let mut messages = |minute: u64, event: Value| {
            let said = own.at(1_000_000 + minute * 60, &about, &event);
            said.iter()
                .filter(|said| matches!(Said::read(said.to_string().as_bytes()), Said::Message(..)))
                .count()
        };
        let update = json!({ "type": "update" });
        let told: Vec<u64> = (0..=60).filter(|minute| messages(*minute, update.clone()) > 0).collect();
        assert_eq!(told, [30, 40, 50, 60]);
        assert_eq!(messages(61, json!({ "type": "click", "id": "done" })), 0);
        assert_eq!((62..=90).filter(|minute| messages(*minute, update.clone()) > 0).count(), 0);
        // Whoever was away has had a break.
        assert_eq!(messages(200, update.clone()), 0);
        assert_eq!(messages(201, update), 0);
    }
}
