//! The small pictures of files, in the folder that all desktops share for them. The program that makes
//! them for the file manager makes ours too; without it, plain pictures get one here.

use super::ask;
use crate::style::data_of;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// How large they are at most, in pixels, and how the folder for them is called.
const SIZE: u32 = 256;
const FOLDER: &str = "large";

const SERVICE: &str = "org.freedesktop.thumbnails.Thumbnailer1";

/// What a small picture could be made of: the address and the kind of a file.
pub type Wish = (String, String);

pub fn can_be_small(kind: &str) -> bool {
    ["image/", "video/", "application/pdf"].iter().any(|known| kind.starts_with(known))
}

fn folder() -> Option<PathBuf> {
    let own = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let cache = own.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    Some(cache.join("thumbnails").join(FOLDER))
}

/// The small picture of a file that was changed last at this time.
pub fn find(address: &str, time: i64) -> Option<PathBuf> {
    let path = folder()?.join(format!("{}.png", md5(address.as_bytes())));
    fits(&path, time).then_some(path)
}

/// Whether it was made of the file as it is now.
fn fits(path: &Path, time: i64) -> bool {
    let Ok(file) = std::fs::File::open(path) else { return false };
    let Ok(reader) = png::Decoder::new(BufReader::new(file)).read_info() else { return false };
    let texts = &reader.info().uncompressed_latin1_text;
    texts.iter().any(|text| text.keyword == "Thumb::MTIME" && text.text.parse() == Ok(time))
}

/// Makes them, and waits a while for them. Whether there are some now.
pub fn make(files: &[(PathBuf, Wish)]) -> bool {
    ask_others(files).unwrap_or_else(|| {
        let made = files
            .iter()
            .filter(|(path, (address, kind))| kind.starts_with("image/") && make_one(path, address));
        made.count() > 0
    })
}

/// Nothing if there is no program that makes them.
fn ask_others(files: &[(PathBuf, Wish)]) -> Option<bool> {
    let list = |part: fn(&Wish) -> &String| {
        let texts = files.iter().map(|(_, wish)| format!("\"{}\"", part(wish).replace(['"', '\\'], "")));
        format!("[{}]", texts.collect::<Vec<_>>().join(","))
    };
    let (addresses, kinds) = (list(|(address, _)| address), list(|(_, kind)| kind));
    let begin = ["gdbus", "call", "--session", "--dest", SERVICE];
    let place = ["--object-path", "/org/freedesktop/thumbnails/Thumbnailer1", "--method"];
    let end = [&format!("{SERVICE}.Queue"), addresses.as_str(), kinds.as_str(), FOLDER, "default", "0"];
    ask(&[&begin[..], &place, &end].concat())?;
    let is_made = |(path, (address, _)): &&(PathBuf, Wish)| {
        time_of(path).is_some_and(|time| find(address, time).is_some())
    };
    let mut count = 0;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(500));
        let now = files.iter().filter(is_made).count();
        // Of some none can be made.
        if now == files.len() || (now > 0 && now == count) {
            return Some(true);
        }
        count = now;
    }
    Some(count > 0)
}

pub fn time_of(path: &Path) -> Option<i64> {
    use std::os::unix::fs::MetadataExt;
    Some(path.metadata().ok()?.mtime())
}

fn make_one(path: &Path, address: &str) -> bool {
    let made = || -> Result<(), Box<dyn std::error::Error>> {
        let time = time_of(path).ok_or("it has gone")?;
        let folder = folder().ok_or("there is no home")?;
        std::fs::DirBuilder::new().recursive(true).create(&folder)?;
        let place = folder.join(format!("{}.png", md5(address.as_bytes())));
        let new = place.with_extension(format!("{}.new", std::process::id()));
        let drawn = draw(path, &new).and_then(|()| sign(&new, address, time));
        let done = drawn.and_then(|()| Ok(std::fs::rename(&new, &place)?));
        if done.is_err() {
            _ = std::fs::remove_file(&new);
        }
        done
    };
    made().inspect_err(|error| eprintln!("{} gets no small picture: {error}", path.display())).is_ok()
}

fn draw(path: &Path, new: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let size = SIZE.to_string();
    let mut command = Command::new("rsvg-convert");
    command.args(["--width", &size, "--height", &size, "--keep-aspect-ratio", "--output"]).arg(new);
    if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("svg")) {
        command.arg("--").arg(path);
        return command.status()?.success().then_some(()).ok_or("it cannot be drawn".into());
    }
    // Its size is not known, so it stands in the middle of a square, and what is empty is cut off later.
    let drawing = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\">\
         <image width=\"{size}\" height=\"{size}\" href=\"{}\"/></svg>",
        data_of(path)?
    );
    let mut child = command.stdin(std::process::Stdio::piped()).spawn()?;
    let written =
        std::io::Write::write_all(&mut child.stdin.take().ok_or("it does not listen")?, drawing.as_bytes());
    let status = child.wait()?;
    written?;
    status.success().then_some(()).ok_or("it cannot be drawn".into())
}

/// Writes into the picture of which file it is, as all programs do that share the folder.
fn sign(path: &Path, address: &str, time: i64) -> Result<(), Box<dyn std::error::Error>> {
    let (width, height, pixels) = without_edges(crate::shell::read_png(path)?);
    let file = std::fs::File::create(path)?;
    std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.add_text_chunk("Thumb::URI".to_string(), address.to_string())?;
    encoder.add_text_chunk("Thumb::MTIME".to_string(), time.to_string())?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    Ok(writer.finish()?)
}

/// Cuts off the rows and columns at the edges in which there is nothing.
fn without_edges((width, height, pixels): (u32, u32, Vec<u8>)) -> (u32, u32, Vec<u8>) {
    let is_there = |x: u32, y: u32| pixels[(y * width + x) as usize * 4 + 3] != 0;
    let is_row = |y: &u32| (0..width).any(|x| is_there(x, *y));
    let is_column = |x: &u32| (0..height).any(|y| is_there(*x, y));
    let (Some(top), Some(bottom)) = ((0..height).find(is_row), (0..height).rfind(is_row)) else {
        return (width, height, pixels);
    };
    let (left, right) = ((0..width).find(is_column).unwrap_or(0), (0..width).rfind(is_column).unwrap_or(0));
    let row = |y: u32| {
        let at = |x: u32| (y * width + x) as usize * 4;
        &pixels[at(left)..at(right + 1)]
    };
    (right - left + 1, bottom - top + 1, (top..=bottom).flat_map(row).copied().collect())
}

/// The names in the shared folder are made with it. It keeps nothing secret.
fn md5(text: &[u8]) -> String {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut state: [u32; 4] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    let mut bytes = text.to_vec();
    bytes.push(0x80);
    bytes.resize((bytes.len() + 8).next_multiple_of(64) - 8, 0);
    bytes.extend((text.len() as u64 * 8).to_le_bytes());
    for part in bytes.as_chunks::<64>().0 {
        let words = part.as_chunks::<4>().0;
        let [mut a, mut b, mut c, mut d] = state;
        for step in 0..64 {
            let (mixed, word) = match step / 16 {
                0 => ((b & c) | (!b & d), step),
                1 => ((d & b) | (!d & c), (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), (7 * step) % 16),
            };
            let constant = (((step + 1) as f64).sin().abs() * 4_294_967_296.0) as u32;
            let sum =
                a.wrapping_add(mixed).wrapping_add(constant).wrapping_add(u32::from_le_bytes(words[word]));
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(TURNS[step / 16][step % 4]));
        }
        for (sum, part) in state.iter_mut().zip([a, b, c, d]) {
            *sum = sum.wrapping_add(part);
        }
    }
    state.iter().flat_map(|part| part.to_le_bytes()).map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_those_of_all_programs() {
        assert_eq!(md5(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5(b"The quick brown fox jumps over the lazy dog"), "9e107d9d372bb6826bd81d3542a419d6");
        // The example in the specification.
        assert_eq!(md5(b"file:///home/jens/photos/me.png"), "c6ee772d9e49320e97ec29a7eb5b1697");
        for length in 54..67 {
            assert_eq!(md5(&vec![b'a'; length]).len(), 32);
        }
    }

    #[test]
    fn empty_edges_go() {
        let mut pixels = vec![0; 4 * 3 * 4];
        for (x, y) in [(1, 1), (2, 1)] {
            pixels[(y * 4 + x) * 4..][..4].copy_from_slice(&[x as u8, 2, 3, 255]);
        }
        assert_eq!(without_edges((4, 3, pixels)), (2, 1, vec![1, 2, 3, 255, 2, 2, 3, 255]));
        assert_eq!(without_edges((2, 1, vec![0; 8])), (2, 1, vec![0; 8]));
    }

    #[test]
    fn one_belongs_to_a_file_as_it_was() {
        let path = std::env::temp_dir().join(format!("plumora-small-{}.png", std::process::id()));
        let mut encoder = png::Encoder::new(std::fs::File::create(&path).unwrap(), 2, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&[9; 8]).unwrap();
        assert!(!fits(&path, 1234));
        sign(&path, "file:///a", 1234).unwrap();
        assert!(fits(&path, 1234) && !fits(&path, 1235));
        assert_eq!(crate::shell::read_png(&path).unwrap(), (2, 1, vec![9; 8]));
        std::fs::write(&path, "no picture").unwrap();
        assert!(!fits(&path, 1234));
        std::fs::remove_file(path).unwrap();
    }
}
