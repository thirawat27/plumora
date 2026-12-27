//! Extensions: programs in a closed room that say in lines of JSON what they want to show. See
//! docs/extensions.md for those who write one. Nothing here draws, and nothing that they say is trusted.

pub mod install;
pub mod manifest;
pub mod ours;
pub mod run;
pub mod talk;

use crate::words::Language;
use manifest::{Manifest, Right};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The number in the first line. It changes only when an old extension would no longer be understood.
pub const VERSION: u64 = 1;

/// Those that come with the desktop. Only the system can write there.
const OURS: &str = "/usr/share/plumora/extensions";

/// An extension that is there, whether it is on or not.
#[derive(Clone, Debug)]
pub struct Installed {
    pub id: String,
    pub folder: PathBuf,
    pub is_ours: bool,
    /// What its file says, or what is wrong with it.
    pub manifest: Result<Manifest, String>,
}

/// What the person has chosen about one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub on: bool,
    pub allowed: Vec<Right>,
    pub settings: BTreeMap<String, Value>,
}

/// The folder for those of the person.
pub fn own_folder() -> Option<PathBuf> {
    data_home().map(|folder| folder.join("plumora/extensions"))
}

/// Whether one that comes with the desktop is called like this.
pub fn is_name_of_ours(id: &str) -> bool {
    manifest::is_id(id) && Path::new(OURS).join(id).is_dir()
}

/// What an extension keeps for itself.
pub fn data_folder(id: &str) -> Option<PathBuf> {
    data_home().map(|folder| folder.join("plumora/extension-data").join(id))
}

fn data_home() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))
}

/// All that are there. One of the person comes before one of ours with the same name.
pub fn installed(language: &Language) -> Vec<Installed> {
    let mut all: Vec<Installed> = Vec::new();
    for (folder, is_ours) in [(own_folder(), false), (Some(PathBuf::from(OURS)), true)] {
        let entries = folder.and_then(|folder| folder.read_dir().ok()).into_iter().flatten().flatten();
        for entry in entries {
            let id = entry.file_name().to_string_lossy().into_owned();
            // A link would lead to files that somebody else changes.
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder && manifest::is_id(&id) && all.iter().all(|known| known.id != id) {
                all.push(read(&entry.path(), id, is_ours, language));
            }
        }
    }
    all.sort_by_cached_key(|one| (one.is_ours, crate::apps::dictionary(one.name())));
    all
}

/// A line for each of them, for people and for programs.
pub fn list(language: &Language) -> String {
    let choices = crate::shell::kept("extensions").map(|text| read_choices(&text)).unwrap_or_default();
    let line = |one: &Installed| {
        let state = match &one.manifest {
            Err(error) => error.as_str(),
            Ok(_) => match choices.get(&one.id).filter(|choice| choice.on) {
                None => "off",
                Some(choice) if one.asks_for(choice).is_empty() => "on",
                Some(_) => "asks for more",
            },
        };
        format!("{}\t{}\t{state}\n", one.id, one.name())
    };
    installed(language).iter().map(line).collect()
}

fn read(folder: &Path, id: String, is_ours: bool, language: &Language) -> Installed {
    let manifest = manifest::read(folder, &language.keys()).and_then(|manifest| {
        let fits = manifest.id == id;
        if fits { Ok(manifest) } else { Err(format!("its folder has to be called {}", manifest.id)) }
    });
    let mut manifest = manifest;
    if let (true, Ok(manifest)) = (is_ours, &mut manifest) {
        ours::say_in(manifest, language);
    }
    Installed { id, folder: folder.to_path_buf(), is_ours, manifest }
}

impl Installed {
    pub fn name(&self) -> &str {
        self.manifest.as_ref().map_or(&self.id, |manifest| &manifest.name)
    }

    /// What it asks for, and has not been allowed yet.
    pub fn asks_for(&self, choice: &Choice) -> Vec<Right> {
        let rights = self.manifest.as_ref().map(Manifest::rights).unwrap_or_default();
        rights.into_iter().filter(|right| !right.is_allowed(&choice.allowed)).collect()
    }
}

// ---- What the person has chosen

pub fn read_choices(text: &str) -> BTreeMap<String, Choice> {
    let Ok(Value::Object(all)) = serde_json::from_str(text) else { return BTreeMap::new() };
    let read = |(id, one): (String, Value)| {
        let allowed = one["allowed"].as_array().into_iter().flatten();
        let allowed = allowed.filter_map(Value::as_str).filter_map(Right::from_text).collect();
        let settings = one["settings"].as_object().cloned().unwrap_or_default().into_iter().collect();
        let on = one["on"] == true;
        manifest::is_id(&id).then_some((id, Choice { on, allowed, settings }))
    };
    all.into_iter().filter_map(read).collect()
}

pub fn write_choices(all: &BTreeMap<String, Choice>) -> String {
    let write = |(id, one): (&String, &Choice)| {
        let allowed: Vec<String> = one.allowed.iter().map(Right::text).collect();
        (id.clone(), json!({ "on": one.on, "allowed": allowed, "settings": one.settings }))
    };
    let all: Map<String, Value> = all.iter().map(write).collect();
    format!("{:#}\n", Value::Object(all))
}

/// The values of all settings of an extension: those that were chosen and still fit, else the usual ones.
pub fn values(manifest: &Manifest, choice: &Choice) -> Map<String, Value> {
    let value = |setting: &manifest::Setting| {
        let chosen = choice.settings.get(&setting.name).and_then(|value| setting.fitting(value));
        (setting.name.clone(), chosen.unwrap_or_else(|| setting.usual.clone()))
    };
    manifest.settings.iter().map(value).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_come_back_as_they_were() {
        let mut all = BTreeMap::new();
        let settings = [("place".to_string(), json!("Bangkok")), ("large".to_string(), json!(true))];
        let allowed = vec![Right::Network, Right::Read("pictures".to_string())];
        let one = Choice { on: true, allowed, settings: settings.into_iter().collect() };
        all.insert("org.example.hello".to_string(), one);
        all.insert("org.example.off".to_string(), Choice::default());
        assert_eq!(read_choices(&write_choices(&all)), all);
        // Whatever somebody has written into the file.
        for text in ["", "[]", "{", "{\"../x\":{\"on\":true}}", "null"] {
            assert!(read_choices(text).is_empty(), "{text}");
        }
        let odd = read_choices("{\"org.a\":{\"on\":\"yes\",\"allowed\":[1,\"everything\"],\"settings\":[]}}");
        assert_eq!(odd["org.a"], Choice::default());
    }

    #[test]
    fn an_update_that_wants_more_has_to_ask() {
        let read = |needs: &str| {
            let text = format!(
                "{{\"plumora\":1,\"id\":\"org.a\",\"name\":\"A\",\"run\":[\"sh\",\"a.sh\"],\"needs\":{needs}}}"
            );
            let manifest = manifest::from_text(&text, &["en"]);
            Installed { id: "org.a".to_string(), folder: PathBuf::new(), is_ours: false, manifest }
        };
        let choice = Choice { on: true, allowed: vec![Right::Network], ..Choice::default() };
        assert!(read("{\"network\":true}").asks_for(&choice).is_empty());
        assert!(read("{}").asks_for(&choice).is_empty());
        let more = read("{\"network\":true,\"read\":[\"documents\"]}").asks_for(&choice);
        assert_eq!(more, [Right::Read("documents".to_string())]);
    }
}
