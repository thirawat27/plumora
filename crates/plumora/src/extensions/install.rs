//! Puts an extension into the folder of the person: from a folder, a .zip or a .tar file. Such a file can say
//! what it likes, so only plain files and folders come out of it, below one new folder, and not too many.

use super::manifest::{self, Manifest};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

/// The file itself, and all that is in it.
const PACKED: u64 = 32 << 20;
const ALL: usize = 64 << 20;
const FILES: usize = 2000;
const DEPTH: usize = 12;

/// A file that belongs to an extension.
#[derive(Debug, PartialEq)]
struct File {
    path: PathBuf,
    bytes: Vec<u8>,
    is_program: bool,
}

/// What comes out, with the limits for all of it.
#[derive(Default)]
struct Files {
    all: Vec<File>,
    size: usize,
    known: HashSet<PathBuf>,
}

impl Files {
    fn add(&mut self, name: &str, bytes: Vec<u8>, is_program: bool) -> Result<(), String> {
        let path = safe(name)?;
        self.size += bytes.len();
        if self.size > ALL || self.all.len() >= FILES {
            return Err("it is too large".to_string());
        }
        if !self.known.insert(path.clone()) {
            return Err(format!("{name:?} is in it twice"));
        }
        self.all.push(File { path, bytes, is_program });
        Ok(())
    }

    fn left(&self) -> usize {
        ALL.saturating_sub(self.size)
    }
}

/// The name of a file below the new folder. Nothing leads out of it.
fn safe(name: &str) -> Result<PathBuf, String> {
    let wrong = || format!("{name:?} is no name for a file of an extension");
    if name.len() > 400 || name.contains(char::is_control) || name.contains('\\') {
        return Err(wrong());
    }
    let mut path = PathBuf::new();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return Err(wrong()),
        }
    }
    if path.as_os_str().is_empty() || path.components().count() > DEPTH { Err(wrong()) } else { Ok(path) }
}

/// What has come of it.
#[derive(Debug)]
pub enum Outcome {
    /// It is there. The second says whether it begins anew, because no older one of the same maker was there.
    Installed(Box<Manifest>, bool),
    /// Somebody else has made the one with this name that is there. Nothing was changed yet.
    IsAnother(Box<Clash>),
}

/// Two with the same name for computers, and different makers. Both only say who they are: nothing proves it.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    pub new: Manifest,
    /// Whose the other one is, if its file can be read.
    pub old: Option<Manifest>,
}

impl Clash {
    /// Who has made the one that is there, for the person: what it says, or else its name.
    pub fn from(&self) -> &str {
        let Some(old) = &self.old else { return &self.new.id };
        [&old.author, &old.link, &old.name].into_iter().find(|text| !text.is_empty()).unwrap_or(&old.id)
    }

    fn is_same(&self, other: &Self) -> bool {
        let makers = |clash: &Self| (clash.new.maker.clone(), clash.old.clone().map(|old| old.maker));
        self.new.id == other.new.id && makers(self) == makers(other)
    }
}

/// Where extensions are: those of the person, those that come with the desktop, and what they all keep.
struct Places {
    own: PathBuf,
    ours: PathBuf,
    data: PathBuf,
}

/// Installs what is at `source`. A newer one of the same maker takes the place of the older one. One of somebody else
/// does that only if the person has said yes to just that.
pub fn install(source: &Path, languages: &[&str], agreed: Option<&Clash>) -> Result<Outcome, String> {
    let none = "there is no home folder";
    let places = Places {
        own: super::own_folder().ok_or(none)?,
        ours: super::OURS.into(),
        data: super::all_data().ok_or(none)?,
    };
    install_at(source, &places, languages, agreed)
}

fn install_at(
    source: &Path,
    places: &Places,
    languages: &[&str],
    agreed: Option<&Clash>,
) -> Result<Outcome, String> {
    let home = &places.own;
    let named = |error: std::io::Error| format!("{}: {error}", source.display());
    let mut files = Files::default();
    if source.metadata().map_err(named)?.is_dir() {
        walk(source, "", &mut files, 0)?;
    } else {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(source).map_err(named)?;
        // A pipe or a device never ends.
        if !file.metadata().map_err(named)?.is_file() {
            return Err(format!("{} is no file", source.display()));
        }
        file.take(PACKED + 1).read_to_end(&mut bytes).map_err(named)?;
        if bytes.len() as u64 > PACKED {
            return Err("it is too large".to_string());
        }
        match &bytes[..] {
            [b'P', b'K', 3 | 5, ..] => unzip(&bytes, &mut files)?,
            [0x1f, 0x8b, ..] => untar(&inflate(bytes, ALL + (FILES << 11))?, &mut files)?,
            _ => untar(&bytes, &mut files)?,
        }
    }
    let files = without_top(files.all)?;
    let text = files.iter().find(|file| file.path == Path::new(manifest::FILE));
    let text = text.ok_or_else(|| format!("there is no {} in it", manifest::FILE))?;
    let manifest = manifest::from_text(&String::from_utf8_lossy(&text.bytes), languages)?;

    let place = home.join(&manifest.id);
    let ours = places.ours.join(&manifest.id);
    let is_there = |place: &Path| place.symlink_metadata().is_ok();
    // One of ours cannot be made newer by anybody, whoever that one says to be.
    let is_ours = !is_there(&place) && is_there(&ours);
    let old = manifest::read(if is_ours { &ours } else { &place }, languages).ok();
    let is_same = !is_ours && old.as_ref().is_some_and(|old| old.maker == manifest.maker);
    // Without a file that can be read nobody knows whose it was.
    let old_mark = old.as_ref().map(|old| mark(&old.maker)).filter(|_| !is_ours);
    let old_mark = old_mark.unwrap_or_else(|| if is_ours { OUR_MARK } else { "" }.to_string());
    if !is_same && (is_ours || is_there(&place)) {
        let clash = Clash { new: manifest.clone(), old };
        if !agreed.is_some_and(|agreed| agreed.is_same(&clash)) {
            return Ok(Outcome::IsAnother(Box::new(clash)));
        }
    }
    std::fs::create_dir_all(home).map_err(|error| format!("{}: {error}", home.display()))?;
    // No extension is called like this, so nobody takes a half for a whole one.
    let (new, old) = (home.join(format!(".new-{}", manifest.id)), home.join(format!(".old-{}", manifest.id)));
    let new_mark = mark(&manifest.maker);
    let mut has_changed = false;
    let mut write = || -> std::io::Result<()> {
        clear(&new)?;
        clear(&old)?;
        std::fs::create_dir(&new)?;
        for file in &files {
            let path = new.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap_or(&new))?;
            let mode = if file.is_program { 0o755 } else { 0o644 };
            let mut options = std::fs::File::options();
            options.write(true).create_new(true).mode(mode).open(&path)?.write_all(&file.bytes)?;
        }
        if !is_same {
            change_data(&places.data, &manifest.id, &old_mark, &new_mark)?;
            has_changed = true;
        }
        if place.symlink_metadata().is_ok() {
            std::fs::rename(&place, &old)?;
        }
        std::fs::rename(&new, &place)?;
        clear(&old)
    };
    let written = write();
    if written.is_err() {
        // The one that was there is worth more than a half of the new one.
        if place.symlink_metadata().is_err() {
            _ = std::fs::rename(&old, &place);
        }
        if has_changed {
            _ = change_data(&places.data, &manifest.id, &new_mark, &old_mark);
        }
        _ = clear(&new);
    }
    written.map_err(|error| format!("{}: {error}", place.display()))?;
    Ok(Outcome::Installed(Box::new(manifest), !is_same))
}

/// Between the name of an extension and a mark for its maker. No name of an extension has this sign.
const MAKER: char = '~';
/// The mark of those that come with the desktop: nobody else gets it by saying so.
const OUR_MARK: &str = "ours";

/// Puts aside what one has kept, and gives the next one what is left here of the same maker. So nobody reads what
/// another one has written, and nothing is lost.
fn change_data(data: &Path, id: &str, from: &str, to: &str) -> std::io::Result<()> {
    let aside = |mark: &str| data.join(format!("{id}{MAKER}{mark}"));
    let (now, from, to) = (data.join(id), aside(from), aside(to));
    if now.symlink_metadata().is_ok() {
        clear(&from)?;
        std::fs::rename(&now, from)?;
    }
    if to.symlink_metadata().is_ok() { std::fs::rename(to, now) } else { Ok(()) }
}

/// Another one for each maker.
fn mark(maker: &(String, String)) -> String {
    let text = format!("{}\n{}", maker.0, maker.1);
    // FNV-1a, twice from other starts: it stays the same in every version of the desktop.
    let sum = |start: u64| {
        text.bytes().fold(start, |sum, byte| (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
    };
    format!("{:016x}{:016x}", sum(0xcbf2_9ce4_8422_2325), sum(0x6c62_272e_07bb_0142))
}

/// Takes one of the person away, with all that it has kept.
pub fn remove(id: &str) -> Result<(), String> {
    if !manifest::is_id(id) {
        return Err(format!("{id:?} is no extension"));
    }
    let named = |folder: &Path, error: std::io::Error| format!("{}: {error}", folder.display());
    if let Some(place) = super::own_folder().map(|home| home.join(id)) {
        clear(&place).map_err(|error| named(&place, error))?;
    }
    super::all_data().map_or(Ok(()), |data| remove_data(&data, id).map_err(|error| named(&data, error)))
}

/// What it has kept, and what others with its name have left. One of ours that was behind it gets its own back.
fn remove_data(data: &Path, id: &str) -> std::io::Result<()> {
    clear(&data.join(id))?;
    let start = format!("{id}{MAKER}");
    for entry in data.read_dir().into_iter().flatten().flatten() {
        match entry.file_name().to_string_lossy().strip_prefix(&start) {
            Some(OUR_MARK) => std::fs::rename(entry.path(), data.join(id))?,
            Some(_) => clear(&entry.path())?,
            None => {}
        }
    }
    Ok(())
}

fn clear(folder: &Path) -> std::io::Result<()> {
    match folder.symlink_metadata() {
        // Links are taken away, and not followed.
        Ok(about) if about.is_dir() => std::fs::remove_dir_all(folder).or_else(|_| {
            flatten(folder)?;
            std::fs::remove_dir_all(folder)
        }),
        Ok(_) => std::fs::remove_file(folder),
        Err(_) => Ok(()),
    }
}

/// Puts all folders below one beside each other, and opens them. An extension can have closed them, or have put so
/// many into each other that no path is long enough. Its room has to be gone.
fn flatten(folder: &Path) -> std::io::Result<()> {
    let open = |folder: &Path| std::fs::set_permissions(folder, PermissionsExt::from_mode(0o700));
    open(folder)?;
    let (mut waiting, mut count) = (vec![folder.to_path_buf()], 0_u64);
    while let Some(next) = waiting.pop() {
        // Those that are moved here meanwhile need no second look.
        let entries: Vec<_> = next.read_dir()?.collect::<Result<_, _>>()?;
        for entry in entries.into_iter().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
            let mut place = entry.path();
            open(&place)?;
            if next != folder {
                while place.symlink_metadata().is_ok() {
                    count += 1;
                    place = folder.join(format!(".{count}"));
                }
                std::fs::rename(entry.path(), &place)?;
            }
            waiting.push(place);
        }
    }
    Ok(())
}

fn walk(folder: &Path, above: &str, files: &mut Files, depth: usize) -> Result<(), String> {
    if depth > DEPTH {
        return Err("its folders are too deep".to_string());
    }
    let named = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    for entry in folder.read_dir().map_err(|error| named(folder, error))? {
        let entry = entry.map_err(|error| named(folder, error))?;
        let path = entry.path();
        let name = entry.file_name().into_string().map_err(|name| format!("{name:?} is not in UTF-8"))?;
        // The past of the work on it, and what an editor or Python has left.
        if name == ".git" || name == "__pycache__" || name.ends_with('~') {
            continue;
        }
        let name = format!("{above}{name}");
        let about = entry.metadata().map_err(|error| named(&path, error))?;
        if about.is_dir() {
            walk(&path, &format!("{name}/"), files, depth + 1)?;
        } else if about.is_file() {
            if about.len() > files.left() as u64 {
                return Err("it is too large".to_string());
            }
            let bytes = std::fs::read(&path).map_err(|error| named(&path, error))?;
            files.add(&name, bytes, about.permissions().mode() & 0o100 != 0)?;
        } else {
            return Err(format!("{name:?} is a link or a device, and no extension may have such a thing"));
        }
    }
    Ok(())
}

/// Many files hold one folder with everything in it.
fn without_top(files: Vec<File>) -> Result<Vec<File>, String> {
    if files.iter().any(|file| file.path == Path::new(manifest::FILE)) {
        return Ok(files);
    }
    let top = files.first().and_then(|file| file.path.components().next());
    let top = top.map(|part| PathBuf::from(part.as_os_str())).unwrap_or_default();
    let inside = |mut file: File| {
        file.path = file.path.strip_prefix(&top).ok()?.to_path_buf();
        Some(file)
    };
    files
        .into_iter()
        .map(inside)
        .collect::<Option<_>>()
        .ok_or(format!("there is no {} in it", manifest::FILE))
}

// ---- .tar

const BLOCK: usize = 512;

fn untar(bytes: &[u8], files: &mut Files) -> Result<(), String> {
    let broken = || "this is no .zip or .tar file, or it is damaged".to_string();
    let (mut at, mut long) = (0, None);
    loop {
        // Without its end it was cut off, and files may be missing.
        let head = bytes.get(at..at + BLOCK).ok_or_else(broken)?;
        if head.iter().all(|byte| *byte == 0) {
            break;
        }
        let text = |from: usize, length: usize| {
            let field = &head[from..from + length];
            let end = field.iter().position(|byte| *byte == 0).unwrap_or(length);
            std::str::from_utf8(&field[..end]).map(str::to_string).map_err(|_| broken())
        };
        let number = |from: usize, length: usize| -> Result<usize, String> {
            usize::from_str_radix(text(from, length)?.trim(), 8).map_err(|_| broken())
        };
        let sum: usize = head
            .iter()
            .enumerate()
            .map(|(at, byte)| if (148..156).contains(&at) { 32 } else { usize::from(*byte) })
            .sum();
        if number(148, 8)? != sum {
            return Err(broken());
        }
        let size = number(124, 12)?;
        let start = at + BLOCK;
        let content = start.checked_add(size).and_then(|end| bytes.get(start..end)).ok_or_else(broken)?;
        at = start + size.div_ceil(BLOCK) * BLOCK;
        let mut name = text(0, 100)?;
        if head[257..262] == *b"ustar" && !text(345, 155)?.is_empty() && head[262] != b' ' {
            name = format!("{}/{name}", text(345, 155)?);
        }
        let kind = head[156];
        match kind {
            // A name that is too long for the field, in the way of GNU and in that of POSIX.
            b'L' => {
                let end = content.iter().position(|byte| *byte == 0).unwrap_or(size);
                long = Some(std::str::from_utf8(&content[..end]).map_err(|_| broken())?.to_string());
                continue;
            }
            b'x' => {
                long = path_of(content).or(long);
                continue;
            }
            b'g' => continue,
            _ => {}
        }
        let name = long.take().unwrap_or(name);
        match kind {
            b'5' => {}
            0 | b'0' | b'7' => files.add(&name, content.to_vec(), number(100, 8)? & 0o100 != 0)?,
            _ => {
                return Err(format!(
                    "{name:?} is a link or a device, and no extension may have such a thing"
                ));
            }
        }
    }
    if files.all.is_empty() { Err(broken()) } else { Ok(()) }
}

/// From lines such as `30 path=some/long/name`.
fn path_of(mut content: &[u8]) -> Option<String> {
    let mut found = None;
    while let Some(space) = content.iter().position(|byte| *byte == b' ') {
        let length: usize = std::str::from_utf8(&content[..space]).ok()?.parse().ok()?;
        let line = content.get(space + 1..length.checked_sub(1)?)?;
        if let Some(path) = line.strip_prefix(b"path=") {
            found = Some(std::str::from_utf8(path).ok()?.to_string());
        }
        // The last line can have lost its end.
        content = content.get(length..).unwrap_or_default();
    }
    found
}

// ---- .zip

fn unzip(bytes: &[u8], files: &mut Files) -> Result<(), String> {
    let broken = || "this .zip file is damaged".to_string();
    let short =
        |at: usize| bytes.get(at..at + 2).map(|two| usize::from(u16::from_le_bytes([two[0], two[1]])));
    let long = |at: usize| Some(short(at)? | short(at + 2)? << 16);
    // The list stands at the end, before a comment.
    let ends = (0..=bytes.len().saturating_sub(22)).rev().take(1 << 16);
    let end = ends.into_iter().find(|at| bytes[*at..].starts_with(b"PK\x05\x06")).ok_or_else(broken)?;
    let (count, mut at) = (short(end + 10).ok_or_else(broken)?, long(end + 16).ok_or_else(broken)?);
    // Each entry is read once. Those that lie over each other would be the same bytes again and again.
    let mut unread = bytes.len();
    for _ in 0..count {
        let read = || {
            bytes.get(at..)?.starts_with(b"PK\x01\x02").then_some(())?;
            let (flags, way, sum) = (short(at + 8)?, short(at + 10)?, long(at + 16)?);
            let (packed, size) = (long(at + 20)?, long(at + 24)?);
            let (name, extra, comment) = (short(at + 28)?, short(at + 30)?, short(at + 32)?);
            let mode = if *bytes.get(at + 5)? == 3 { long(at + 38)? >> 16 } else { 0 };
            let start = long(at + 42)?;
            let text = std::str::from_utf8(bytes.get(at + 46..at + 46 + name)?).ok()?.to_string();
            // The name stands there a second time, and may have another length.
            bytes.get(start..)?.starts_with(b"PK\x03\x04").then_some(())?;
            let start = start + 30 + short(start + 26)? + short(start + 28)?;
            let content = bytes.get(start..start.checked_add(packed)?)?;
            Some((flags, way, sum, size, mode, text, content, 46 + name + extra + comment))
        };
        let (flags, way, sum, size, mode, name, content, length) = read().ok_or_else(broken)?;
        at += length;
        if name.ends_with('/') {
            continue;
        }
        if flags & 1 != 0 {
            return Err("it has a password".to_string());
        }
        if mode & 0o170_000 != 0 && mode & 0o170_000 != 0o100_000 {
            return Err(format!("{name:?} is a link or a device, and no extension may have such a thing"));
        }
        if size > files.left() {
            return Err("it is too large".to_string());
        }
        unread = unread.checked_sub(content.len()).ok_or_else(broken)?;
        let content = match way {
            0 if content.len() == size => content.to_vec(),
            8 => {
                // The same numbers stand around it in a file of gzip, which every system can read.
                let mut packed = b"\x1f\x8b\x08\0\0\0\0\0\0\xff".to_vec();
                packed.extend(content);
                packed.extend((sum as u32).to_le_bytes());
                packed.extend((size as u32).to_le_bytes());
                inflate(packed, size)?
            }
            _ => return Err(broken()),
        };
        files.add(&name, content, mode & 0o100 != 0)?;
    }
    Ok(())
}

/// What gzip makes of it, if that is not more than `most`.
fn inflate(packed: Vec<u8>, most: usize) -> Result<Vec<u8>, String> {
    let mut gzip = Command::new("gzip");
    let gzip = gzip.arg("-dc").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = gzip.spawn().map_err(|error| format!("gzip: {error}"))?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    let writer = std::thread::spawn(move || input.map(|mut input| input.write_all(&packed)));
    let mut bytes = Vec::new();
    let read = output.map(|output| output.take(most as u64 + 1).read_to_end(&mut bytes));
    if bytes.len() > most {
        _ = child.kill();
    }
    _ = writer.join();
    let is_whole = child.wait().is_ok_and(|status| status.success());
    if bytes.len() > most {
        return Err("it is too large".to_string());
    }
    if !is_whole || !matches!(read, Some(Ok(_))) {
        return Err("it is damaged".to_string());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = r#"{"plumora":1,"id":"org.example.hello","name":"Hello","run":["./hello.sh"]}"#;

    /// A file of a .tar: its name, its kind, its rights and what is in it.
    fn entry(name: &str, kind: u8, mode: &str, content: &[u8]) -> Vec<u8> {
        let mut head = vec![0; BLOCK];
        head[..name.len()].copy_from_slice(name.as_bytes());
        head[100..107].copy_from_slice(mode.as_bytes());
        head[124..135].copy_from_slice(format!("{:011o}", content.len()).as_bytes());
        head[156] = kind;
        head[257..263].copy_from_slice(b"ustar\0");
        head[148..156].fill(b' ');
        let sum: usize = head.iter().map(|byte| usize::from(*byte)).sum();
        head[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
        head.extend(content);
        head.resize(BLOCK + content.len().div_ceil(BLOCK) * BLOCK, 0);
        head
    }

    fn hello(rest: Vec<Vec<u8>>) -> Vec<u8> {
        let mut all = entry("hello/extension.json", b'0', "0000644", HELLO.as_bytes());
        all.extend(entry("hello/hello.sh", b'0', "0000755", b"echo"));
        all.extend(rest.concat());
        all.extend([0; 1024]);
        all
    }

    /// A .zip with files that are not made smaller. The mode has the kind of the file.
    fn zip(files: &[(&str, usize, &[u8])]) -> Vec<u8> {
        let (mut all, mut list) = (Vec::new(), Vec::new());
        for (name, mode, content) in files {
            let start = all.len() as u32;
            let sizes = [content.len() as u32, content.len() as u32].map(u32::to_le_bytes).concat();
            all.extend(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0");
            all.extend(&sizes);
            all.extend([name.len() as u8, 0, 0, 0]);
            all.extend(name.as_bytes());
            all.extend(*content);
            list.extend(b"PK\x01\x02\x14\x03\x14\0\0\0\0\0\0\0\0\0\0\0\0\0");
            list.extend(&sizes);
            list.extend([name.len() as u8, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            list.extend(((*mode as u32) << 16).to_le_bytes());
            list.extend(start.to_le_bytes());
            list.extend(name.as_bytes());
        }
        let (start, length, count) = (all.len() as u32, list.len() as u32, files.len() as u8);
        all.extend(list);
        all.extend(b"PK\x05\x06\0\0\0\0");
        all.extend([count, 0, count, 0]);
        all.extend(length.to_le_bytes());
        all.extend(start.to_le_bytes());
        all.extend([0, 0]);
        all
    }

    /// Installs these bytes as a file, and gives the folder of all extensions.
    fn install(name: &str, bytes: &[u8]) -> (Result<Manifest, String>, PathBuf) {
        let folder = std::env::temp_dir().join(format!("plumora-install-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("file"), bytes).unwrap();
        let home = folder.join("home");
        (install_in(&folder.join("file"), &home, &["en"]), home)
    }

    fn places(home: &Path) -> Places {
        let beside = |name: &str| home.with_file_name(name);
        Places { own: home.to_path_buf(), ours: beside("ours"), data: beside("data") }
    }

    fn install_in(source: &Path, home: &Path, languages: &[&str]) -> Result<Manifest, String> {
        match install_at(source, &places(home), languages, None)? {
            Outcome::Installed(manifest, _) => Ok(*manifest),
            Outcome::IsAnother(clash) => panic!("{clash:?}"),
        }
    }

    #[test]
    fn one_of_another_maker_asks_and_begins_anew() {
        let folder = std::env::temp_dir().join(format!("plumora-makers-{}", std::process::id()));
        let (home, id) = (folder.join("home"), "org.example.hello");
        let places = places(&home);
        std::fs::create_dir_all(places.data.join(id)).unwrap();
        // One archive for each maker: its author and its link.
        let source = |author: &str, link: &str| {
            let source = folder.join(format!("{author}{}", link.len()));
            std::fs::create_dir_all(&source).unwrap();
            let more = format!("{{\"author\":\"{author}\",\"link\":\"{link}\",");
            std::fs::write(source.join("extension.json"), HELLO.replacen('{', &more, 1)).unwrap();
            source
        };
        let install = |source: &Path, agreed: Option<&Clash>| install_at(source, &places, &["en"], agreed);
        let ask = |source: &Path, agreed: Option<&Clash>| match install(source, agreed).unwrap() {
            Outcome::IsAnother(clash) => *clash,
            other => panic!("{other:?}"),
        };
        let is_new = |outcome: Result<Outcome, String>| matches!(outcome, Ok(Outcome::Installed(_, true)));
        let note = places.data.join(id).join("note");
        let author = || manifest::read(&home.join(id), &["en"]).unwrap().author;

        // The first one does not get what lies there from nobody knows whom.
        std::fs::write(&note, "unknown").unwrap();
        let mali = source("Mali", "https://mali.example");
        assert!(is_new(install(&mali, None)) && !note.exists());
        std::fs::create_dir_all(places.data.join(id)).unwrap();
        std::fs::write(&note, "of Mali").unwrap();
        // A newer one of the same maker keeps all.
        assert!(matches!(install(&mali, None), Ok(Outcome::Installed(_, false))) && note.exists());
        // Another author or another link has to ask, and until then nothing has changed.
        let (eve, away) =
            (source("Eve", "https://mali.example"), source("Mali", "https://eve.example/of/mali"));
        let clash = ask(&eve, None);
        assert_eq!((clash.from(), &clash.new.author[..], &author()[..]), ("Mali", "Eve", "Mali"));
        assert!(note.exists());
        // A yes is one for these two alone: the file can have changed since then.
        assert_eq!(ask(&away, Some(&clash)).new.link, "https://eve.example/of/mali");
        assert!(is_new(install(&eve, Some(&clash))));
        assert!(author() == "Eve" && !note.exists());
        // Whoever comes back finds what was left.
        let clash = ask(&mali, None);
        assert!(is_new(install(&mali, Some(&clash))));
        assert_eq!(std::fs::read(&note).unwrap(), b"of Mali");
        remove_data(&places.data, id).unwrap();
        assert_eq!(places.data.read_dir().unwrap().count(), 0);

        // One of ours: nobody else is its maker, whatever that one says.
        std::fs::remove_dir_all(home.join(id)).unwrap();
        std::fs::create_dir_all(&places.ours).unwrap();
        std::fs::rename(&mali, places.ours.join(id)).unwrap();
        std::fs::create_dir_all(places.data.join(id)).unwrap();
        std::fs::write(&note, "ours").unwrap();
        let mali = source("Mali", "https://mali.example");
        let clash = ask(&mali, None);
        assert!(is_new(install(&mali, Some(&clash))) && !note.exists());
        assert!(matches!(install(&mali, None), Ok(Outcome::Installed(_, false))));
        remove_data(&places.data, id).unwrap();
        assert_eq!(std::fs::read(&note).unwrap(), b"ours");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn is_empty(home: &Path) -> bool {
        home.read_dir().map_or(true, |mut all| all.next().is_none())
    }

    fn done(home: &Path) {
        std::fs::remove_dir_all(home.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_tar_file_is_unpacked() {
        let (manifest, home) = install("tar", &hello(vec![entry("hello/more", b'5', "0000755", b"")]));
        assert_eq!(manifest.unwrap().id, "org.example.hello");
        let own = home.join("org.example.hello");
        assert_eq!(std::fs::read(own.join("hello.sh")).unwrap(), b"echo");
        let mode = |name: &str| own.join(name).metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!((mode("hello.sh") & 0o100, mode("extension.json") & 0o111), (0o100, 0));
        // A newer one takes its place, and nothing of the old one stays.
        std::fs::write(own.join("old"), "").unwrap();
        std::fs::write(home.parent().unwrap().join("file"), hello(Vec::new())).unwrap();
        install_in(&home.parent().unwrap().join("file"), &home, &["en"]).unwrap();
        assert!(!own.join("old").exists());
        assert_eq!(home.read_dir().unwrap().count(), 1);
        done(&home);
    }

    #[test]
    fn nothing_leads_out_of_the_folder() {
        let bad = [
            entry("../../evil", b'0', "0000644", b"x"),
            entry("/etc/evil", b'0', "0000644", b"x"),
            entry("hello/a/../../../evil", b'0', "0000644", b"x"),
            entry("hello/link", b'2', "0000777", b""),
            entry("hello/hard", b'1', "0000777", b""),
            entry("hello/pipe", b'6', "0000777", b""),
            entry("hello/device", b'3', "0000777", b""),
            entry("hello/hello.sh", b'0', "0000644", b"twice"),
            entry("hello/a\\b", b'0', "0000644", b"x"),
            [entry("long", b'L', "0000644", b"../../evil"), entry("x", b'0', "0000644", b"")].concat(),
            [entry("long", b'x', "0000644", b"19 path=../../evil\n"), entry("x", b'0', "0000644", b"")]
                .concat(),
        ];
        for (index, bad) in bad.into_iter().enumerate() {
            let (manifest, home) = install(&format!("bad{index}"), &hello(vec![bad]));
            assert!(manifest.is_err() && is_empty(&home), "{index}: {manifest:?}");
            done(&home);
        }
    }

    #[test]
    fn nothing_in_a_zip_file_is_read_again_and_again() {
        // Three names for the same bytes: the list says where each one starts.
        let same = "x".repeat(4000);
        let files = [("a", 0o100_644, same.as_bytes()), ("b", 0o100_644, b""), ("c", 0o100_644, b"")];
        let mut bytes = zip(&files);
        let mut files = Files::default();
        unzip(&bytes, &mut files).unwrap();
        assert_eq!((files.all.len(), files.size), (3, 4000));
        let entries: Vec<usize> =
            (0..bytes.len() - 4).filter(|at| bytes[*at..].starts_with(b"PK\x01\x02")).collect();
        for at in &entries[1..] {
            let first = bytes[entries[0] + 16..entries[0] + 28].to_vec();
            bytes[at + 16..at + 28].copy_from_slice(&first);
            bytes[at + 42..at + 46].fill(0);
        }
        assert!(unzip(&bytes, &mut Files::default()).unwrap_err().contains("damaged"));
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
            assert_eq!(path_of(content).as_deref(), path, "{content:?}");
        }
    }

    #[test]
    fn whatever_an_extension_has_left_can_be_removed() {
        let folder = std::env::temp_dir().join(format!("plumora-remove-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("own/closed/in")).unwrap();
        std::fs::write(folder.join("own/closed/in/file"), "x").unwrap();
        std::fs::write(folder.join("own/.1"), "x").unwrap();
        std::fs::create_dir(folder.join("outside")).unwrap();
        std::fs::write(folder.join("outside/file"), "x").unwrap();
        std::os::unix::fs::symlink("../outside", folder.join("own/link")).unwrap();
        // Deeper than any path can say, and than files can be open.
        let (deep, next) = (folder.join("own/deep"), folder.join("own/next"));
        std::fs::create_dir(&deep).unwrap();
        for _ in 0..1500 {
            std::fs::create_dir(&next).unwrap();
            std::fs::rename(&deep, next.join("a folder with a name")).unwrap();
            std::fs::rename(&next, &deep).unwrap();
        }
        for closed in ["own/closed/in", "own/closed", "own"] {
            std::fs::set_permissions(folder.join(closed), PermissionsExt::from_mode(0o0)).unwrap();
        }
        clear(&folder.join("own")).unwrap();
        assert!(!folder.join("own").exists() && folder.join("outside/file").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_zip_file_is_unpacked() {
        let files: &[(&str, usize, &[u8])] = &[
            ("extension.json", 0o100_644, HELLO.as_bytes()),
            ("a/", 0, b""),
            ("a/hello.sh", 0o100_755, b"echo"),
        ];
        let (manifest, home) = install("zip", &zip(files));
        manifest.unwrap();
        assert_eq!(std::fs::read(home.join("org.example.hello/a/hello.sh")).unwrap(), b"echo");
        done(&home);
        for (index, bad) in
            [("../evil", 0o100_644), ("/evil", 0), ("link", 0o120_777)].into_iter().enumerate()
        {
            let files: &[(&str, usize, &[u8])] = &[files[0], (bad.0, bad.1, b"/etc/passwd")];
            let (manifest, home) = install(&format!("zip{index}"), &zip(files));
            assert!(manifest.is_err() && is_empty(&home), "{bad:?}");
            done(&home);
        }
    }

    #[test]
    fn a_damaged_file_is_no_extension() {
        let whole = zip(&[("extension.json", 0, HELLO.as_bytes()), ("b", 0, b"bb")]);
        let tar = hello(Vec::new());
        for (index, bytes) in [
            &b""[..],
            b"hello",
            b"PK\x05\x06",
            b"PK\x03\x04",
            &whole[..whole.len() - 30],
            &whole[..40],
            &tar[..600],
            &tar[..100],
            &[0; 2000],
            b"\x1f\x8b\x08 and nothing",
        ]
        .into_iter()
        .enumerate()
        {
            let (manifest, home) = install(&format!("damaged{index}"), bytes);
            assert!(manifest.is_err() && is_empty(&home), "{index}");
            done(&home);
        }
        // Whatever stands in the numbers of the list, it ends.
        for at in 0..whole.len() {
            let mut bytes = whole.clone();
            bytes[at] = 0xff;
            _ = unzip(&bytes, &mut Files::default());
        }
        for at in 0..BLOCK {
            let mut bytes = tar.clone();
            bytes[at] = 0x37;
            _ = untar(&bytes, &mut Files::default());
        }
    }

    #[test]
    fn a_small_file_does_not_become_a_large_one() {
        let zeros = |count: usize| {
            let mut gzip = Command::new("sh");
            gzip.args(["-c", &format!("head -c {count} /dev/zero | gzip -9")]);
            gzip.output().unwrap().stdout
        };
        assert_eq!(inflate(zeros(100_000), 100_000).unwrap().len(), 100_000);
        assert_eq!(inflate(zeros(300_000_000), 1 << 20).unwrap_err(), "it is too large");
    }
}
