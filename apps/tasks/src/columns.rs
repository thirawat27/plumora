//! What can stand beside the names in the list, and how much of it there is room for.

use plumora_look::words::to_say;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Column {
    Name,
    #[default]
    Processor,
    Memory,
    /// The same as a part of all the memory.
    Share,
    Disk,
    Read,
    Written,
    Id,
    User,
    State,
    Rank,
    Threads,
    Time,
    Command,
}

/// From the name on, as they stand beside each other.
pub const ALL: [Column; 13] = [
    Column::Command,
    Column::Id,
    Column::User,
    Column::State,
    Column::Rank,
    Column::Threads,
    Column::Time,
    Column::Processor,
    Column::Memory,
    Column::Share,
    Column::Disk,
    Column::Read,
    Column::Written,
];
/// What everybody sees.
pub const USUAL: [Column; 3] = [Column::Processor, Column::Memory, Column::Disk];
/// What comes next when there is room, the most useful first.
const MORE: [Column; 10] = [
    Column::State,
    Column::User,
    Column::Id,
    Column::Threads,
    Column::Time,
    Column::Share,
    Column::Rank,
    Column::Read,
    Column::Written,
    Column::Command,
];
/// The names have so much room before something comes that nobody has asked for.
const CALM: f32 = 440.0;
/// The least that they need.
const NAMES: f32 = 200.0;

impl Column {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => to_say("Name"),
            Self::Processor => to_say("Processor"),
            Self::Memory => to_say("Memory"),
            Self::Share => to_say("Part of the memory"),
            Self::Disk => to_say("Disk"),
            Self::Read => to_say("Reads"),
            Self::Written => to_say("Writes"),
            Self::Id => to_say("Number"),
            Self::User => to_say("User"),
            Self::State => to_say("State"),
            Self::Rank => to_say("Priority"),
            Self::Threads => to_say("Threads"),
            Self::Time => to_say("Time used"),
            Self::Command => to_say("Command line"),
        }
    }

    /// For the file that keeps what somebody has chosen.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Processor => "processor",
            Self::Memory => "memory",
            Self::Share => "share",
            Self::Disk => "disk",
            Self::Read => "read",
            Self::Written => "written",
            Self::Id => "number",
            Self::User => "user",
            Self::State => "state",
            Self::Rank => "priority",
            Self::Threads => "threads",
            Self::Time => "time",
            Self::Command => "command",
        }
    }

    pub fn called(word: &str) -> Option<Self> {
        ALL.into_iter().find(|column| column.word() == word)
    }

    /// Words begin where lines begin, and numbers end where lines end.
    pub const fn is_text(self) -> bool {
        matches!(self, Self::Name | Self::User | Self::State | Self::Rank | Self::Command)
    }

    const fn wide(self) -> f32 {
        match self {
            Self::Processor => 134.0,
            Self::Memory => 118.0,
            Self::Share => 104.0,
            Self::Disk | Self::Read | Self::Written | Self::Time | Self::Rank => 100.0,
            Self::Id => 84.0,
            Self::User => 110.0,
            Self::State => 104.0,
            Self::Threads => 92.0,
            Self::Name | Self::Command => 260.0,
        }
    }
}

/// Those for which there is room, with their widths, as they stand beside each other. Without a choice the three that
/// everybody sees are always there, and others only come into a window that is wide.
pub fn fitting(room: f32, chosen: Option<&[Column]>) -> Vec<(Column, f32)> {
    let names = if chosen.is_some() { NAMES } else { CALM };
    let (mut left, mut shown) = (room - names, Vec::new());
    for column in USUAL.into_iter().chain(MORE) {
        let is_usual = USUAL.contains(&column);
        match chosen {
            Some(chosen) if !chosen.contains(&column) => continue,
            Some(_) if column.wide() > left => continue,
            // What comes first has to be there before the next one comes.
            None if !is_usual && column.wide() > left => break,
            _ => {}
        }
        left -= column.wide();
        shown.push(column);
    }
    let wide = |column: Column| {
        // The command line is long, and the names need no more than they have.
        let more = if column == Column::Command { (0.7 * left).max(0.0) } else { 0.0 };
        column.wide() + more.floor()
    };
    ALL.into_iter().filter(|column| shown.contains(column)).map(|column| (column, wide(column))).collect()
}

#[cfg(test)]
mod tests {
    use super::{ALL, Column, MORE, USUAL, fitting};

    fn names(room: f32, chosen: Option<&[Column]>) -> Vec<Column> {
        fitting(room, chosen).into_iter().map(|(column, _)| column).collect()
    }

    #[test]
    fn a_usual_window_is_calm() {
        assert_eq!(names(820.0, None), USUAL);
        assert_eq!(names(580.0, None), USUAL);
        let wide = names(1060.0, None);
        assert_eq!(wide, [Column::User, Column::State, Column::Processor, Column::Memory, Column::Disk]);
        assert_eq!(names(3000.0, None), ALL);
    }

    #[test]
    fn what_somebody_has_chosen_is_there_if_it_fits() {
        let chosen = [Column::Id, Column::Processor, Column::Command];
        assert_eq!(names(820.0, Some(&chosen)), [Column::Command, Column::Id, Column::Processor]);
        // The long one does not fit any more.
        assert_eq!(names(580.0, Some(&chosen)), [Column::Id, Column::Processor]);
        assert_eq!(names(820.0, Some(&[])), []);
        for room in [580.0, 820.0, 1400.0, 4000.0] {
            let sum: f32 = fitting(room, Some(&ALL)).iter().map(|(_, wide)| wide).sum();
            assert!(sum <= room - 200.0, "{room}: {sum}");
        }
    }

    #[test]
    fn each_column_is_known_by_its_word() {
        assert!(ALL.into_iter().all(|column| Column::called(column.word()) == Some(column)));
        assert_eq!((Column::called("odd"), USUAL.len() + MORE.len()), (None, ALL.len()));
    }
}
