//! The bars: at which edges they stand, and what is on them.

use toml_edit::{Array, InlineTable, Value};

use crate::kinds::{Choice, Kind, Number};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    /// Whether what stands there goes from above to below.
    pub fn is_upright(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// When a bar goes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hides {
    Never,
    /// While nobody points at it.
    Unused,
    /// The same, but only while a window fills its screen.
    Covered,
}

/// What can stand on a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The button of the menu with all programs.
    Start,
    Overview,
    /// The chosen programs, and all windows.
    Programs,
    Workspaces,
    /// The icons of programs that go on without a window.
    Tray,
    /// The network, the sound and the battery.
    Status,
    Clock,
    /// Puts all windows away, and brings them back.
    Desktop,
    Line,
    Space,
}

impl Part {
    /// Whether a bar can have more than one of it.
    pub fn repeats(self) -> bool {
        matches!(self, Self::Line | Self::Space)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub edge: Edge,
    pub hides: Hides,
    /// How high it is, or how wide at a side. Everything on it grows with it.
    pub size: i64,
    /// The name of the only screen that has it.
    pub screen: Option<String>,
    /// At its start, in its middle and at its end.
    pub parts: [Vec<Part>; 3],
}

impl Default for Bar {
    fn default() -> Self {
        let start = vec![Part::Start, Part::Overview, Part::Line, Part::Programs];
        let parts = [start, Vec::new(), vec![Part::Tray, Part::Status, Part::Clock]];
        Self { edge: Edge::Bottom, hides: Hides::Covered, size: SIZE.usual, screen: None, parts }
    }
}

impl Bar {
    pub fn is_on(&self, screen: &str) -> bool {
        self.screen.as_ref().is_none_or(|only| only == screen)
    }

    /// Large enough for fingers.
    #[must_use]
    pub fn for_fingers(self) -> Self {
        Self { size: self.size.max(FOR_FINGERS), ..self }
    }

    /// How much larger everything on it is than usual.
    pub fn zoom(&self) -> f32 {
        self.size as f32 / SIZE.usual as f32
    }
}

const EDGE: Choice<Edge> =
    Choice(&[("bottom", Edge::Bottom), ("top", Edge::Top), ("left", Edge::Left), ("right", Edge::Right)]);
const HIDES: Choice<Hides> = Choice(&[("never", Hides::Never), ("unused", Hides::Unused), ("covered", Hides::Covered)]);
const FOR_FINGERS: i64 = 68;
const SIZE: Number = Number { usual: 56, least: 44, most: 88 };
const PART: Choice<Part> = Choice(&[
    ("start", Part::Start),
    ("overview", Part::Overview),
    ("programs", Part::Programs),
    ("workspaces", Part::Workspaces),
    ("tray", Part::Tray),
    ("status", Part::Status),
    ("clock", Part::Clock),
    ("desktop", Part::Desktop),
    ("line", Part::Line),
    ("space", Part::Space),
]);
const GROUPS: [&str; 3] = ["start", "middle", "end"];
/// More than this is no bar any more.
const MOST: usize = 30;

/// All bars. There is always one, or nobody would find the way back.
pub struct Bars;

impl Kind for Bars {
    type Is = Vec<Bar>;

    fn usual(&self) -> Vec<Bar> {
        vec![Bar::default()]
    }

    fn read(&self, value: &Value) -> Option<Vec<Bar>> {
        let bars: Option<Vec<Bar>> = value.as_array()?.iter().map(read).collect();
        bars.filter(|bars| !bars.is_empty() && bars.len() <= MOST)
    }

    fn write(&self, is: &Vec<Bar>) -> Value {
        Value::Array(is.iter().map(write).collect())
    }

    fn typed(&self, word: &str) -> Option<Vec<Bar>> {
        self.read(&word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        format!(
            "such as [{{ edge = \"top\", size = 44, middle = [\"clock\"] }}], with edge: {}, hides: {}, size: {}, \
             screen: the name of one, and in start, middle and end any of {}",
            EDGE.allowed(),
            HIDES.allowed(),
            SIZE.allowed(),
            PART.allowed().trim_start_matches("one of ")
        )
    }
}

/// A bar that says nothing about its parts has the usual ones.
fn read(value: &Value) -> Option<Bar> {
    let table = value.as_inline_table()?;
    let mut bar = Bar::default();
    if GROUPS.iter().any(|group| table.contains_key(group)) {
        bar.parts = Default::default();
    }
    for (key, value) in table {
        match key {
            "edge" => bar.edge = EDGE.read(value)?,
            "hides" => bar.hides = HIDES.read(value)?,
            "size" => bar.size = SIZE.read(value)?,
            "screen" => bar.screen = Some(value.as_str()?.to_string()),
            _ => {
                let group = GROUPS.iter().position(|group| *group == key)?;
                bar.parts[group] = value.as_array()?.iter().map(|part| PART.read(part)).collect::<Option<_>>()?;
            }
        }
    }
    let all: Vec<Part> = bar.parts.iter().flatten().copied().collect();
    let twice = |(place, part): (usize, &Part)| !part.repeats() && all[..place].contains(part);
    (all.len() <= MOST && !all.iter().enumerate().any(twice)).then_some(bar)
}

/// Only what is not usual, so that people can read it.
fn write(bar: &Bar) -> Value {
    let usual = Bar::default();
    let mut table = InlineTable::new();
    table.insert("edge", EDGE.write(&bar.edge));
    if bar.hides != usual.hides {
        table.insert("hides", HIDES.write(&bar.hides));
    }
    if bar.size != usual.size {
        table.insert("size", SIZE.write(&bar.size));
    }
    if let Some(screen) = &bar.screen {
        table.insert("screen", screen.into());
    }
    if bar.parts != usual.parts {
        for (group, parts) in GROUPS.iter().zip(&bar.parts) {
            let parts: Array = parts.iter().map(|part| PART.write(part)).collect();
            table.insert(*group, Value::Array(parts));
        }
    }
    Value::InlineTable(table)
}

#[cfg(test)]
mod tests {
    use super::{Bar, Bars, Edge, Hides, Part};
    use crate::kinds::Kind;

    #[test]
    fn what_is_written_can_be_read() {
        let top = Bar {
            edge: Edge::Top,
            hides: Hides::Unused,
            size: 44,
            screen: Some("DP-1".into()),
            parts: [vec![Part::Workspaces], Vec::new(), vec![Part::Line, Part::Clock, Part::Line]],
        };
        let bars = vec![Bar::default(), top];
        let written = Bars.write(&bars);
        assert_eq!(Bars.read(&written), Some(bars));
        assert_eq!(Bars.write(&Bars.usual()).to_string(), r#"[{ edge = "bottom" }]"#);
    }

    #[test]
    fn a_bar_can_be_typed() {
        let bars = Bars.typed(r#"[{ edge = "left", size = 88 }, { middle = ["clock"] }]"#).unwrap();
        assert_eq!((bars[0].edge, bars[0].zoom() > 1.5, &bars[0].parts), (Edge::Left, true, &Bar::default().parts));
        assert_eq!((bars[1].edge, &bars[1].parts), (Edge::Bottom, &[vec![], vec![Part::Clock], vec![]]));
        assert!(bars[1].is_on("DP-1"));
    }

    #[test]
    fn what_makes_no_sense_is_no_bar() {
        for text in [
            "[]",
            "1",
            "[1]",
            "nothing",
            r#"[{ edge = "middle" }]"#,
            "[{ size = 43 }]",
            "[{ width = 60 }]",
            r#"[{ start = ["clock"], end = ["clock"] }]"#,
            r#"[{ start = "clock" }]"#,
        ] {
            assert_eq!(Bars.typed(text), None, "{text}");
        }
    }
}
