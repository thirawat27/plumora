//! Puts an extension into the folder of the person: from a folder, a .zip or a .tar file. Such a file can say
//! what it likes, so only plain files and folders come out of it, below one new folder, and not too many.

use super::manifest::{self, Manifest};
use crate::unpack::{self, Rules, unpack};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The file itself, and all that is in it.
const RULES: Rules =
    Rules { largest: 32 << 20, most: 64 << 20, files: 2000, depth: 12, name: 400, only_files: true };
/// Where an extension waits until it is known what it is. None is called like this, so nobody takes a half for a
/// whole one.
const NEW: &str = ".new";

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
    let new = places.own.join(NEW);
    let result = clear(&new).map_err(|error| format!("{}: {error}", new.display()));
    let result = result.and_then(|()| install_from(source, &new, places, languages, agreed));
    _ = clear(&new);
    result
}

fn install_from(
    source: &Path,
    new: &Path,
    places: &Places,
    languages: &[&str],
    agreed: Option<&Clash>,
) -> Result<Outcome, String> {
    let home = &places.own;
    let named = |error: std::io::Error| format!("{}: {error}", source.display());
    let is_folder = source.metadata().map_err(named)?.is_dir();
    std::fs::create_dir_all(new).map_err(|error| format!("{}: {error}", new.display()))?;
    if is_folder {
        walk(source, "", &mut unpack::Place::new(new, RULES), 0)?;
    } else {
        unpack(source, new, RULES).map_err(named)?;
    }
    let new = &without_top(new).ok_or_else(|| format!("there is no {} in it", manifest::FILE))?;
    let manifest = manifest::read(new, languages)?;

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
    let old = home.join(format!(".old-{}", manifest.id));
    let new_mark = mark(&manifest.maker);
    let mut has_changed = false;
    let mut write = || -> std::io::Result<()> {
        clear(&old)?;
        if !is_same {
            change_data(&places.data, &manifest.id, &old_mark, &new_mark)?;
            has_changed = true;
        }
        if place.symlink_metadata().is_ok() {
            std::fs::rename(&place, &old)?;
        }
        std::fs::rename(new, &place)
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
    }
    written.map_err(|error| format!("{}: {error}", place.display()))?;
    // The new one is there, whether all of the old one goes or not. The next one tries that again.
    _ = clear(&old);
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

/// Copies a folder, by the same rules as for an archive.
fn walk(folder: &Path, above: &str, into: &mut unpack::Place, depth: usize) -> Result<(), String> {
    if depth > RULES.depth {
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
            walk(&path, &format!("{name}/"), into, depth + 1)?;
        } else if about.is_file() {
            let runs = about.permissions().mode() & 0o100 != 0;
            let copy = |mut file| into.file(&name, (about.len(), runs), &mut file);
            std::fs::File::open(&path).and_then(copy).map_err(|error| named(&path, error))?;
        } else {
            return Err(format!("{name:?} is a link or a device, and no extension may have such a thing"));
        }
    }
    Ok(())
}

/// Many files hold one folder with everything in it. Beside it there can be nothing.
fn without_top(new: &Path) -> Option<PathBuf> {
    let is_whole = |folder: &Path| folder.join(manifest::FILE).is_file();
    if is_whole(new) {
        return Some(new.to_path_buf());
    }
    let mut all = new.read_dir().ok()?.flatten().map(|entry| entry.path());
    all.next().filter(|top| all.next().is_none() && is_whole(top))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 512;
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
        // Whatever stands in the numbers of the list, it ends, and nothing is half there.
        for (whole, count) in [(&whole, whole.len()), (&tar, BLOCK)] {
            for at in 0..count {
                let mut bytes = whole.clone();
                bytes[at] = if count == BLOCK { 0x37 } else { 0xff };
                let (_, home) = install("numbers", &bytes);
                assert!(!home.join(NEW).exists());
                done(&home);
            }
        }
    }
}
