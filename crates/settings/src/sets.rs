//! Programs that are opened together.

use toml_edit::Value;

use crate::kinds::Kind;
use crate::setting::Setting;

/// The sets that somebody has kept.
pub static PROGRAM_SETS: Setting<Sets> = Setting { name: "programs.sets", kind: Sets };

/// Some programs with a name for all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramSet {
    pub name: String,
    /// By their ids.
    pub programs: Vec<String>,
}

impl ProgramSet {
    /// Fails for a name that cannot be written, and without any program.
    pub fn new<'a>(name: &str, programs: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let name = name.trim();
        let mut all: Vec<String> = Vec::new();
        for program in programs.into_iter().map(str::trim) {
            if program.contains(['=', ',']) || program.contains(char::is_control) {
                return None;
            }
            if !program.is_empty() && !all.iter().any(|known| known == program) {
                all.push(program.into());
            }
        }
        let is_right = !name.is_empty() && !name.contains(char::is_control) && !all.is_empty();
        is_right.then(|| Self { name: name.into(), programs: all })
    }
}

/// Puts it in the place of the one with the same name, or behind the others.
pub fn keep(sets: &mut Vec<ProgramSet>, set: ProgramSet) {
    match sets.iter_mut().find(|known| known.name == set.name) {
        Some(known) => *known = set,
        None => sets.push(set),
    }
}

/// Lines such as `Work = firefox, org.gnome.Nautilus`, and none twice with the same name.
pub struct Sets;

impl Kind for Sets {
    type Is = Vec<ProgramSet>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let mut sets = Vec::new();
        for value in value.as_array()? {
            // A name can have such a sign, but no program.
            let (name, programs) = value.as_str()?.rsplit_once('=')?;
            keep(&mut sets, ProgramSet::new(name, programs.split(','))?);
        }
        Some(sets)
    }

    fn write(&self, is: &Self::Is) -> Value {
        let line = |set: &ProgramSet| format!("{} = {}", set.name, set.programs.join(", "));
        is.iter().map(line).collect::<toml_edit::Array>().into()
    }

    fn typed(&self, word: &str) -> Option<Self::Is> {
        self.read(&word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        "a list of names with programs behind each, such as [\"Work = firefox, foot\"]".into()
    }
}

#[cfg(test)]
mod tests {
    use super::{ProgramSet, Sets, keep};
    use crate::kinds::Kind;

    #[test]
    fn a_set_is_read_as_it_is_written() {
        let mut sets = vec![ProgramSet::new(" งาน = \"เช้า\" ", ["firefox", " foot ", "firefox", ""]).unwrap()];
        assert_eq!(sets[0].programs, ["firefox", "foot"]);
        keep(&mut sets, ProgramSet::new("Play", ["steam"]).unwrap());
        assert_eq!(Sets.read(&Sets.write(&sets)), Some(sets.clone()));
        assert_eq!(Sets.typed(&Sets.write(&sets).to_string()), Some(sets.clone()));
        keep(&mut sets, ProgramSet::new("Play", ["mpv"]).unwrap());
        assert_eq!((sets.len(), sets[1].programs.join(" ")), (2, "mpv".to_string()));
    }

    #[test]
    fn what_cannot_be_written_is_no_set() {
        for (name, program) in [("", "firefox"), ("a\nb", "firefox"), ("Work", ""), ("Work", "a=b"), ("Work", "a,b")] {
            assert_eq!(ProgramSet::new(name, [program]), None, "{name} {program}");
        }
        for wrong in ["[\"Work\"]", "[\"= firefox\"]", "[\"Work =\"]", "[1]", "Work"] {
            assert_eq!(Sets.typed(wrong), None, "{wrong}");
        }
    }
}
