//! Takes the files out of an archive that somebody has made whom nobody knows: nothing lands outside of the
//! folder, no link leads out of it, and nothing fills the disk.

use std::fs::{self, File};
use std::io::{BufReader, Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// How long a name may be that stands in a block of its own.
const LONGEST_NAME: u64 = 1 << 16;

/// What an archive may bring.
#[derive(Clone, Copy)]
pub struct Rules {
    /// The largest archive, and all that may come out of it, in bytes.
    pub largest: u64,
    pub most: u64,
    pub files: usize,
    /// How many parts a name may have, and how many bytes.
    pub depth: usize,
    pub name: usize,
    /// For programs: nothing but files, each name only once, and whoever can be run stays so. Anything else,
    /// such as a link, a device or an archive without its end, makes the whole a wrong one.
    pub only_files: bool,
}

/// For themes. The largest one of icons that is known has a hundred thousand files, most of them links.
pub const THEME: Rules = Rules {
    largest: 512 << 20,
    most: 1 << 30,
    files: 400_000,
    depth: 24,
    name: LONGEST_NAME as usize,
    only_files: false,
};

impl Rules {
    /// Also what is skipped takes its time: a small file can say much about nothing. A file has two blocks for itself,
    /// and two more if its name is long.
    fn whole(&self) -> u64 {
        self.most.saturating_add((self.files as u64) << 11)
    }
}

fn wrong(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

/// Takes everything out of an archive, `tar` in any of the usual packings or `zip`, into a folder that is
/// there and empty.
pub fn unpack(archive: &Path, into: &Path, rules: Rules) -> Result<()> {
    let about = fs::metadata(archive)?;
    if !about.is_file() || about.len() > rules.largest {
        return Err(wrong("this is no file, or it is too large"));
    }
    let mut start = Vec::new();
    File::open(archive)?.take(512).read_to_end(&mut start)?;
    let mut place = Place::new(into, rules);
    let whole = rules.whole();
    let packing = match &start[..] {
        [b'P', b'K', 3, 4, ..] => {
            zip(archive, &mut place)?;
            return place.tie();
        }
        [0x1F, 0x8B, ..] => Some("gzip"),
        [0xFD, b'7', b'z', b'X', b'Z', 0, ..] => Some("xz"),
        [0x28, 0xB5, 0x2F, 0xFD, ..] => Some("zstd"),
        [b'B', b'Z', b'h', ..] => Some("bzip2"),
        _ if start.get(257..262) == Some(b"ustar") => None,
        _ => return Err(wrong("this is no archive that can be read here")),
    };
    match packing {
        None => {
            let is_whole = tar(BufReader::new(File::open(archive)?).take(whole), &mut place)?;
            if !is_whole && rules.only_files {
                return Err(wrong("the archive ends too early"));
            }
        }
        Some(program) => {
            let mut open = Opened::new(program, Stdio::from(File::open(archive)?))?;
            let is_whole = tar(BufReader::new(open.output()?).take(whole), &mut place)?;
            // Without the mark at the end only the program knows whether something is missing.
            if !is_whole && (rules.only_files || !open.0.wait()?.success()) {
                return Err(wrong("the archive ends too early"));
            }
        }
    }
    place.tie()
}

/// A program that takes something out of its packing. It ends when nobody needs it any longer.
struct Opened(Child);

impl Opened {
    fn new(program: &str, input: Stdio) -> Result<Self> {
        let mut command = Command::new(program);
        command.arg("-dc").stdin(input).stdout(Stdio::piped()).stderr(Stdio::null());
        let child = command.spawn().map_err(|error| Error::new(error.kind(), program.to_string()))?;
        Ok(Self(child))
    }

    fn output(&mut self) -> Result<std::process::ChildStdout> {
        self.0.stdout.take().ok_or_else(|| wrong("the archive cannot be opened"))
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
    }
}

/// The folder that is filled.
pub struct Place {
    root: PathBuf,
    rules: Rules,
    /// Links are made when all files are there: nothing is ever written through one.
    links: Vec<(PathBuf, String)>,
    count: usize,
    /// How many bytes may still come.
    left: u64,
}

/// A name from an archive as a way that goes only down, or nothing if it is the folder itself.
fn way(name: &str, rules: &Rules) -> Result<Option<PathBuf>> {
    let mut way = PathBuf::new();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(part) => way.push(part),
            Component::CurDir => {}
            _ => return Err(wrong("a name in the archive leads out of it")),
        }
    }
    if name.contains(char::is_control)
        || name.len() > rules.name
        || way.components().count() > rules.depth
        || rules.only_files && name.contains('\\')
    {
        return Err(wrong("a name in the archive is not possible"));
    }
    Ok((!way.as_os_str().is_empty()).then_some(way))
}

impl Place {
    pub fn new(root: &Path, rules: Rules) -> Self {
        Self { root: root.to_path_buf(), rules, links: Vec::new(), count: 0, left: rules.most }
    }

    fn next(&mut self) -> Result<()> {
        self.count += 1;
        if self.count > self.rules.files {
            Err(wrong("there are too many files in the archive"))
        } else {
            Ok(())
        }
    }

    /// Something that is neither a file nor a folder.
    fn other(&mut self) -> Result<()> {
        if self.rules.only_files {
            return Err(wrong("there is a link or a device in it, and only files may be there"));
        }
        self.next()
    }

    fn folder(&mut self, name: &str) -> Result<()> {
        self.next()?;
        let way = way(name, &self.rules)?;
        // Those with files come with them, and the others are of no use.
        way.filter(|_| !self.rules.only_files).map_or(Ok(()), |way| fs::create_dir_all(self.root.join(way)))
    }

    /// `runs` says whether it is a program.
    pub fn file(&mut self, name: &str, (size, runs): (u64, bool), from: &mut impl Read) -> Result<()> {
        self.next()?;
        self.left = self.left.checked_sub(size).ok_or_else(|| wrong("the archive is too large"))?;
        let way = way(name, &self.rules)?.ok_or_else(|| wrong("a file has no name"))?;
        let place = self.root.join(way);
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder)?;
        }
        // Two with one name: the later one counts, as with the program `tar`.
        if !self.rules.only_files && place.symlink_metadata().is_ok_and(|there| there.is_file()) {
            fs::remove_file(&place)?;
        }
        let mode = if runs && self.rules.only_files { 0o755 } else { 0o644 };
        let mut file = File::options().write(true).create_new(true).mode(mode).open(&place)?;
        if std::io::copy(&mut from.take(size), &mut file)? < size {
            return Err(wrong("the archive ends too early"));
        }
        Ok(())
    }

    fn link(&mut self, name: &str, target: &str) -> Result<()> {
        self.other()?;
        if let Some(way) = way(name, &self.rules)? {
            self.links.push((way, target.to_string()));
        }
        Ok(())
    }

    /// The same file under another name.
    fn twin(&mut self, name: &str, target: &str) -> Result<()> {
        self.other()?;
        let (Some(way), Some(target)) = (way(name, &self.rules)?, way(target, &self.rules)?) else {
            return Ok(());
        };
        let (place, target) = (self.root.join(way), self.root.join(target));
        if !target.symlink_metadata().is_ok_and(|there| there.is_file()) {
            return Ok(());
        }
        if let Some(folder) = place.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::hard_link(target, place)
    }

    /// Makes the links, and takes away those that lead out of the folder below the root in which they are,
    /// or to nothing.
    fn tie(self) -> Result<()> {
        let mut made = Vec::new();
        for (way, target) in &self.links {
            let place = self.root.join(way);
            // A link in the way to this one could lead out, and this one would be made there.
            let is_through_link = way.ancestors().skip(1).any(|above| self.root.join(above).is_symlink());
            if Path::new(target).is_absolute()
                || target.is_empty()
                || is_through_link
                || place.symlink_metadata().is_ok()
            {
                continue;
            }
            if let Some(folder) = place.parent() {
                fs::create_dir_all(folder)?;
            }
            std::os::unix::fs::symlink(target, &place)?;
            made.push((way, place));
        }
        let root = fs::canonicalize(&self.root)?;
        for (way, place) in made {
            let own = way.components().next().map_or(root.clone(), |first| root.join(first));
            // Only the system knows where a link through another link ends.
            if !fs::canonicalize(&place).is_ok_and(|end| end.starts_with(&own)) {
                fs::remove_file(&place)?;
            }
        }
        Ok(())
    }
}

// ---- tar

const BLOCK: usize = 512;

/// The text in a field, which ends at the first zero.
fn text(field: &[u8]) -> Result<String> {
    let end = field.iter().position(|byte| *byte == 0).unwrap_or(field.len());
    String::from_utf8(field[..end].to_vec()).map_err(|_| wrong("a name in the archive cannot be read"))
}

/// A number, written with the digits 0 to 7.
fn number(field: &[u8]) -> Result<u64> {
    let text = text(field)?;
    let digits = text.trim();
    if digits.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(digits, 8).map_err(|_| wrong("a number in the archive cannot be read"))
}

/// Whether there is a block. After the last one the archive may simply end.
fn next_block(from: &mut impl Read, block: &mut [u8; BLOCK]) -> Result<bool> {
    let mut filled = 0;
    while filled < BLOCK {
        match from.read(&mut block[filled..])? {
            0 if filled == 0 => return Ok(false),
            0 => return Err(wrong("the archive ends too early")),
            count => filled += count,
        }
    }
    Ok(true)
}

fn skip(from: &mut impl Read, size: u64) -> Result<()> {
    let skipped = std::io::copy(&mut from.take(size), &mut std::io::sink())?;
    if skipped < size { Err(wrong("the archive ends too early")) } else { Ok(()) }
}

/// Returns whether the mark was there that stands at the end.
fn tar(mut from: impl Read, place: &mut Place) -> Result<bool> {
    let mut block = [0; BLOCK];
    // What stands before an entry about its name, its target and its size.
    let (mut long_name, mut long_target, mut long_size) = (None, None, None);
    let mut is_first = true;
    while next_block(&mut from, &mut block)? {
        if block.iter().all(|byte| *byte == 0) {
            return if is_first { Err(wrong("the archive is empty")) } else { Ok(true) };
        }
        let sum: u64 = block
            .iter()
            .enumerate()
            .map(|(at, byte)| if (148..156).contains(&at) { 32 } else { u64::from(*byte) })
            .sum();
        if number(&block[148..156])? != sum {
            return Err(wrong(if is_first { "this is no archive" } else { "the archive is damaged" }));
        }
        is_first = false;
        let own_size = number(&block[124..136])?;
        let padding = |size: u64| size.next_multiple_of(BLOCK as u64) - size;
        let kind = block[156];
        if matches!(kind, b'L' | b'K' | b'x') {
            if own_size > LONGEST_NAME {
                return Err(wrong("a name in the archive is too long"));
            }
            let mut bytes = Vec::new();
            (&mut from).take(own_size).read_to_end(&mut bytes)?;
            skip(&mut from, padding(own_size))?;
            match kind {
                b'L' => long_name = Some(text(&bytes)?),
                b'K' => long_target = Some(text(&bytes)?),
                _ => {
                    for (key, value) in lines_of_pax(&bytes) {
                        match key {
                            "path" => long_name = Some(value.to_string()),
                            "linkpath" => long_target = Some(value.to_string()),
                            "size" => long_size = value.parse().ok(),
                            _ => {}
                        }
                    }
                }
            }
            continue;
        }
        let short = || -> Result<String> {
            let (name, before) = (text(&block[..100])?, text(&block[345..500])?);
            // The field in front belongs to the newer form alone.
            let is_new = &block[257..263] == b"ustar\0" && !before.is_empty();
            Ok(if is_new { format!("{before}/{name}") } else { name })
        };
        let name = long_name.take().map_or_else(short, Ok)?;
        let target = long_target.take().map_or_else(|| text(&block[157..257]), Ok)?;
        let size = long_size.take().unwrap_or(own_size);
        match kind {
            // The oldest form has no kind for a folder.
            0 | b'0' | b'7' if !name.ends_with('/') => {
                let runs = place.rules.only_files && number(&block[100..108])? & 0o100 != 0;
                place.file(&name, (size, runs), &mut from)?;
                skip(&mut from, padding(size))?;
                continue;
            }
            b'5' | 0 | b'0' => place.folder(&name)?,
            b'2' => place.link(&name, &target)?,
            b'1' => place.twin(&name, &target)?,
            // It is about all others.
            b'g' => place.next()?,
            // Devices and the like are not for a theme.
            _ => place.other()?,
        }
        // A link has no contents, whatever it says about its size.
        if !matches!(kind, b'1' | b'2') {
            skip(&mut from, size.saturating_add(padding(size)))?;
        }
    }
    if is_first { Err(wrong("the archive is empty")) } else { Ok(false) }
}

/// Lines such as `30 path=name`, of which each begins with its own length.
fn lines_of_pax(bytes: &[u8]) -> Vec<(&str, &str)> {
    let (mut rest, mut lines) = (bytes, Vec::new());
    while let Some(gap) = rest.iter().position(|byte| *byte == b' ') {
        let length = std::str::from_utf8(&rest[..gap]).ok().and_then(|text| text.parse::<usize>().ok());
        // The last line can have lost its end.
        let end = length
            .filter(|length| *length > gap + 1)
            .map(|length| if length == rest.len() + 1 { rest.len() } else { length });
        let Some(line) = end.and_then(|end| rest.get(gap + 1..end)) else { break };
        let line = std::str::from_utf8(line).unwrap_or_default().trim_end_matches('\n');
        lines.extend(line.split_once('='));
        rest = &rest[end.unwrap_or(rest.len())..];
    }
    lines
}

/// Writes a small archive: each file with its name, which has at most a hundred letters.
pub fn pack(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut all = Vec::new();
    for (name, bytes) in files {
        let mut head = [0; BLOCK];
        let mut put = |at: usize, text: &[u8]| head[at..at + text.len()].copy_from_slice(text);
        put(0, &name.as_bytes()[..name.len().min(100)]);
        put(100, b"0000644\0");
        put(108, b"0000000\0");
        put(116, b"0000000\0");
        put(124, format!("{:011o}\0", bytes.len()).as_bytes());
        put(136, b"00000000000\0");
        put(148, b"        0");
        put(257, b"ustar\x0000");
        let sum: u64 = head.iter().map(|byte| u64::from(*byte)).sum();
        head[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        all.extend(head);
        all.extend(*bytes);
        all.resize(all.len().next_multiple_of(BLOCK), 0);
    }
    all.resize(all.len() + 2 * BLOCK, 0);
    all
}

// ---- zip

/// What the list at the end of the archive says about a file.
struct Entry {
    name: String,
    is_packed: bool,
    is_link: bool,
    /// Neither a link nor a file nor a folder.
    is_other: bool,
    runs: bool,
    sum: u32,
    packed: u32,
    size: u32,
    at: u32,
}

fn short(bytes: &[u8], at: usize) -> usize {
    bytes.get(at..at + 2).map_or(0, |part| usize::from(part[0]) | usize::from(part[1]) << 8)
}

fn long(bytes: &[u8], at: usize) -> u32 {
    bytes.get(at..at + 4).map_or(0, |part| u32::from_le_bytes([part[0], part[1], part[2], part[3]]))
}

fn entries(file: &mut File, rules: &Rules) -> Result<Vec<Entry>> {
    const HEAD: usize = 46;
    let size = file.metadata()?.len();
    // The end has 22 bytes and a remark of any length up to this.
    let tail = size.min(22 + 0xFFFF);
    file.seek(SeekFrom::Start(size - tail))?;
    let mut end = Vec::new();
    file.take(tail).read_to_end(&mut end)?;
    let found = end.windows(4).rposition(|part| part == b"PK\x05\x06");
    let end = &end[found.ok_or_else(|| wrong("the archive ends too early"))?..];
    let (count, length, start) = (short(end, 10), long(end, 12), long(end, 16));
    if start == u32::MAX || u64::from(length) > size {
        return Err(wrong("the archive is too large"));
    }
    file.seek(SeekFrom::Start(start.into()))?;
    let mut list = Vec::new();
    file.take(length.into()).read_to_end(&mut list)?;
    let (mut rest, mut all) = (&list[..], Vec::new());
    // Each byte is read once. Those that lie over each other would come again and again.
    let mut unread = size;
    let mut left = rules.whole();
    while rest.starts_with(b"PK\x01\x02") {
        let (name, more) = (short(rest, 28), short(rest, 30) + short(rest, 32));
        let is_unix = short(rest, 4) >> 8 == 3;
        let bytes = rest.get(HEAD..HEAD + name).ok_or_else(|| wrong("the archive is damaged"))?;
        // Names in the letters of an old Windows are not in UTF-8. Themes have none that matter.
        let name_text = match std::str::from_utf8(bytes) {
            Ok(name) if rules.only_files => name.to_string(),
            Err(_) if rules.only_files => return Err(wrong("a name in the archive cannot be read")),
            _ => String::from_utf8_lossy(bytes).replace('\\', "/"),
        };
        let way = short(rest, 10);
        if short(rest, 8) & 1 != 0 || !matches!(way, 0 | 8) {
            return Err(wrong("the archive has a password, or a packing that is not known here"));
        }
        let mode = if is_unix { long(rest, 38) >> 16 } else { 0 };
        let entry = Entry {
            name: name_text,
            is_packed: way == 8,
            is_link: mode >> 12 == 0xA,
            is_other: !matches!(mode >> 12, 0 | 4 | 8 | 0xA),
            runs: mode & 0o100 != 0,
            sum: long(rest, 16),
            packed: long(rest, 20),
            size: long(rest, 24),
            at: long(rest, 42),
        };
        unread = unread.checked_sub(entry.packed.into()).ok_or_else(|| wrong("the archive is damaged"))?;
        // Also of a folder or a link everything has to be taken out of its packing to come to what is behind it.
        left = left.checked_sub(entry.size.into()).ok_or_else(|| wrong("the archive is too large"))?;
        if !entry.is_packed && entry.packed != entry.size {
            return Err(wrong("the archive is damaged"));
        }
        all.push(entry);
        if all.len() > rules.files {
            return Err(wrong("there are too many files in the archive"));
        }
        rest = rest.get(HEAD + name + more..).unwrap_or_default();
    }
    // The number has only 16 bits, whatever the list has.
    if all.len() & 0xFFFF != count { Err(wrong("the archive is damaged")) } else { Ok(all) }
}

/// The packed bytes of a file in the archive.
fn body(file: &mut File, entry: &Entry) -> Result<impl Read> {
    let mut head = [0; 30];
    file.seek(SeekFrom::Start(entry.at.into()))?;
    file.read_exact(&mut head)?;
    if !head.starts_with(b"PK\x03\x04") {
        return Err(wrong("the archive is damaged"));
    }
    file.seek(SeekFrom::Current((short(&head, 26) + short(&head, 28)) as i64))?;
    Ok(file.try_clone()?.take(entry.packed.into()))
}

/// The packing of `zip` is that of `gzip` with another head. Many files one after the other are one stream
/// for that program, which also checks the sums, so that it is started only once.
fn zip(archive: &Path, place: &mut Place) -> Result<()> {
    let mut file = File::open(archive)?;
    let entries = entries(&mut file, &place.rules)?;
    let mut program = Opened::new("gzip", Stdio::piped())?;
    let mut input = program.0.stdin.take().ok_or_else(|| wrong("the archive cannot be opened"))?;
    let mut output = BufReader::new(program.output()?);
    std::thread::scope(|scope| {
        let (packed, archive) = (entries.iter().filter(|entry| entry.is_packed), File::open(archive)?);
        scope.spawn(move || {
            let mut archive = archive;
            let feed = || -> Result<()> {
                for entry in packed {
                    input.write_all(&[0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF])?;
                    std::io::copy(&mut body(&mut archive, entry)?, &mut input)?;
                    input.write_all(&entry.sum.to_le_bytes())?;
                    input.write_all(&entry.size.to_le_bytes())?;
                }
                Ok(())
            };
            // Who reads the other end sees that something is missing.
            _ = feed();
        });
        let mut take = || -> Result<()> {
            for entry in &entries {
                let from: &mut dyn Read =
                    if entry.is_packed { &mut output } else { &mut body(&mut file, entry)? };
                let mut from = from.take(entry.size.into());
                if entry.name.ends_with('/') {
                    place.folder(&entry.name)?;
                } else if entry.is_other {
                    place.other()?;
                } else if entry.is_link {
                    let mut target = String::new();
                    (&mut from).take(4096).read_to_string(&mut target)?;
                    place.link(&entry.name, &target)?;
                } else {
                    place.file(&entry.name, (entry.size.into(), entry.runs), &mut from)?;
                }
                std::io::copy(&mut from, &mut std::io::sink())?;
            }
            Ok(())
        };
        // One that gives more than it says would be found in the file after it.
        let taken = take().and_then(|()| match output.read(&mut [0; 1])? {
            0 if entries.iter().all(|entry| !entry.is_packed) || program.0.wait()?.success() => Ok(()),
            _ => Err(wrong("the archive is damaged")),
        });
        // It would wait for ever for somebody who reads what is left, also after a file that is longer than the
        // archive has said.
        _ = program.0.kill();
        taken
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for a test, which goes with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("plumora-unpack-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(folder.join("into")).unwrap();
            Self(folder)
        }

        fn unpack(&self, bytes: &[u8]) -> Result<()> {
            self.by(THEME, bytes)
        }

        fn by(&self, rules: Rules, bytes: &[u8]) -> Result<()> {
            fs::write(self.0.join("archive"), bytes).unwrap();
            unpack(&self.0.join("archive"), &self.0.join("into"), rules)
        }

        fn text(&self, name: &str) -> String {
            fs::read_to_string(self.0.join("into").join(name)).unwrap_or_default()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Another kind for the first entry of an archive, with a target.
    fn turned(mut archive: Vec<u8>, kind: u8, target: &str) -> Vec<u8> {
        archive[156] = kind;
        archive[157..157 + target.len()].copy_from_slice(target.as_bytes());
        archive[148..156].fill(b' ');
        let sum: u64 = archive[..BLOCK].iter().map(|byte| u64::from(*byte)).sum();
        archive[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        archive
    }

    /// Without the two empty blocks at the end, so that another one can follow.
    fn open(archive: Vec<u8>) -> Vec<u8> {
        let end = archive.len() - 2 * BLOCK;
        archive[..end].to_vec()
    }

    #[test]
    fn what_is_packed_comes_out_again() {
        let folder = Folder::new("whole");
        let long = vec![b'a'; 1000];
        folder.unpack(&pack(&[("a/index.theme", b"one"), ("a/b/c", &long), ("empty", b"")])).unwrap();
        assert_eq!(folder.text("a/index.theme"), "one");
        assert_eq!(folder.text("a/b/c").len(), 1000);
        assert!(folder.0.join("into/empty").is_file());
    }

    #[test]
    fn nothing_lands_outside() {
        for name in ["../evil", "/tmp/evil", "a/../../evil", "a\u{1}"] {
            let folder = Folder::new("outside");
            assert!(folder.unpack(&pack(&[(name, b"x")])).is_err(), "{name}");
            assert!(!folder.0.join("evil").exists());
        }
    }

    #[test]
    fn a_link_stays_in_its_theme() {
        let folder = Folder::new("links");
        let link = |name: &str, target: &str| open(turned(pack(&[(name, b"")]), b'2', target));
        let mut all = open(pack(&[("a/b/c/file", b"x"), ("other/file", b"y")]));
        for (name, target) in [
            ("a/good", "b/c/file"),
            ("a/up", "../other/file"),
            ("a/root", "/etc/passwd"),
            ("a/out", "../../archive"),
            ("a/nothing", "b/none"),
            // By its letters it stays inside; through the first link it does not.
            ("a/b/c/top", "../.."),
            ("a/b/c/trick", "top/../../archive"),
        ] {
            all.extend(link(name, target));
        }
        // A file that would go through a link.
        all.extend(link("a/door", "../.."));
        all.extend(open(pack(&[("a/door/file", b"z")])));
        folder.unpack(&all).unwrap();
        let is_there = |name: &str| folder.0.join("into/a").join(name).symlink_metadata().is_ok();
        assert!(is_there("good") && is_there("b/c/top"));
        for name in ["up", "root", "out", "nothing", "b/c/trick"] {
            assert!(!is_there(name), "{name}");
        }
        assert_eq!(folder.text("a/door/file"), "z");
        assert!(!folder.0.join("file").exists());
    }

    #[test]
    fn no_link_is_made_through_another_one() {
        let folder = Folder::new("through");
        let link = |name: &str, target: &str| open(turned(pack(&[(name, b"")]), b'2', target));
        let mut all = open(pack(&[("a/program", b"x")]));
        // The first one leads out, and the second one, made there, leads back in to what the archive brings.
        all.extend(link("a/door", "../.."));
        all.extend(link("a/door/start", "into/a/program"));
        all.extend(link("a/door/new/start", "../into/a/program"));
        all.extend(pack(&[("a/last", b"y")]));
        folder.unpack(&all).unwrap();
        for name in ["start", "new", "into/a/door"] {
            assert!(folder.0.join(name).symlink_metadata().is_err(), "{name}");
        }
        assert_eq!(folder.text("a/last"), "y");
    }

    #[test]
    fn a_damaged_archive_is_refused() {
        let whole = pack(&[("a", &[7; 2000])]);
        for bytes in [&whole[..700], b"PK\x03\x04 and nothing else", b"", b"some text", &[0x1F, 0x8B, 1, 2]] {
            assert!(Folder::new("damaged").unpack(bytes).is_err());
        }
        let mut other = whole.clone();
        other[0] = b'b';
        assert!(Folder::new("damaged").unpack(&other).is_err());
        // It says that it has more than anybody has room for.
        let mut huge = whole;
        huge[124..136].copy_from_slice(b"77777777777\0");
        assert!(Folder::new("damaged").unpack(&turned(huge, b'0', "")).is_err());
    }

    #[test]
    fn long_names_are_read_in_both_forms() {
        let folder = Folder::new("long");
        let name = format!("a/{}", "n".repeat(150));
        let mut all = open(turned(pack(&[("././@LongLink", name.as_bytes())]), b'L', ""));
        all.extend(open(pack(&[("short", b"one")])));
        let line = format!(" path=a/{}\n", "m".repeat(150));
        let line = format!("{}{line}", line.len() + 3);
        all.extend(open(turned(pack(&[("pax", line.as_bytes())]), b'x', "")));
        all.extend(pack(&[("short", b"two")]));
        folder.unpack(&all).unwrap();
        assert_eq!(folder.text(&name), "one");
        assert_eq!(folder.text(&name.replace('n', "m")), "two");
    }

    #[test]
    fn a_zip_is_read_too() {
        let folder = Folder::new("zip");
        folder.unpack(&zip_of(&[A, ("t/b", 0, 0, b"two", 3)])).unwrap();
        assert_eq!(folder.text("t/b"), "two");
        assert_eq!(folder.text("t/a").len(), 300);
    }

    /// Made by the program `zip`: 300 times the letter a.
    const A: Packed = ("t/a", 8, 0x8997_1909, &[0x4B, 0x4C, 0x1C, 0x05, 0xC4, 0x02, 0x00], 300);

    /// A name, the way of packing, the sum, the bytes and how many come out of them.
    type Packed<'a> = (&'a str, u16, u32, &'a [u8], u32);

    fn zip_of(entries: &[Packed]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut list = Vec::new();
        for (name, way, sum, bytes, size) in entries {
            let at = file.len() as u32;
            let mut about = way.to_le_bytes().to_vec();
            about.extend([0; 4]);
            for number in [*sum, bytes.len() as u32, *size] {
                about.extend(number.to_le_bytes());
            }
            about.extend([name.len() as u8, 0, 0, 0]);
            file.extend(b"PK\x03\x04\x14\0\0\0");
            file.extend(&about);
            file.extend(name.as_bytes());
            file.extend(*bytes);
            list.extend(b"PK\x01\x02\x14\0\x14\0\0\0");
            list.extend(&about);
            list.extend([0; 10]);
            list.extend(at.to_le_bytes());
            list.extend(name.as_bytes());
        }
        let start = file.len() as u32;
        file.extend(&list);
        file.extend(b"PK\x05\x06\0\0\0\0");
        file.extend([entries.len() as u8, 0, entries.len() as u8, 0]);
        file.extend((list.len() as u32).to_le_bytes());
        file.extend(start.to_le_bytes());
        file.extend([0, 0]);
        file
    }

    #[test]
    fn nothing_in_a_zip_is_read_again_and_again() {
        // Three names for the same bytes: the list says where each one starts.
        let same: &[u8] = &[b'x'; 4000];
        let mut bytes = zip_of(&[("a", 0, 0, same, 4000), ("b", 0, 0, b"", 0), ("c", 0, 0, b"", 0)]);
        let folder = Folder::new("again");
        folder.unpack(&bytes).unwrap();
        assert_eq!((folder.text("a").len(), folder.text("c").len()), (4000, 0));
        let entries: Vec<usize> =
            (0..bytes.len() - 4).filter(|at| bytes[*at..].starts_with(b"PK\x01\x02")).collect();
        for at in &entries[1..] {
            let first = bytes[entries[0] + 16..entries[0] + 28].to_vec();
            bytes[at + 16..at + 28].copy_from_slice(&first);
            bytes[at + 42..at + 46].fill(0);
        }
        assert!(Folder::new("again").unpack(&bytes).unwrap_err().to_string().contains("damaged"));
    }

    #[test]
    fn a_zip_gives_what_it_says() {
        // Less than is in it, more than that, and another sum. The rest would be found in the next file.
        for (sum, size) in [(A.2, 5), (A.2, 301), (A.2 + 1, 300)] {
            for rules in [THEME, PROGRAM] {
                let folder = Folder::new("says");
                let wrong = (A.0, A.1, sum, A.3, size);
                assert!(folder.by(rules, &zip_of(&[wrong, ("t/b", 0, 0, b"two", 3)])).is_err(), "{size}");
            }
        }
        // One file fewer than its end says.
        let mut bytes = zip_of(&[A]);
        let end = bytes.len() - 22;
        bytes[end + 10] = 2;
        assert!(Folder::new("says").unpack(&bytes).is_err());
    }

    /// As for an extension, but smaller.
    const PROGRAM: Rules =
        Rules { largest: 1 << 20, most: 100_000, files: 20, depth: 3, name: 100, only_files: true };

    #[test]
    fn of_a_program_there_are_only_files() {
        let good = pack(&[("a/run", b"x"), ("a/b", b"y")]);
        let folder = Folder::new("program");
        folder.by(PROGRAM, &good).unwrap();
        assert_eq!(folder.text("a/run"), "x");
        let door = |kind: u8| [open(turned(pack(&[("a/door", b"")]), kind, "a/run")), good.clone()].concat();
        let short = &good[..good.len() - 2 * BLOCK];
        let bad = [
            door(b'1'),
            door(b'2'),
            door(b'3'),
            door(b'6'),
            // Twice the same name, one that is too long or too deep, and one that means something else elsewhere.
            [open(good.clone()), good.clone()].concat(),
            pack(&[("a/b/c/d", b"x")]),
            pack(&[("a\\b", b"x")]),
            // Without its end files may be missing.
            short.to_vec(),
        ];
        for (index, bytes) in bad.iter().enumerate() {
            assert!(Folder::new("program").by(PROGRAM, bytes).is_err(), "{index}");
        }
        let names: Vec<String> = (0..21).map(|index| format!("{index}")).collect();
        let files =
            |count: usize| names[..count].iter().map(|name| (&name[..], &b"x"[..])).collect::<Vec<_>>();
        Folder::new("program").by(PROGRAM, &pack(&files(20))).unwrap();
        assert!(Folder::new("program").by(PROGRAM, &pack(&files(21))).is_err());
        assert!(Folder::new("program").by(PROGRAM, &pack(&[(&"n".repeat(99)[..], b"x")])).is_ok());
        let rules = Rules { name: 98, ..PROGRAM };
        assert!(Folder::new("program").by(rules, &pack(&[(&"n".repeat(99)[..], b"x")])).is_err());
    }

    #[test]
    fn a_line_about_a_name_can_be_cut_off() {
        for (content, path) in [
            (&b"13 path=abcd\n"[..], Some("abcd")),
            (b"13 path=abcd", Some("abcd")),
            (b"14 path=abcd", None),
            (b"5 abc", None),
            (b"0 a", None),
            (b"1 a", None),
            (b"99999999999999999999 a", None),
        ] {
            let lines = lines_of_pax(content);
            let found = lines.iter().find(|(key, _)| *key == "path").map(|(_, value)| *value);
            assert_eq!(found, path, "{content:?}");
        }
    }

    #[test]
    fn a_small_file_does_not_become_a_large_one() {
        let made = |line: String| Command::new("sh").args(["-c", &line]).output().unwrap().stdout;
        let zeros = |count: u64| made(format!("head -c {count} /dev/zero | gzip -9"));
        // As the contents of a file, and as nothing at all: what is only skipped takes time too.
        for (count, kind, is_good) in [
            (90_000, b'0', true),
            (300_000_000, b'0', false),
            (90_000, b'g', true),
            (300_000_000, b'g', false),
        ] {
            let mut head = pack(&[("a", b"")])[..BLOCK].to_vec();
            head[124..135].copy_from_slice(format!("{count:011o}").as_bytes());
            let folder = Folder::new("small");
            let head_file = folder.0.join("head");
            fs::write(&head_file, turned(head, kind, "")).unwrap();
            let mut bytes = made(format!("gzip -c '{}'", head_file.display()));
            bytes.extend(zeros((count as u64).next_multiple_of(BLOCK as u64)));
            bytes.extend(made("head -c 1024 /dev/zero | gzip".to_string()));
            assert!(bytes.len() < 1 << 20);
            assert_eq!(folder.by(PROGRAM, &bytes).is_ok(), is_good, "{count} {kind}");
        }
    }

    #[test]
    fn a_zip_with_more_than_it_says_does_not_wait_for_ever() {
        // One block after the other that is not packed, each with its length and that turned around.
        let mut packed = Vec::new();
        for _ in 0..40 {
            packed.extend([0, 0xFF, 0xFF, 0, 0]);
            packed.extend([b'a'; 0xFFFF]);
        }
        let file = zip_of(&[("t/a", 8, 0, &packed, 10)]);
        let (sender, end) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let folder = Folder::new("more");
            _ = folder.unpack(&file);
            sender.send(folder.text("t/a").len())
        });
        assert_eq!(end.recv_timeout(std::time::Duration::from_secs(20)), Ok(10));
    }

    #[test]
    fn what_is_skipped_in_a_zip_has_an_end_too() {
        let (_, way, sum, bytes, _) = A;
        let folder = Folder::new("folders");
        let said = folder.unpack(&zip_of(&[("t/", way, sum, bytes, u32::MAX)])).unwrap_err();
        assert_eq!(said.to_string(), "the archive is too large");
    }
}
