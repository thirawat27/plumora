//! Programs that are opened together, and with them the workspaces, the wallpaper and the quiet of a kind of work.

use toml_edit::{InlineTable, Value};

use crate::kinds::Kind;
use crate::setting::Setting;

/// The sets that somebody has kept.
pub static PROGRAM_SETS: Setting<Sets> = Setting { name: "programs.sets", kind: Sets };

/// More workspaces than that are a mistake in the file.
const MOST_SPACES: u32 = 20;

/// Some programs with a name for all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramSet {
    pub name: String,
    /// By their ids.
    pub programs: Vec<String>,
    /// Only for one to which somebody switches, and which does more than to open programs.
    pub work: Option<Work>,
}

/// How everything else is during this work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Work {
    /// The workspace of each program, from 1, or 0 where it does not matter.
    pub spaces: Vec<u32>,
    /// As in the setting. Without one it stays as it is.
    pub wallpaper: Option<String>,
    /// Whether nothing pops up. Without it that stays as it is.
    pub quiet: Option<bool>,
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
        is_right.then(|| Self { name: name.into(), programs: all, work: None })
    }

    /// One to which somebody can switch, with the workspace of each program. It needs no program.
    pub fn of_work<'a>(name: &str, programs: impl IntoIterator<Item = (&'a str, u32)>, work: Work) -> Option<Self> {
        let name = name.trim();
        let (mut all, mut spaces) = (Vec::new(), Vec::new());
        for (program, space) in programs {
            let one = Self::new(name, [program])?.programs.remove(0);
            if !all.contains(&one) {
                all.push(one);
                spaces.push(if space > MOST_SPACES { 0 } else { space });
            }
        }
        let is_right = !name.is_empty() && !name.contains(char::is_control);
        is_right.then(|| Self { name: name.into(), programs: all, work: Some(Work { spaces, ..work }) })
    }

    fn of_table(table: &InlineTable) -> Option<Self> {
        let programs = table.get("programs").map(Value::as_array).unwrap_or_default();
        let programs: Vec<&str> = programs.into_iter().flatten().map(Value::as_str).collect::<Option<_>>()?;
        let spaces = table.get("spaces").map(Value::as_array).unwrap_or_default();
        let space = |value: &Value| value.as_integer().and_then(|space| u32::try_from(space).ok());
        let spaces: Vec<u32> = spaces.into_iter().flatten().map(space).collect::<Option<_>>()?;
        let wallpaper = table.get("wallpaper").and_then(Value::as_str).map(str::to_string);
        let work = Work { wallpaper, quiet: table.get("quiet").and_then(Value::as_bool), ..Work::default() };
        let spaces = spaces.into_iter().chain(std::iter::repeat(0));
        Self::of_work(table.get("name")?.as_str()?, programs.into_iter().zip(spaces), work)
    }

    fn to_table(&self, work: &Work) -> InlineTable {
        let mut table = InlineTable::new();
        table.insert("name", self.name.as_str().into());
        table.insert("programs", self.programs.iter().map(String::as_str).collect::<toml_edit::Array>().into());
        table.insert("spaces", work.spaces.iter().map(|space| i64::from(*space)).collect::<toml_edit::Array>().into());
        if let Some(wallpaper) = &work.wallpaper {
            table.insert("wallpaper", wallpaper.as_str().into());
        }
        if let Some(quiet) = work.quiet {
            table.insert("quiet", quiet.into());
        }
        table
    }
}

/// Puts it in the place of the one with the same name, or behind the others.
pub fn keep(sets: &mut Vec<ProgramSet>, set: ProgramSet) {
    match sets.iter_mut().find(|known| known.name == set.name) {
        Some(known) => *known = set,
        None => sets.push(set),
    }
}

/// Lines such as `Work = firefox, org.gnome.Nautilus`, or tables for those with more in them. None is there twice with
/// the same name.
pub struct Sets;

impl Kind for Sets {
    type Is = Vec<ProgramSet>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let mut sets = Vec::new();
        for value in value.as_array()? {
            if let Some(table) = value.as_inline_table() {
                keep(&mut sets, ProgramSet::of_table(table)?);
                continue;
            }
            // A name can have such a sign, but no program.
            let (name, programs) = value.as_str()?.rsplit_once('=')?;
            keep(&mut sets, ProgramSet::new(name, programs.split(','))?);
        }
        Some(sets)
    }

    fn write(&self, is: &Self::Is) -> Value {
        let line = |set: &ProgramSet| match &set.work {
            Some(work) => Value::from(set.to_table(work)),
            None => format!("{} = {}", set.name, set.programs.join(", ")).into(),
        };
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
    use super::{ProgramSet, Sets, Work, keep};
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
    fn a_set_of_work_keeps_all_of_it() {
        let work = Work { wallpaper: Some("/home/a/\"sea\", 1.jpg".into()), quiet: Some(true), ..Work::default() };
        let set = ProgramSet::of_work("งาน", [("firefox", 1), ("foot", 2), ("foot", 1), ("mpv", 999)], work).unwrap();
        assert_eq!(set.work.as_ref().unwrap().spaces, [1, 2, 0]);
        let sets = vec![ProgramSet::new("Play", ["steam"]).unwrap(), set];
        assert_eq!(Sets.typed(&Sets.write(&sets).to_string()), Some(sets));
        // Somebody writes only what they need.
        let short = Sets.typed("[{ name = \"Rest\", quiet = true }]").unwrap();
        assert_eq!((short[0].programs.len(), short[0].work.as_ref().unwrap().quiet), (0, Some(true)));
        for wrong in ["[{ quiet = true }]", "[{ name = \"a\", programs = [1] }]", "[{ name = \"a\", spaces = [-1] }]"] {
            assert_eq!(Sets.typed(wrong), None, "{wrong}");
        }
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
