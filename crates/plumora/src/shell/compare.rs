//! What is in a file, and what is different in the one of today.

use super::parts::read_png;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Whether a line is in both, only in the file that is shown, or only in that of today.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Both,
    Here,
    Today,
    /// Lines that are the same are left out here.
    Gap,
}

#[derive(Debug, PartialEq)]
pub enum Look {
    /// The lines, and how many are only here and only in the file of today.
    Lines(Vec<(Side, String)>, usize, usize),
    /// The text is the same.
    Same(Vec<(Side, String)>),
    /// How wide and how high it is, and its colors.
    Picture(u32, u32, Vec<u8>),
    /// Nothing of it can be shown.
    Nothing,
}

/// Of a file no more is read.
const MOST: u64 = 256 << 10;
/// So many lines are shown.
const LINES: usize = 300;
/// A picture is shown at most so wide and high.
const SIDE: u32 = 560;
/// How many lines stand around a change.
const AROUND: usize = 2;

pub fn look(file: &Path, today: Option<&Path>) -> Look {
    if file.extension().is_some_and(|end| end.eq_ignore_ascii_case("png")) {
        return match read_png(file) {
            Ok(picture) => smaller(picture),
            Err(_) => Look::Nothing,
        };
    }
    let Some(here) = text_of(file) else { return Look::Nothing };
    let lines = |text: &str| short(text.lines().map(|line| (Side::Both, line)));
    match today.and_then(|today| Some((text_of(today)?, today))) {
        Some((there, today)) => match compare(&here, &there) {
            // What is different comes later than what was read.
            Look::Same(_) if !is_same(file, today) => Look::Lines(lines(&here), 0, 0),
            look => look,
        },
        None => Look::Lines(lines(&here), 0, 0),
    }
}

/// Whether two files are the same behind the part that is read for the page.
fn is_same(one: &Path, other: &Path) -> bool {
    let open = |file: &Path| {
        let mut file = std::fs::File::open(file).ok()?;
        let length = file.metadata().ok()?.len();
        file.seek(SeekFrom::Start(MOST.min(length))).ok()?;
        Some((length, BufReader::new(file)))
    };
    let (Some((one_length, one)), Some((other_length, other))) = (open(one), open(other)) else {
        return false;
    };
    if one_length.max(other_length) <= MOST {
        return true;
    }
    one_length == other_length
        && one.bytes().zip(other.bytes()).all(|(a, b)| matches!((a, b), (Ok(a), Ok(b)) if a == b))
}

/// Every new point is the middle of those that it stands for.
fn smaller((width, height, pixels): (u32, u32, Vec<u8>)) -> Look {
    let part = SIDE as f32 / width.max(height).max(1) as f32;
    if part >= 1.0 {
        return Look::Picture(width, height, pixels);
    }
    let new = |side: u32| ((side as f32 * part) as usize).max(1);
    let (wide, high) = (new(width), new(height));
    let (width, height) = (width as usize, height as usize);
    let (points, _) = pixels.as_chunks::<4>();
    let mut small = Vec::with_capacity(wide * high * 4);
    for y in 0..high {
        let rows = y * height / high..((y + 1) * height).div_ceil(high);
        for x in 0..wide {
            let columns = x * width / wide..((x + 1) * width).div_ceil(wide);
            let (mut sum, mut count) = ([0_u32; 4], 0);
            for row in rows.clone() {
                for point in &points[row * width + columns.start..row * width + columns.end] {
                    sum.iter_mut().zip(point).for_each(|(sum, part)| *sum += u32::from(*part));
                    count += 1;
                }
            }
            small.extend(sum.map(|sum| (sum / count) as u8));
        }
    }
    Look::Picture(wide as u32, high as u32, small)
}

fn text_of(file: &Path) -> Option<String> {
    // A pipe would never end, and a folder has no text.
    if !std::fs::metadata(file).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file).ok()?.take(MOST).read_to_end(&mut bytes).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    match String::from_utf8(bytes) {
        Ok(text) => Some(text),
        // It may have been cut in a letter.
        Err(error) if error.utf8_error().error_len().is_none() => {
            let end = error.utf8_error().valid_up_to();
            Some(String::from_utf8_lossy(&error.as_bytes()[..end]).into_owned())
        }
        Err(_) => None,
    }
}

fn short<'a>(lines: impl Iterator<Item = (Side, &'a str)>) -> Vec<(Side, String)> {
    let clean =
        |line: &str| line.replace('\t', "    ").chars().filter(|c| !c.is_control()).take(240).collect();
    lines.take(LINES).map(|(side, line)| (side, clean(line))).collect()
}

fn compare(here: &str, today: &str) -> Look {
    let (a, b): (Vec<&str>, Vec<&str>) = (here.lines().collect(), today.lines().collect());
    if a == b {
        return Look::Same(short(a.into_iter().map(|line| (Side::Both, line))));
    }
    let start = a.iter().zip(&b).take_while(|(one, other)| one == other).count();
    let most = a.len().min(b.len()) - start;
    let end = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(one, other)| one == other).count();
    let mut all: Vec<(Side, &str)> = a[..start].iter().map(|line| (Side::Both, *line)).collect();
    all.extend(middle(&a[start..a.len() - end], &b[start..b.len() - end]));
    all.extend(a[a.len() - end..].iter().map(|line| (Side::Both, *line)));
    let count = |side: Side| all.iter().filter(|(known, _)| *known == side).count();
    let (more, less) = (count(Side::Here), count(Side::Today));
    Look::Lines(short(near(&all).into_iter()), more, less)
}

/// The longest row of lines that is in both, and what is around them.
fn middle<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<(Side, &'a str)> {
    let only = |lines: &[&'a str], side: Side| lines.iter().map(|line| (side, *line)).collect::<Vec<_>>();
    // Two long texts without much in common would take too long.
    if a.len() * b.len() > 4_000_000 {
        return [only(b, Side::Today), only(a, Side::Here)].concat();
    }
    let wide = b.len() + 1;
    let mut best = vec![0_u32; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            best[i * wide + j] = if a[i] == b[j] {
                best[(i + 1) * wide + j + 1] + 1
            } else {
                best[(i + 1) * wide + j].max(best[i * wide + j + 1])
            };
        }
    }
    let (mut i, mut j, mut all) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            all.push((Side::Both, a[i]));
            (i, j) = (i + 1, j + 1);
        } else if best[i * wide + j + 1] >= best[(i + 1) * wide + j] {
            all.push((Side::Today, b[j]));
            j += 1;
        } else {
            all.push((Side::Here, a[i]));
            i += 1;
        }
    }
    all.extend(only(&b[j..], Side::Today));
    all.extend(only(&a[i..], Side::Here));
    all
}

/// The changes with a few lines around them, and a gap for what is left out.
fn near<'a>(all: &[(Side, &'a str)]) -> Vec<(Side, &'a str)> {
    let is_near = |index: usize| {
        let around = index.saturating_sub(AROUND)..(index + AROUND + 1).min(all.len());
        all[around].iter().any(|(side, _)| *side != Side::Both)
    };
    let mut kept: Vec<(Side, &str)> = Vec::new();
    for (index, line) in all.iter().enumerate() {
        if is_near(index) {
            kept.push(*line);
        } else if kept.last().is_none_or(|(side, _)| *side != Side::Gap) {
            kept.push((Side::Gap, ""));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use Side::*;

    #[test]
    fn only_what_is_different_stands_out() {
        let Look::Lines(lines, more, less) = compare("a\nb\nc\nd", "a\nx\nc\nd\ne") else { panic!() };
        let seen: Vec<(Side, &str)> = lines.iter().map(|(side, line)| (*side, line.as_str())).collect();
        assert_eq!(seen, [(Both, "a"), (Today, "x"), (Here, "b"), (Both, "c"), (Both, "d"), (Today, "e")]);
        assert_eq!((more, less), (1, 2));
        assert!(matches!(compare("a\n", "a"), Look::Same(lines) if lines.len() == 1));
        assert!(matches!(compare("", "a"), Look::Lines(_, 0, 1)));
        assert!(matches!(compare("a\na\na", "a"), Look::Lines(_, 2, 0)));
    }

    #[test]
    fn what_is_the_same_is_left_out() {
        let text = |changed: &str| {
            let line = |n: i32| if n == 25 { changed.to_string() } else { n.to_string() };
            (0..50).map(line).collect::<Vec<String>>().join("\n")
        };
        let Look::Lines(lines, 1, 1) = compare(&text("old"), &text("new")) else { panic!() };
        assert_eq!(lines.first(), Some(&(Gap, String::new())));
        assert_eq!(lines.last(), Some(&(Gap, String::new())));
        assert_eq!(lines.len(), 2 + 2 * AROUND + 2);
    }

    #[test]
    fn a_large_picture_is_made_smaller() {
        let picture =
            |width: u32, height: u32| (width, height, [10, 20, 30, 255].repeat((width * height) as usize));
        let Look::Picture(wide, high, points) = smaller(picture(1400, 700)) else { panic!() };
        assert_eq!((wide, high, points.len()), (560, 280, 560 * 280 * 4));
        assert_eq!(points[..4], [10, 20, 30, 255]);
        assert!(matches!(smaller(picture(20, 10)), Look::Picture(20, 10, _)));
        assert!(matches!(smaller(picture(3000, 1)), Look::Picture(560, 1, _)));
        assert!(matches!(smaller(picture(0, 0)), Look::Picture(0, 0, _)));
    }

    #[test]
    fn only_texts_are_read() {
        let folder = std::env::temp_dir().join(format!("undora-look-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            std::fs::write(folder.join(name), bytes).unwrap();
            look(&folder.join(name), None)
        };
        assert_eq!(file("a.bin", b"a\0b"), Look::Nothing);
        assert_eq!(file("b.txt", b"\xff\xfe"), Look::Nothing);
        assert_eq!(file("c.PNG", b"no picture"), Look::Nothing);
        assert_eq!(file("d.txt", "ก\tข".as_bytes()), Look::Lines(vec![(Both, "ก    ข".to_string())], 0, 0));
        assert_eq!([look(&folder, None), look(&folder.join("none"), None)], [Look::Nothing, Look::Nothing]);
        // A long one is cut, also within a letter.
        let Look::Lines(lines, ..) = file("e.txt", "ก".repeat(MOST as usize).as_bytes()) else { panic!() };
        assert_eq!(lines[0].1.chars().count(), 240);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_was_not_read_is_not_the_same() {
        let folder = std::env::temp_dir().join(format!("plumora-compare-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (here, today) = (folder.join("here"), folder.join("today"));
        let start = "a\n".repeat(MOST as usize / 2);
        std::fs::write(&here, format!("{start}b\n")).unwrap();
        std::fs::write(&today, format!("{start}c\n")).unwrap();
        assert!(!matches!(look(&here, Some(&today)), Look::Same(_)));
        std::fs::write(&today, format!("{start}b\n")).unwrap();
        assert!(matches!(look(&here, Some(&today)), Look::Same(_)));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
