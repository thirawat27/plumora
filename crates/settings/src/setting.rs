//! A setting, and what can be done with one of which only the name is known.

use toml_edit::Value;

use crate::kinds::Kind;

pub struct Setting<K> {
    /// Its table in the file and its key in there, with a dot between them.
    pub name: &'static str,
    pub kind: K,
}

/// Any setting, for what lists or changes all of them.
pub trait Named: Sync {
    fn name(&self) -> &'static str;

    fn allowed(&self) -> String;

    fn usual(&self) -> Value;

    fn fits(&self, value: &Value) -> bool;

    /// What a word that somebody typed means in the file.
    fn typed(&self, word: &str) -> Option<Value>;
}

impl<K: Kind> Named for Setting<K> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn allowed(&self) -> String {
        self.kind.allowed()
    }

    fn usual(&self) -> Value {
        self.kind.write(&self.kind.usual())
    }

    fn fits(&self, value: &Value) -> bool {
        self.kind.read(value).is_some()
    }

    fn typed(&self, word: &str) -> Option<Value> {
        self.kind.typed(word).map(|is| self.kind.write(&is))
    }
}
