//! Which bars there are, where they stand, and what is on them. A text that cannot be read never leaves a
//! screen without a bar.

use crate::setting::Label;
use crate::style::Style;
use crate::words::Word;

/// The edge of a screen.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Edge {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    pub const ALL: [Self; 4] = [Self::Bottom, Self::Top, Self::Left, Self::Right];

    fn name(self) -> &'static str {
        ["bottom", "top", "left", "right"][self as usize]
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|edge| edge.name() == name)
    }

    /// Whether what stands there goes from above to below.
    pub fn is_upright(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// The names of the edges in the settings, in the order of `Edge::ALL`. The first two are older.
pub const EDGES: [(&str, Label); 4] = [
    ("no", Label::Say(Word::Below)),
    ("yes", Label::Say(Word::Above)),
    ("left", Label::Say(Word::AtLeft)),
    ("right", Label::Say(Word::AtRight)),
];

/// When a bar goes away: never, while nobody uses it, or only while a window covers it.
pub const HIDINGS: [(&str, Label); 3] = [
    ("no", Label::Say(Word::Never)),
    ("yes", Label::Say(Word::WhileUnused)),
    ("covered", Label::Say(Word::WhenCovered)),
];
pub const NEVER: usize = 0;
pub const COVERED: usize = 2;

/// The screens with these bars: all of them, or only the main one.
pub const SCREENS: [(&str, Label); 2] =
    [("all", Label::Say(Word::AllScreens)), ("main", Label::Say(Word::MainScreen))];

/// How high a bar is, or how wide one at the side.
pub const USUAL_SIZE: u32 = 56;
pub const SMALLEST: u32 = 44;
pub const LARGEST: u32 = 88;

/// What can stand on a bar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Part {
    Start,
    Overview,
    Programs,
    Spaces,
    /// What only shows up while it goes on, such as a timer.
    Doing,
    Tray,
    /// The network, the sound and the battery.
    Signs,
    Clock,
    Desktop,
    Line,
    Space,
}

impl Part {
    pub const ALL: [Self; 11] = [
        Self::Start,
        Self::Overview,
        Self::Programs,
        Self::Spaces,
        Self::Doing,
        Self::Tray,
        Self::Signs,
        Self::Clock,
        Self::Desktop,
        Self::Line,
        Self::Space,
    ];

    pub fn name(self) -> &'static str {
        [
            "start",
            "overview",
            "programs",
            "workspaces",
            "doing",
            "tray",
            "signs",
            "clock",
            "desktop",
            "line",
            "space",
        ][self as usize]
    }

    pub fn word(self) -> Word {
        match self {
            Self::Start => Word::StartMenu,
            Self::Overview => Word::AllWindows,
            Self::Programs => Word::BarApps,
            Self::Spaces => Word::SpacesPage,
            Self::Doing => Word::PartDoing,
            Self::Tray => Word::Tray,
            Self::Signs => Word::PartSigns,
            Self::Clock => Word::DateTime,
            Self::Desktop => Word::ShowDesktop,
            Self::Line => Word::PartLine,
            Self::Space => Word::PartSpace,
        }
    }

    /// Whether there can be more than one of it on a bar.
    pub fn repeats(self) -> bool {
        matches!(self, Self::Line | Self::Space)
    }
}

/// What stands at the start of a bar, in its middle and at its end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parts(pub [Vec<Part>; 3]);

impl Default for Parts {
    fn default() -> Self {
        use Part::*;
        Self([vec![Start, Overview, Line, Programs], Vec::new(), vec![Doing, Tray, Signs, Clock]])
    }
}

impl Parts {
    /// More than this is no bar any more.
    pub const MOST: usize = 30;

    /// What one more bar begins with.
    pub fn of_another() -> Self {
        Self([vec![Part::Spaces], vec![Part::Programs], vec![Part::Clock]])
    }

    /// Reads `start,programs/workspaces/clock`. What is not known is left out, and nothing at all is as usual.
    pub fn read(text: &str) -> Self {
        let mut parts = Self([const { Vec::new() }; 3]);
        for (group, names) in text.split('/').take(3).enumerate() {
            for name in names.split(',') {
                let known = Part::ALL.into_iter().find(|part| part.name() == name.trim());
                if let Some(part) = known.filter(|part| parts.can_have(*part)) {
                    parts.0[group].push(part);
                }
            }
        }
        if parts.all().next().is_none() { Self::default() } else { parts }
    }

    /// Without the empty groups at the end.
    pub fn text(&self) -> String {
        let names = |group: &Vec<Part>| group.iter().map(|part| part.name()).collect::<Vec<_>>().join(",");
        self.0.iter().map(names).collect::<Vec<_>>().join("/").trim_end_matches('/').to_string()
    }

    pub fn all(&self) -> impl Iterator<Item = Part> {
        self.0.iter().flatten().copied()
    }

    pub fn has(&self, part: Part) -> bool {
        self.all().any(|known| known == part)
    }

    pub fn can_have(&self, part: Part) -> bool {
        self.all().count() < Self::MOST && (part.repeats() || !self.has(part))
    }

    /// Where a part is: its group and its place there.
    pub fn place_of(&self, wanted: Part) -> Option<(usize, usize)> {
        let mut groups = self.0.iter().enumerate();
        groups.find_map(|(group, parts)| Some((group, parts.iter().position(|part| *part == wanted)?)))
    }

    /// Takes a part one step on or back, from group to group. Returns where it is then.
    pub fn step(&mut self, (group, index): (usize, usize), on: bool) -> (usize, usize) {
        let Some(count) = self.0.get(group).map(Vec::len).filter(|count| index < *count) else {
            return (group, index);
        };
        let next = if on { index + 1 } else { index.wrapping_sub(1) };
        if next < count {
            self.0[group].swap(index, next);
            return (group, next);
        }
        let beside = if on { group + 1 } else { group.wrapping_sub(1) };
        if beside > 2 {
            return (group, index);
        }
        self.carry((group, index), (beside, if on { 0 } else { usize::MAX }))
    }

    /// Takes a part to another place, which is one that it has after it has left the old one.
    pub fn carry(&mut self, (group, index): (usize, usize), (to, before): (usize, usize)) -> (usize, usize) {
        if to > 2 || self.0.get(group).is_none_or(|parts| index >= parts.len()) {
            return (group, index);
        }
        let part = self.0[group].remove(index);
        let before = before.min(self.0[to].len());
        self.0[to].insert(before, part);
        (to, before)
    }

    /// With the programs in the middle, if they stand at the start as usual.
    pub fn with_programs_in_middle(mut self) -> Self {
        if let Some((0, index)) = self.place_of(Part::Programs) {
            self.0[0].remove(index);
            self.0[1].insert(0, Part::Programs);
        }
        self
    }
}

/// A bar at an edge of a screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bar {
    pub edge: Edge,
    /// A place in `HIDINGS`.
    pub hides: usize,
    pub size: u32,
    pub parts: Parts,
}

impl Default for Bar {
    fn default() -> Self {
        Self { edge: Edge::Bottom, hides: NEVER, size: USUAL_SIZE, parts: Parts::default() }
    }
}

impl Bar {
    /// How much larger everything on it is than usual.
    pub fn zoom(&self) -> f32 {
        self.size as f32 / USUAL_SIZE as f32
    }

    /// Reads `top size=44 hides=covered parts=/clock/`. What is not said is as usual.
    fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let mut bar = Self { edge: Edge::named(words.next()?)?, ..Self::default() };
        for (name, value) in words.filter_map(|word| word.split_once('=')) {
            match name {
                "size" => {
                    bar.size = value.parse().map_or(USUAL_SIZE, |size: u32| size.clamp(SMALLEST, LARGEST));
                }
                "hides" => bar.hides = HIDINGS.iter().position(|(known, _)| *known == value).unwrap_or(NEVER),
                "parts" => bar.parts = Parts::read(value),
                _ => {}
            }
        }
        Some(bar)
    }

    fn text(&self) -> String {
        let mut text = self.edge.name().to_string();
        if self.size != USUAL_SIZE {
            text += &format!(" size={}", self.size);
        }
        if self.hides != NEVER {
            text += &format!(" hides={}", HIDINGS[self.hides].0);
        }
        if self.parts != Parts::default() {
            text += &format!(" parts={}", self.parts.text());
        }
        text
    }
}

/// Reads bars, with `;` between them. Each edge has at most one, and the first counts.
pub fn read_bars(text: &str) -> Vec<Bar> {
    let mut bars: Vec<Bar> = Vec::new();
    for bar in text.split(';').filter_map(Bar::read) {
        if !bars.iter().any(|known| known.edge == bar.edge) {
            bars.push(bar);
        }
    }
    bars
}

pub fn write_bars(bars: &[Bar]) -> String {
    bars.iter().map(Bar::text).collect::<Vec<_>>().join("; ")
}

/// The bars of single screens, by the names of the screens.
pub type OwnBars = Vec<(String, Vec<Bar>)>;

/// What a screen without a bar has in the place of its bars.
const NONE: &str = "none";

/// As many screens are remembered, also those that are not there.
const MOST_SCREENS: usize = 32;

/// Whether the compositor can call a screen so.
fn is_screen(name: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    (1..=64).contains(&name.len()) && name.chars().all(is_part)
}

/// Reads `DP-1: left; top size=44 | HDMI-A-1: none`.
pub fn read_own_bars(text: &str) -> OwnBars {
    let mut own = OwnBars::new();
    for one in text.split('|') {
        let Some((name, bars)) = one.split_once(':').map(|(name, bars)| (name.trim(), bars.trim())) else {
            continue;
        };
        let read = read_bars(bars);
        let is_known = own.iter().any(|(known, _)| known == name);
        if is_screen(name) && !is_known && own.len() < MOST_SCREENS && (bars == NONE || !read.is_empty()) {
            own.push((name.to_string(), read));
        }
    }
    own
}

pub fn write_own_bars(own: &OwnBars) -> String {
    let one = |(name, bars): &(String, Vec<Bar>)| {
        format!("{name}: {}", if bars.is_empty() { NONE.to_string() } else { write_bars(bars) })
    };
    own.iter().map(one).collect::<Vec<_>>().join(" | ")
}

impl Style {
    /// The bars that all screens have, or the main one: the first one, and one more at each other edge.
    pub fn bars(&self) -> Vec<Bar> {
        let parts = self.bar_parts.clone();
        let parts = if self.bar_middle { parts.with_programs_in_middle() } else { parts };
        let edge = Edge::ALL[self.bar_above.min(3)];
        let first = Bar { edge, hides: self.bar_hides, size: self.bar_size, parts };
        let others = self.more_bars.iter().filter(|bar| bar.edge != edge).cloned();
        std::iter::once(first).chain(others).collect()
    }

    /// Without any the first one stays.
    pub fn set_bars(&mut self, bars: Vec<Bar>) {
        let mut bars = bars.into_iter();
        let Some(first) = bars.next() else { return };
        (self.bar_above, self.bar_hides, self.bar_size) = (first.edge as usize, first.hides, first.size);
        // The choice between two places stays where nothing else has moved.
        self.bar_middle = first.parts == Parts::default().with_programs_in_middle();
        self.bar_parts = if self.bar_middle { Parts::default() } else { first.parts };
        self.more_bars = bars.filter(|bar| bar.edge != first.edge).collect();
    }

    /// The bars of the screen with this name.
    pub fn bars_of(&self, screen: &str, is_main: bool) -> Vec<Bar> {
        match self.own_bars.iter().find(|(name, _)| name == screen) {
            Some((_, own)) => own.clone(),
            None if self.bar_screens == 1 && !is_main => Vec::new(),
            None => self.bars(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_makes_no_sense_gives_the_usual_bar() {
        for text in ["", "/", "//", "nonsense", ",,,/,/,", "start-menu/clocks", "\u{0}"] {
            assert_eq!(Parts::read(text), Parts::default(), "{text:?}");
        }
        assert_eq!(Parts::default().text(), "start,overview,line,programs//doing,tray,signs,clock");
        // What a later version knows is left out, and what stands there twice.
        let parts = Parts::read("start,weather,start,line,line/clock/clock,space/programs");
        assert_eq!(parts.text(), "start,line,line/clock/space");
        assert_eq!(Parts::read("start").text(), "start");
        let long = Parts::read(&"line,".repeat(1000));
        assert_eq!(long.all().count(), Parts::MOST);
    }

    #[test]
    fn bars_come_back_as_they_were_written() {
        for text in [
            "",
            "top",
            "left size=44; right hides=covered",
            "top size=88 hides=yes parts=start//clock",
            "bottom parts=/programs; top parts=start; left; right",
        ] {
            assert_eq!(write_bars(&read_bars(text)), text);
        }
        assert_eq!(
            write_bars(&read_bars("top;;  top size=60;middle; left size=9 hides=x a=b c")),
            "top; left size=44"
        );
        assert_eq!(write_bars(&read_bars("top size=many; left size=4000000000000")), "top; left");
        for text in ["", "DP-1: left | HDMI-A-1: none", "eDP-1: bottom; top size=44"] {
            assert_eq!(write_own_bars(&read_own_bars(text)), text);
        }
        assert_eq!(read_own_bars("DP-1: | : top | a b: top | DP-2 | DP-3: middle"), Vec::new());
        assert_eq!(write_own_bars(&read_own_bars("DP-1: top | DP-1: left")), "DP-1: top");
        let many: String = (0..99).map(|number| format!("DP-{number}: top |")).collect();
        assert_eq!(read_own_bars(&many).len(), MOST_SCREENS);
    }

    #[test]
    fn a_part_goes_from_group_to_group() {
        let mut parts = Parts::read("start,programs//clock");
        assert_eq!(parts.step((0, 0), false), (0, 0));
        assert_eq!(parts.step((0, 0), true), (0, 1));
        assert_eq!(parts.step((0, 1), true), (1, 0));
        assert_eq!(parts.text(), "programs/start/clock");
        assert_eq!(parts.step((1, 0), true), (2, 0));
        assert_eq!(parts.step((2, 0), true), (2, 1));
        assert_eq!(parts.step((2, 1), true), (2, 1));
        assert_eq!(parts.text(), "programs//clock,start");
        assert_eq!(parts.step((2, 0), false), (1, 0));
        assert_eq!(parts.step((1, 0), false), (0, 1));
        assert_eq!(parts.text(), "programs,clock//start");
        // Nothing is there.
        assert_eq!(parts.step((1, 4), true), (1, 4));
        assert_eq!(parts.step((7, 0), true), (7, 0));
        assert_eq!(parts.carry((0, 0), (2, 9)), (2, 1));
        assert_eq!(parts.text(), "clock//start,programs");
    }

    #[test]
    fn the_programs_can_stand_in_the_middle() {
        let parts = Parts::default().with_programs_in_middle();
        assert_eq!(parts.text(), "start,overview,line/programs/doing,tray,signs,clock");
        assert_eq!(parts.clone().with_programs_in_middle(), parts);
    }

    #[test]
    fn every_screen_has_the_bars_that_it_should_have() {
        let style = |text: &str| {
            let lines = text.lines().filter_map(|line| line.split_once(' '));
            lines.fold(Style::default(), |style, (name, value)| style.with(name, value).expect(name))
        };
        let bars = |style: &Style, screen: &str, is_main| write_bars(&style.bars_of(screen, is_main));
        assert_eq!(bars(&Style::default(), "DP-1", false), "bottom");
        let some = style(
            "bar-above left\nmore-bars top; left size=44\nbar-screens main\nown-bars DP-2: right | DP-3: none",
        );
        assert_eq!(bars(&some, "DP-1", true), "left; top");
        assert_eq!(bars(&some, "DP-1", false), "");
        assert_eq!(bars(&some, "DP-2", false), "right");
        assert_eq!(bars(&some, "DP-3", true), "");
        for (name, value) in [
            ("bar-parts", "start,sun//"),
            ("bar-parts", ""),
            ("bar-size", "20"),
            ("more-bars", "middle"),
            ("more-bars", "top; top"),
            ("own-bars", "DP-1"),
            ("bar-hides", "sometimes"),
        ] {
            assert_eq!(Style::default().with(name, value), None, "{name}={value}");
        }
    }

    #[test]
    fn bars_are_kept_in_the_settings() {
        let mut style = Style { bar_middle: true, ..Style::default() };
        let bars = style.bars();
        assert_eq!(bars[0].parts, Parts::default().with_programs_in_middle());
        style.set_bars(bars.clone());
        assert_eq!(style, Style { bar_middle: true, ..Style::default() });
        style.set_bars(Vec::new());
        assert_eq!(style.bars(), bars);
        let some = read_bars("right hides=yes parts=start//clock; bottom; left");
        style.set_bars(some.clone());
        assert_eq!(style.bars(), some);
        assert!(!style.bar_middle);
    }
}
