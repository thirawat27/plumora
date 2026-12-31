//! What a setting can be.

use toml_edit::Value;

pub trait Kind: Sync + 'static {
    type Is: Clone + PartialEq + std::fmt::Debug;

    /// What it is as long as nobody has chosen anything.
    fn usual(&self) -> Self::Is;

    /// Nothing if the setting cannot be that.
    fn read(&self, value: &Value) -> Option<Self::Is>;

    fn write(&self, is: &Self::Is) -> Value;

    /// From a word that somebody typed.
    fn typed(&self, word: &str) -> Option<Self::Is>;

    /// What it can be, for people.
    fn allowed(&self) -> String;
}

/// On or off.
pub struct Switch(pub bool);

impl Kind for Switch {
    type Is = bool;

    fn usual(&self) -> bool {
        self.0
    }

    fn read(&self, value: &Value) -> Option<bool> {
        value.as_bool()
    }

    fn write(&self, is: &bool) -> Value {
        (*is).into()
    }

    fn typed(&self, word: &str) -> Option<bool> {
        match word {
            "true" | "on" | "yes" => Some(true),
            "false" | "off" | "no" => Some(false),
            _ => None,
        }
    }

    fn allowed(&self) -> String {
        "true or false".into()
    }
}

/// A whole number between two others.
pub struct Number {
    pub usual: i64,
    pub least: i64,
    pub most: i64,
}

impl Number {
    fn fits(&self, number: i64) -> Option<i64> {
        (self.least..=self.most).contains(&number).then_some(number)
    }
}

impl Kind for Number {
    type Is = i64;

    fn usual(&self) -> i64 {
        self.usual
    }

    fn read(&self, value: &Value) -> Option<i64> {
        self.fits(value.as_integer()?)
    }

    fn write(&self, is: &i64) -> Value {
        (*is).clamp(self.least, self.most).into()
    }

    fn typed(&self, word: &str) -> Option<i64> {
        self.fits(word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        format!("a number from {} to {}", self.least, self.most)
    }
}

/// Any text that is not empty.
pub struct Text(pub &'static str);

impl Kind for Text {
    type Is = String;

    fn usual(&self) -> String {
        self.0.into()
    }

    fn read(&self, value: &Value) -> Option<String> {
        self.typed(value.as_str()?)
    }

    fn write(&self, is: &String) -> Value {
        is.as_str().into()
    }

    fn typed(&self, word: &str) -> Option<String> {
        (!word.trim().is_empty()).then(|| word.trim().into())
    }

    fn allowed(&self) -> String {
        format!("a name, such as {}", self.0)
    }
}

/// Some names in their order, and none twice.
pub struct Names(pub &'static [&'static str]);

impl Kind for Names {
    type Is = Vec<String>;

    fn usual(&self) -> Vec<String> {
        self.0.iter().map(ToString::to_string).collect()
    }

    fn read(&self, value: &Value) -> Option<Vec<String>> {
        let mut names: Vec<String> = Vec::new();
        for value in value.as_array()? {
            let name = value.as_str()?.trim();
            if !name.is_empty() && !names.iter().any(|known| known == name) {
                names.push(name.into());
            }
        }
        Some(names)
    }

    fn write(&self, is: &Vec<String>) -> Value {
        is.iter().map(String::as_str).collect::<toml_edit::Array>().into()
    }

    /// With commas between them. Nothing but a comma is an empty list.
    fn typed(&self, word: &str) -> Option<Vec<String>> {
        self.read(&word.split(',').collect::<toml_edit::Array>().into())
    }

    fn allowed(&self) -> String {
        format!("names with commas between them, such as {}", self.0.join(","))
    }
}

/// Lines such as `super+b = run firefox`, each with something on both sides.
pub struct Lines;

impl Kind for Lines {
    type Is = Vec<(String, String)>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let part = |text: &str| Some(text.trim().to_string()).filter(|it| !it.is_empty() && !it.contains(['\n', '\r']));
        let line = |value: &Value| {
            let (name, is) = value.as_str()?.split_once('=')?;
            Some((part(name)?, part(is)?))
        };
        value.as_array()?.iter().map(line).collect()
    }

    fn write(&self, is: &Self::Is) -> Value {
        is.iter().map(|(name, is)| format!("{name} = {is}")).collect::<toml_edit::Array>().into()
    }

    fn typed(&self, word: &str) -> Option<Self::Is> {
        self.read(&word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        "a list of lines with a = in each, such as [\"one = two\"]".into()
    }
}

/// One of some words, the usual one first. `T` is what they mean in the code.
pub struct Choice<T: 'static>(pub &'static [(&'static str, T)]);

impl<T: PartialEq> Choice<T> {
    /// As it stands in the file.
    pub fn name(&self, is: &T) -> &'static str {
        self.0.iter().find(|(_, one)| one == is).unwrap_or(&self.0[0]).0
    }
}

impl<T: Copy + PartialEq + std::fmt::Debug + Sync> Kind for Choice<T> {
    type Is = T;

    fn usual(&self) -> T {
        self.0[0].1
    }

    fn read(&self, value: &Value) -> Option<T> {
        self.typed(value.as_str()?)
    }

    fn write(&self, is: &T) -> Value {
        self.name(is).into()
    }

    fn typed(&self, word: &str) -> Option<T> {
        self.0.iter().find(|(name, _)| *name == word).map(|(_, one)| *one)
    }

    fn allowed(&self) -> String {
        let names: Vec<&str> = self.0.iter().map(|(name, _)| *name).collect();
        format!("one of {}", names.join(", "))
    }
}
