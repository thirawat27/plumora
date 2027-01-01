//! Ends a program that is in the way.

use std::collections::HashSet;
use std::io;

use plumora_busy::{How, Look, Of, Process, end};

/// Only those of it are asked that have started the others, which they end in order.
pub fn ask_to_end(look: &Look, who: &Of) -> io::Result<()> {
    let numbers = look.works.iter().filter(|work| work.of == *who).flat_map(|work| &work.all).copied();
    let numbers: HashSet<u32> = numbers.collect();
    let all: Vec<&Process> = look.reading.all.iter().map(|(process, _)| process).collect();
    first(&all, &numbers).into_iter().try_for_each(|process| end(process, How::Asks))
}

fn first<'a>(all: &[&'a Process], numbers: &HashSet<u32>) -> Vec<&'a Process> {
    let is = |process: &&&Process| numbers.contains(&process.id) && !numbers.contains(&process.parent);
    all.iter().filter(is).copied().collect()
}

#[cfg(test)]
mod tests {
    use plumora_busy::Process;

    use super::first;

    #[test]
    fn only_the_first_ones_of_a_program_are_asked() {
        let of = |id, parent| Process { id, parent, ..Process::default() };
        let all = [of(5, 1), of(6, 5), of(7, 6), of(9, 2), of(10, 1)];
        let found = first(&all.iter().collect::<Vec<_>>(), &[5, 6, 7, 9].into());
        assert_eq!(found.iter().map(|process| process.id).collect::<Vec<_>>(), [5, 9]);
    }
}
