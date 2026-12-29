//! The extensions that come with Plumora. They are programs like all others, run in the same room and use the
//! same door; only their words are those of the desktop. `plumora extension run weather` is one of them.

mod breaks;
mod weather;
mod world;

use super::manifest::Manifest;
use crate::words::{Language, Word};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// What one of them does with what it hears, and says to that.
trait Own {
    fn hear(&mut self, about: &About, event: &Value) -> Vec<Value>;
    /// Whether it can end until something happens again.
    fn is_done(&self) -> bool {
        false
    }
}

/// What all of them know from the first line.
struct About {
    language: Language,
    half_days: bool,
    data: PathBuf,
    settings: Value,
}

impl About {
    fn say(&self, word: Word) -> &'static str {
        self.language.say(word)
    }
}

/// Speaks with the desktop until that has nothing more to tell.
pub fn run(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut own: Box<dyn Own> = match name {
        "weather" => Box::<weather::Weather>::default(),
        "breaks" => Box::<breaks::Breaks>::default(),
        "world-time" => Box::<world::World>::default(),
        _ => return Err(format!("there is no extension {name}").into()),
    };
    let mut output = std::io::stdout().lock();
    writeln!(output, "{}", json!({ "plumora": super::VERSION }))?;
    let mut about =
        About { language: Language::new(0), half_days: false, data: PathBuf::new(), settings: Value::Null };
    for line in std::io::stdin().lock().lines() {
        let Ok(event) = serde_json::from_str::<Value>(&line?) else { continue };
        if event["type"] == "hello" {
            about.language = Language::from_locale(event["locale"].as_str().unwrap_or_default());
            about.half_days = event["half_days"] == true;
            // Without a room it has only the folder in which it is.
            let data = Path::new(event["data"].as_str().unwrap_or_default());
            let home = || std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
            about.data = if data.is_dir() { data.to_path_buf() } else { home() };
        }
        if event["settings"].is_object() {
            about.settings = event["settings"].clone();
        }
        for said in own.hear(&about, &event) {
            writeln!(output, "{said}")?;
        }
        output.flush()?;
        if own.is_done() {
            break;
        }
    }
    Ok(())
}

/// Puts the words of the desktop into the file of one of ours, which only knows English.
pub fn say_in(manifest: &mut Manifest, language: &Language) {
    let (name, text, labels): (Word, Word, &[(&str, Word)]) = match manifest.id.as_str() {
        "org.plumora.weather" => {
            (Word::Weather, Word::WeatherAbout, &[("town", Word::Town), ("fahrenheit", Word::Fahrenheit)])
        }
        "org.plumora.breaks" => (Word::Breaks, Word::BreaksAbout, &[("after", Word::BreakAfter)]),
        "org.plumora.world-time" => (Word::WorldTime, Word::WorldTimeAbout, &[("towns", Word::Towns)]),
        _ => return,
    };
    manifest.name = language.say(name).to_string();
    manifest.text = language.say(text).to_string();
    for setting in &mut manifest.settings {
        if let Some((_, word)) = labels.iter().find(|(name, _)| *name == setting.name) {
            setting.label = language.say(*word).to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::manifest;

    pub(super) fn about(settings: Value) -> About {
        let data = std::env::temp_dir().join(format!("plumora-ours-{}", std::process::id()));
        About { language: Language::new(0), half_days: false, data, settings }
    }

    /// What one says to an event, as the desktop understands it.
    pub(super) fn answer(
        own: &mut dyn Own,
        settings: Value,
        event: Value,
    ) -> Vec<crate::extensions::talk::Said> {
        let said = own.hear(&about(settings), &event);
        said.iter().map(|said| crate::extensions::talk::Said::read(said.to_string().as_bytes())).collect()
    }

    #[test]
    fn our_files_are_right() {
        const FILES: [(&str, &str); 3] = [
            (
                "weather",
                include_str!(
                    "../../../../files/usr/share/plumora/extensions/org.plumora.weather/extension.json"
                ),
            ),
            (
                "breaks",
                include_str!(
                    "../../../../files/usr/share/plumora/extensions/org.plumora.breaks/extension.json"
                ),
            ),
            (
                "world-time",
                include_str!(
                    "../../../../files/usr/share/plumora/extensions/org.plumora.world-time/extension.json"
                ),
            ),
        ];
        for (name, text) in FILES {
            let id = format!("org.plumora.{name}");
            let mut own = manifest::from_text(text, &["en"]).unwrap();
            assert_eq!(
                (own.id.as_str(), &own.run[..]),
                (id.as_str(), &["plumora", "extension", "run", name].map(String::from)[..])
            );
            // The words in the file are those of the desktop.
            let english = own.clone();
            say_in(&mut own, &Language::new(0));
            assert_eq!(own, english);
            say_in(&mut own, &Language::new(1));
            assert_ne!(own.name, english.name);
            assert!(
                own.settings.iter().zip(&english.settings).all(|(thai, english)| thai.label != english.label)
            );
        }
    }
}
