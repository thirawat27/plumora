//! What has been chosen, as it stands in the file.

use std::io;
use std::path::{Path, PathBuf};

use toml_edit::{DocumentMut, Item, Table, Value};

use crate::kinds::Kind;
use crate::salvage;
use crate::setting::{Named, Setting};
use crate::table::called;

/// Everything that somebody has chosen, also what this version does not know: it stays in the file.
#[derive(Clone, Default)]
pub struct Settings {
    document: DocumentMut,
    /// The lines that are no TOML.
    lines: Vec<usize>,
}

/// Something in the file that does not count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// The name of a setting, or `line 3`.
    pub place: String,
    pub why: String,
}

impl Settings {
    /// Where the file is.
    pub fn place() -> Result<PathBuf, String> {
        let named = |name| std::env::var_os(name).map(PathBuf::from).filter(|it| it.is_absolute());
        let folder = named("XDG_CONFIG_HOME").or_else(|| Some(named("HOME")?.join(".config")));
        Ok(folder.ok_or("HOME is not set")?.join("plumora/settings.toml"))
    }

    /// Whatever is not right counts as if it was not there.
    pub fn read(text: &str) -> Self {
        let (document, lines) = salvage::read(text);
        Self { document, lines }
    }

    /// Without a file nothing has been chosen yet.
    pub fn load(path: &Path) -> io::Result<Self> {
        match std::fs::read(path) {
            Ok(text) => Ok(Self::read(&String::from_utf8_lossy(&text))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        plumora_base::write_whole(path, self.text().as_bytes())
    }

    pub fn text(&self) -> String {
        // The first table keeps the line in front of it when the one before it goes.
        self.document.to_string().trim_start_matches('\n').to_string()
    }

    pub fn get<K: Kind>(&self, setting: &Setting<K>) -> K::Is {
        self.value(setting.name).and_then(|value| setting.kind.read(value)).unwrap_or_else(|| setting.kind.usual())
    }

    pub fn set<K: Kind>(&mut self, setting: &Setting<K>, is: &K::Is) {
        self.put(setting.name, setting.kind.write(is));
    }

    /// The value of any setting as it would stand in the file.
    pub fn shown(&self, setting: &dyn Named) -> Value {
        let mut value = self.value(setting.name()).filter(|it| setting.fits(it)).cloned().unwrap_or(setting.usual());
        value.decor_mut().clear();
        value
    }

    /// What somebody has chosen for the setting of this name, for [`put_back`](Self::put_back).
    pub fn chosen(&self, name: &str) -> Option<Value> {
        self.value(name).cloned()
    }

    /// As it was when this was [`chosen`](Self::chosen).
    pub fn put_back(&mut self, name: &str, chosen: Option<Value>) {
        match chosen {
            Some(value) => self.put(name, value),
            None => self.forget(name),
        }
    }

    /// Sets the one of this name to what somebody typed, and says what is wrong with it if it cannot be that.
    pub fn set_typed(&mut self, name: &str, word: &str) -> Result<(), String> {
        let setting = called(name).ok_or_else(|| format!("there is no setting {name}"))?;
        let value = setting.typed(word).ok_or_else(|| format!("{name} has to be {}", setting.allowed()))?;
        self.put(name, value);
        Ok(())
    }

    /// Back to the usual.
    pub fn forget(&mut self, name: &str) {
        let (table, key) = parts(name);
        let Some(inside) = self.document.get_mut(table).and_then(Item::as_table_like_mut) else { return };
        inside.remove(key);
        if inside.is_empty() {
            self.document.remove(table);
        }
    }

    /// What in the file does not count, for the one who wrote it.
    pub fn wrong(&self) -> Vec<Wrong> {
        let mut wrong: Vec<Wrong> = self
            .lines
            .iter()
            .map(|line| Wrong { place: format!("line {line}"), why: "cannot be understood".into() })
            .collect();
        for (table, item) in self.document.iter() {
            let Some(inside) = item.as_table_like() else {
                wrong.push(Wrong { place: table.into(), why: "is no setting".into() });
                continue;
            };
            for (key, item) in inside.iter() {
                let name = format!("{table}.{key}");
                let why = match called(&name) {
                    None => "is no setting".into(),
                    Some(setting) if item.as_value().is_none_or(|value| !setting.fits(value)) => {
                        format!("has to be {}", setting.allowed())
                    }
                    Some(_) => continue,
                };
                wrong.push(Wrong { place: name, why });
            }
        }
        wrong
    }

    fn value(&self, name: &str) -> Option<&Value> {
        let (table, key) = parts(name);
        self.document.get(table)?.as_table_like()?.get(key)?.as_value()
    }

    fn put(&mut self, name: &str, mut value: Value) {
        let (table, key) = parts(name);
        let place = self.document.entry(table).or_insert_with(|| Item::Table(Table::new()));
        if !place.is_table_like() {
            *place = Item::Table(Table::new());
        }
        let Some(inside) = place.as_table_like_mut() else { return };
        // What somebody has written behind it stays.
        if let Some(old) = inside.get(key).and_then(Item::as_value) {
            *value.decor_mut() = old.decor().clone();
        }
        inside.insert(key, Item::Value(value));
    }
}

fn parts(name: &str) -> (&str, &str) {
    name.split_once('.').expect("every setting has a table")
}
