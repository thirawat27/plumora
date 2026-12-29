//! Where everything stands: a cell for each, and other ones for each size of the screen.

use super::{Item, OsStr, OsStrExt};
use std::collections::{HashMap, HashSet};

/// A column and a row, from the first corner.
pub type Cell = (u32, u32);

/// For so many sizes of a screen the places are kept.
const MOST: usize = 8;

/// The name of a file as text that is a line for itself. Every name has another one.
pub fn key_of(name: &OsStr) -> String {
    let mut key = String::new();
    for part in name.as_bytes().utf8_chunks() {
        for letter in part.valid().chars() {
            if letter.is_control() || letter == '%' {
                let mut bytes = [0; 4];
                key.extend(letter.encode_utf8(&mut bytes).bytes().map(|byte| format!("%{byte:02X}")));
            } else {
                key.push(letter);
            }
        }
        key.extend(part.invalid().iter().map(|byte| format!("%{byte:02X}")));
    }
    key
}

/// The places on every screen, the one that was used last first.
#[derive(Debug, Default, PartialEq)]
pub struct Places(Vec<(Cell, HashMap<String, Cell>)>);

impl Places {
    /// Each size begins with a line such as `= 1920x1026`.
    pub fn read(text: &str) -> Self {
        let mut all: Vec<(Cell, HashMap<String, Cell>)> = Vec::new();
        let mut rest = text;
        while let Some((head, after)) = rest.split_once('\n') {
            let end =
                after.split_inclusive('\n').take_while(|line| !line.starts_with("= ")).map(str::len).sum();
            let (cells, next) = after.split_at(end);
            let size = head.trim_end().strip_prefix("= ").and_then(|size| size.split_once('x'));
            let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
            all.extend(size.map(|size| (size, read_cells(cells))));
            rest = next;
        }
        Self(all)
    }

    pub fn write(&self) -> String {
        let write =
            |((x, y), cells): &(Cell, HashMap<String, Cell>)| format!("= {x}x{y}\n{}", write_cells(cells));
        self.0.iter().map(write).collect()
    }

    /// Those of a screen of this size. One that is new begins as the last one was.
    pub fn of(&mut self, size: Cell) -> &mut HashMap<String, Cell> {
        match self.0.iter().position(|(known, _)| *known == size) {
            Some(at) => self.0[..=at].rotate_right(1),
            None => {
                let cells = self.0.first().map(|(_, cells)| cells.clone()).unwrap_or_default();
                self.0.insert(0, (size, cells));
                self.0.truncate(MOST);
            }
        }
        &mut self.0[0].1
    }

    pub fn each(&mut self) -> impl Iterator<Item = &mut HashMap<String, Cell>> {
        self.0.iter_mut().map(|(_, cells)| cells)
    }
}

/// Gives everything a cell: the one that it had, or the first that is free, down the first column and then
/// down the next. What finds no room gets none. In some cells stands only what was put there by hand.
pub fn arrange(
    keys: &[&str],
    had: &HashMap<String, Cell>,
    (columns, rows): Cell,
    by_hand: &[Cell],
) -> Vec<Option<Cell>> {
    let mut taken = HashSet::new();
    let mut cells: Vec<Option<Cell>> = keys
        .iter()
        .map(|key| {
            let cell = had.get(*key).copied().filter(|(column, row)| *column < columns && *row < rows);
            cell.filter(|cell| taken.insert(*cell))
        })
        .collect();
    let mut free = (0..columns).flat_map(|column| (0..rows).map(move |row| (column, row)));
    for cell in cells.iter_mut().filter(|cell| cell.is_none()) {
        *cell = free.find(|cell| !taken.contains(cell) && !by_hand.contains(cell));
    }
    cells
}

/// The same, but if there is not enough room, the last cell stays free for what leads to the rest.
pub fn arrange_all(
    keys: &[&str],
    had: &HashMap<String, Cell>,
    grid: Cell,
    by_hand: &[Cell],
) -> (Vec<Option<Cell>>, Option<Cell>) {
    let cells = arrange(keys, had, grid, by_hand);
    if cells.iter().all(Option::is_some) {
        return (cells, None);
    }
    let mut all = (0..grid.0).flat_map(|column| (0..grid.1).map(move |row| (column, row)));
    let last = all.rfind(|cell| !by_hand.contains(cell)).unwrap_or((grid.0 - 1, grid.1 - 1));
    let had = had.iter().filter(|(_, cell)| **cell != last).map(|(key, cell)| (key.clone(), *cell)).collect();
    let mut cells = arrange(keys, &had, grid, by_hand);
    cells.iter_mut().filter(|cell| **cell == Some(last)).for_each(|cell| *cell = None);
    (cells, Some(last))
}

/// The cells as they are kept: a line for each, with the name at its end.
pub fn write_cells(cells: &HashMap<String, Cell>) -> String {
    // Such a name would be a line of its own.
    let cells = cells.iter().filter(|(key, _)| !key.contains('\n'));
    let mut cells: Vec<(&Cell, &String)> = cells.map(|(key, cell)| (cell, key)).collect();
    cells.sort();
    cells.iter().map(|((column, row), key)| format!("{column} {row} {key}\n")).collect()
}

pub fn read_cells(text: &str) -> HashMap<String, Cell> {
    let read = |line: &str| {
        let (column, rest) = line.split_once(' ')?;
        let (row, key) = rest.split_once(' ')?;
        Some((key.to_string(), (column.parse().ok()?, row.parse().ok()?)))
    };
    text.lines().filter_map(read).collect()
}

/// Gives a file that was renamed the cell of its old name: exactly one has gone, and one has come.
pub fn follow_name(cells: &mut HashMap<String, Cell>, before: &[Item], now: &[Item]) {
    let only = |these: &[Item], others: &[Item]| {
        let others: HashSet<&str> = others.iter().map(|item| item.key.as_str()).collect();
        let mut new = these.iter().filter(|item| !others.contains(item.key.as_str()));
        new.next().filter(|_| new.next().is_none()).map(|item| item.key.clone())
    };
    if let (Some(old), Some(new)) = (only(before, now), only(now, before))
        && !cells.contains_key(&new)
        && let Some(cell) = cells.remove(&old)
    {
        cells.insert(new, cell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_has_a_key_of_its_own() {
        let key = |name: &[u8]| key_of(OsStr::from_bytes(name));
        assert_eq!(key("ไฟล์ 1.txt".as_bytes()), "ไฟล์ 1.txt");
        assert_eq!(key(b"two\nlines"), "two%0Alines");
        assert_eq!(key(b"two%0Alines"), "two%250Alines");
        assert_eq!(key(b"odd\xFF\xFE"), "odd%FF%FE");
        assert_ne!(key(b"odd\xFF"), key(b"odd\xFE"));
        // As a line in the file it stays one.
        assert!(!key("a\u{85}b\u{2028}".as_bytes()).contains('\u{85}'));
    }

    #[test]
    fn each_screen_has_its_places() {
        let mut places = Places::default();
        places.of((1920, 1026)).insert("a = b".to_string(), (3, 2));
        // A new one begins as the last was, and goes its own way.
        assert_eq!(places.of((1024, 714))["a = b"], (3, 2));
        places.of((1024, 714)).insert("a = b".to_string(), (0, 1));
        assert_eq!(places.of((1920, 1026))["a = b"], (3, 2));
        let text = places.write();
        assert!(text.starts_with("= 1920x1026\n3 2 a = b\n= 1024x714\n"), "{text}");
        let again = Places::read(&text);
        assert_eq!((again.0.len(), &again), (2, &places));
        for size in 0..20 {
            places.of((size, size));
        }
        assert_eq!(places.0.len(), MOST);
        assert_eq!(Places::read("0 0 old\n= x\n0 0 a\n"), Places::default());
    }

    #[test]
    fn nothing_is_lost_on_a_small_screen() {
        let had = HashMap::from([("c".to_string(), (1, 1))]);
        let (cells, more) = arrange_all(&["a", "b", "c", "d"], &had, (2, 2), &[]);
        assert_eq!((cells.iter().flatten().count(), more), (4, None));
        let (cells, more) = arrange_all(&["a", "b", "c", "d", "e"], &had, (2, 2), &[]);
        assert_eq!(cells, [Some((0, 0)), Some((0, 1)), Some((1, 0)), None, None]);
        assert_eq!(more, Some((1, 1)));
        assert_eq!(arrange_all(&["a", "b"], &had, (1, 1), &[]), (vec![None, None], Some((0, 0))));
        // Below the clock stands only what was put there, and the way to the rest is beside it.
        let clock = [(1, 1)];
        assert_eq!(arrange_all(&["x", "y", "z"], &HashMap::new(), (2, 2), &clock).0[2], Some((1, 0)));
        let (cells, more) = arrange_all(&["w", "x", "y", "z"], &HashMap::new(), (2, 2), &clock);
        assert_eq!((cells, more), (vec![Some((0, 0)), Some((0, 1)), None, None], Some((1, 0))));
    }

    #[test]
    fn a_file_with_the_ends_of_windows_is_read_too() {
        let text = "= 1920x1026\r\n0 0 a\r\n0 1 b\r\n= 800x600\r\n2 3 a\r\n";
        let there = Places::read(text).0;
        assert_eq!(
            there.iter().map(|(size, cells)| (*size, cells.len())).collect::<Vec<_>>(),
            [((1920, 1026), 2), ((800, 600), 1)]
        );
        assert_eq!(there[1].1.get("a"), Some(&(2, 3)));
    }
}
