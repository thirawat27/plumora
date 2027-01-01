//! Archives, with the programs for them that are installed. They write into an empty folder of their own, and only what is
//! whole goes from there to its goal.

use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use plumora_files::numbered;
use plumora_programs::can_run;

use crate::one::rename;
use crate::partner::Control;
use crate::place::Folder;
use crate::remove::remove;

/// More files of the same name are not looked for.
const MOST: u32 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Archive {
    Zip,
    TarGz,
    TarXz,
    TarZst,
    SevenZip,
    /// Any other one made by `tar`.
    Tar,
    /// These can only be unpacked.
    Rar,
}

const ENDS: [(&str, Archive); 16] = [
    (".zip", Archive::Zip),
    (".tar.gz", Archive::TarGz),
    (".tgz", Archive::TarGz),
    (".tar.xz", Archive::TarXz),
    (".txz", Archive::TarXz),
    (".tar.zst", Archive::TarZst),
    (".tzst", Archive::TarZst),
    (".7z", Archive::SevenZip),
    (".tar", Archive::Tar),
    (".tar.bz2", Archive::Tar),
    (".tbz2", Archive::Tar),
    (".tar.lz4", Archive::Tar),
    (".tar.lzma", Archive::Tar),
    (".rar", Archive::Rar),
    (".cbz", Archive::Zip),
    (".jar", Archive::Zip),
];

impl Archive {
    pub fn end(self) -> &'static str {
        ENDS.iter().find(|(_, is)| *is == self).map_or("", |(end, _)| end)
    }
}

/// By the end of its name.
pub fn archive_of(name: &OsStr) -> Option<(Archive, usize)> {
    let name = name.to_string_lossy().to_lowercase();
    let known = ENDS.iter().filter(|(end, _)| name.len() > end.len() && name.ends_with(end));
    known.max_by_key(|(end, _)| end.len()).map(|(end, is)| (*is, end.len()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packer {
    /// Knows nearly all of them.
    BsdTar,
    SevenZip(&'static str),
    Tar,
    Unzip,
    Zip,
}

/// The programs for archives that there are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tools {
    all: Vec<Packer>,
    /// What `tar` needs a helper for, and has it.
    helped: Vec<Archive>,
}

const SEVENS: [&str; 3] = ["7z", "7zz", "7za"];

impl Tools {
    pub fn find() -> Self {
        Self::among(&can_run)
    }

    fn among(has: &dyn Fn(&str) -> bool) -> Self {
        let mut all = Vec::new();
        all.extend(has("bsdtar").then_some(Packer::BsdTar));
        all.extend(SEVENS.into_iter().find(|name| has(name)).map(Packer::SevenZip));
        all.extend(has("tar").then_some(Packer::Tar));
        all.extend(has("unzip").then_some(Packer::Unzip));
        all.extend(has("zip").then_some(Packer::Zip));
        let helpers = [("gzip", Archive::TarGz), ("xz", Archive::TarXz), ("zstd", Archive::TarZst)];
        let helped = helpers.into_iter().filter(|(name, _)| has(name)).map(|(_, kind)| kind);
        Self { all, helped: helped.chain([Archive::Tar]).collect() }
    }

    /// Whoever can unpack it.
    pub fn unpacks(&self, archive: Archive) -> Option<Packer> {
        let can = |packer: &&Packer| match packer {
            Packer::BsdTar => true,
            Packer::SevenZip(_) => matches!(archive, Archive::Zip | Archive::SevenZip | Archive::Rar),
            Packer::Tar => self.helped.contains(&archive),
            Packer::Unzip => archive == Archive::Zip,
            Packer::Zip => false,
        };
        self.all.iter().find(can).copied()
    }

    /// Whoever can make one.
    pub fn packs(&self, archive: Archive) -> Option<Packer> {
        let can = |packer: &&Packer| match packer {
            Packer::BsdTar => archive != Archive::Rar,
            Packer::SevenZip(_) => matches!(archive, Archive::Zip | Archive::SevenZip),
            Packer::Tar => self.helped.contains(&archive),
            Packer::Unzip => false,
            Packer::Zip => archive == Archive::Zip,
        };
        self.all.iter().find(can).copied()
    }
}

fn words(packer: Packer, begin: &[&str]) -> Command {
    let name = match packer {
        Packer::BsdTar => "bsdtar",
        Packer::SevenZip(name) => name,
        Packer::Tar => "tar",
        Packer::Unzip => "unzip",
        Packer::Zip => "zip",
    };
    let mut command = Command::new(name);
    // Names in all languages, also where nobody has set one up.
    command.args(begin).env("LC_ALL", "C.UTF-8").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    // Somebody who stops the one in the terminal does not mean this one.
    command.process_group(0);
    command
}

/// Unpacks it into this folder, and says what is new there: what was in it alone, or a folder with all of it.
pub fn unpack(archive: &Path, into: &Path, tools: &Tools, control: &Control) -> io::Result<PathBuf> {
    let name = archive.file_name().ok_or(ErrorKind::InvalidInput)?;
    let (kind, end) = archive_of(name).ok_or(ErrorKind::Unsupported)?;
    let packer = tools.unpacks(kind).ok_or(ErrorKind::Unsupported)?;
    let archive = fs::canonicalize(archive)?;
    let work = Work::new(into)?;
    let mut command = match packer {
        Packer::BsdTar => words(packer, &["-xf"]),
        Packer::SevenZip(_) => words(packer, &["x", "-y", "-p", "-bd"]),
        Packer::Tar => words(packer, &["--no-same-owner", "-xf"]),
        Packer::Unzip => words(packer, &["-q", "-P", ""]),
        Packer::Zip => return Err(ErrorKind::Unsupported.into()),
    };
    command.arg(&archive);
    if packer == Packer::Tar {
        command.arg("--force-local");
    }
    command.current_dir(&work.0);
    wait(command.spawn()?, control)?;
    let folder = Folder::open(&work.0)?;
    let names = folder.names()?;
    let goal = Folder::open(into)?;
    let stem = name.len() - end;
    let stem = OsString::from(String::from_utf8_lossy(&name.as_encoded_bytes()[..stem]).into_owned());
    let done = match names.as_slice() {
        [] => return Err(io::Error::new(ErrorKind::InvalidData, "there is nothing in it")),
        [one] => free((&folder, one), &goal, one)?,
        _ => {
            let above = Folder::open(into)?;
            let own = work.0.file_name().unwrap_or_default();
            rustix::fs::fchmod(&folder.fd, rustix::fs::Mode::from_raw_mode(0o755))?;
            free((&above, own), &goal, &stem)?
        }
    };
    // All of it is there only when it is on the disk.
    rustix::fs::syncfs(&goal.fd)?;
    Ok(done)
}

/// Packs these, which are all in one folder, into a new archive beside them.
pub fn pack(
    (folder, names): (&Path, &[OsString]),
    (kind, name): (Archive, &OsStr),
    tools: &Tools,
    control: &Control,
) -> io::Result<PathBuf> {
    let packer = tools.packs(kind).ok_or(ErrorKind::Unsupported)?;
    let goal = Folder::open(folder)?;
    let work = Work::new(folder)?;
    let made = work.0.join(format!("made{}", kind.end()));
    let mut command = match (packer, kind) {
        (Packer::BsdTar, Archive::Zip) => words(packer, &["--format", "zip", "-cf"]),
        (Packer::BsdTar, Archive::SevenZip) => words(packer, &["--format", "7zip", "-cf"]),
        (Packer::BsdTar | Packer::Tar, Archive::TarGz) => words(packer, &["-czf"]),
        (Packer::BsdTar | Packer::Tar, Archive::TarXz) => words(packer, &["-cJf"]),
        (Packer::BsdTar | Packer::Tar, Archive::TarZst) => words(packer, &["--zstd", "-cf"]),
        (Packer::BsdTar | Packer::Tar, _) => words(packer, &["-cf"]),
        (Packer::SevenZip(_), _) => words(packer, &["a", "-y", "-bd"]),
        // Links stay links.
        (Packer::Zip, _) => words(packer, &["-q", "-r", "-y"]),
        (Packer::Unzip, _) => return Err(ErrorKind::Unsupported.into()),
    };
    command.arg(&made);
    if packer == Packer::Tar {
        command.arg("--force-local");
    }
    // Some of them take a name that begins with a sign for something else.
    command.args(names.iter().map(|name| Path::new(".").join(name))).current_dir(folder);
    wait(command.spawn()?, control)?;
    File::open(&made)?.sync_all()?;
    let from = Folder::open(&work.0)?;
    let done = free((&from, made.file_name().unwrap_or_default()), &goal, name)?;
    goal.sync()?;
    Ok(done)
}

/// An empty folder in which another program works. What is left of it goes.
struct Work(PathBuf);

impl Work {
    fn new(beside: &Path) -> io::Result<Self> {
        let beside = fs::canonicalize(beside)?;
        for number in 0..MOST {
            let folder = beside.join(format!(".plumora-{}-{number}.part", std::process::id()));
            match DirBuilder::new().mode(0o700).create(&folder) {
                Ok(()) => return Ok(Self(folder)),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.0).is_ok() {
            remove(&self.0, &Control::default(), &mut |_| {});
        }
    }
}

/// Gives it the first of its names that nothing has.
fn free((from, name): (&Folder, &OsStr), to: &Folder, wanted: &OsStr) -> io::Result<PathBuf> {
    for number in 1..MOST {
        let new = numbered(wanted, number);
        match rename((from, name), (to, &new)) {
            Ok(()) => return Ok(to.path.join(new)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Until it is done, or somebody stops it. What it said first is why it did not work.
fn wait(mut child: Child, control: &Control) -> io::Result<()> {
    let said = child.stderr.take().map(|pipe| {
        thread::spawn(move || {
            let mut text = Vec::new();
            _ = pipe.take(1 << 16).read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        })
    });
    let done = loop {
        if let Some(done) = child.try_wait()? {
            break done;
        }
        if control.is_stopped() {
            child.kill()?;
            child.wait()?;
            return Err(ErrorKind::Interrupted.into());
        }
        thread::sleep(Duration::from_millis(40));
    };
    if done.success() {
        return Ok(());
    }
    let said = said.and_then(|said| said.join().ok()).unwrap_or_default();
    let first = said.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    Err(io::Error::other(if first.is_empty() { done.to_string() } else { plumora_base::clean(first) }))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::PathBuf;

    use super::{Archive, Packer, Tools, archive_of, pack, unpack};
    use crate::partner::Control;

    fn disk(name: &str) -> PathBuf {
        let top = std::env::temp_dir().join(format!("plumora-pack-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&top);
        fs::create_dir_all(top.join("out")).unwrap();
        top
    }

    #[test]
    fn an_archive_is_known_by_its_name() {
        let of = |name: &str| archive_of(OsStr::new(name));
        assert_eq!(of("a.tar.gz"), Some((Archive::TarGz, 7)));
        assert_eq!((of("A.ZIP"), of("a.tar.bz2")), (Some((Archive::Zip, 4)), Some((Archive::Tar, 8))));
        assert_eq!((of(".zip"), of("zip"), of("a.txt")), (None, None, None));
        assert_eq!((Archive::TarZst.end(), Archive::Tar.end()), (".tar.zst", ".tar"));
        let tools = Tools::among(&|name| ["tar", "unzip", "7zz", "xz"].contains(&name));
        assert_eq!(tools.unpacks(Archive::Zip), Some(Packer::SevenZip("7zz")));
        assert_eq!(
            (tools.packs(Archive::TarXz), tools.unpacks(Archive::Rar)),
            (Some(Packer::Tar), Some(Packer::SevenZip("7zz")))
        );
        assert_eq!(tools.packs(Archive::TarZst), None);
        assert_eq!(Tools::among(&|_| false).unpacks(Archive::Tar), None);
    }

    #[test]
    fn what_was_packed_comes_out_again() {
        let top = disk("round");
        fs::create_dir_all(top.join("-tree/ก")).unwrap();
        fs::write(top.join("-tree/ก/a b"), "x").unwrap();
        fs::write(top.join("@odd"), "y").unwrap();
        let (tools, control) = (Tools::find(), Control::default());
        for kind in [Archive::Zip, Archive::TarGz, Archive::TarXz, Archive::TarZst, Archive::SevenZip, Archive::Tar] {
            if tools.packs(kind).is_none() || tools.unpacks(kind).is_none() {
                println!("nobody here knows {kind:?}, so it was not tried");
                continue;
            }
            let name = format!("made{}", kind.end());
            let one = pack((&top, &["-tree".into()]), (kind, name.as_ref()), &tools, &control).unwrap();
            assert_eq!(unpack(&one, &top.join("out"), &tools, &control).unwrap(), top.join("out/-tree"), "{kind:?}");
            assert_eq!(fs::read_to_string(top.join("out/-tree/ก/a b")).unwrap(), "x");
            let both = pack((&top, &["-tree".into(), "@odd".into()]), (kind, name.as_ref()), &tools, &control).unwrap();
            assert_eq!(both, top.join(format!("made 2{}", kind.end())));
            let out = unpack(&both, &top.join("out"), &tools, &control).unwrap();
            assert_eq!(
                (out.clone(), fs::read_to_string(out.join("@odd")).unwrap()),
                (top.join("out/made 2"), "y".into())
            );
            assert_eq!(fs::read_dir(top.join("out")).unwrap().count(), 2, "{kind:?}");
            fs::remove_dir_all(top.join("out")).unwrap();
            fs::create_dir(top.join("out")).unwrap();
            [one, both].iter().for_each(|file| fs::remove_file(file).unwrap());
        }
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn nothing_gets_out_of_its_folder() {
        let (top, tools, control) = (disk("evil"), Tools::find(), Control::default());
        fs::create_dir_all(top.join("make/in")).unwrap();
        fs::write(top.join("kept"), "mine").unwrap();
        fs::write(top.join("make/kept"), "evil").unwrap();
        symlink(&top, top.join("make/way")).unwrap();
        let tar = |words: &[&str]| {
            let done = std::process::Command::new("tar").args(words).current_dir(top.join("make/in")).output().unwrap();
            assert!(done.status.success(), "{done:?}");
        };
        let path = top.join("a.tar");
        let file = path.to_str().unwrap();
        // One goes up, one has a whole path, and one goes through a link that comes before it.
        tar(&["-Pcf", file, "../kept"]);
        let outer = format!("--transform=s,^../kept,{}/kept,", top.display());
        tar(&["-Prf", file, &outer, "../kept"]);
        tar(&["-Prf", file, "--transform=s,^../,,", "../way"]);
        tar(&["-Prf", file, "--transform=s,^../kept,way/kept,", "../kept"]);
        _ = unpack(&path, &top.join("out"), &tools, &control);
        assert_eq!(fs::read_to_string(top.join("kept")).unwrap(), "mine");
        assert!(fs::read_dir(top.join("out")).unwrap().count() <= 1);
        // A broken one leaves nothing behind.
        fs::write(top.join("b.tar.gz"), "no archive").unwrap();
        let count = || fs::read_dir(top.join("out")).unwrap().count();
        let before = count();
        assert!(!unpack(&top.join("b.tar.gz"), &top.join("out"), &tools, &control).unwrap_err().to_string().is_empty());
        assert_eq!(count(), before);
        fs::set_permissions(top.join("out"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn one_that_is_stopped_leaves_nothing() {
        let (top, control) = (disk("stopped"), Control::default());
        fs::write(top.join("large"), vec![1; 50_000_000]).unwrap();
        control.stop();
        let error = pack((&top, &["large".into()]), (Archive::TarXz, "x.tar.xz".as_ref()), &Tools::find(), &control);
        assert_eq!(error.unwrap_err().kind(), std::io::ErrorKind::Interrupted);
        assert_eq!(fs::read_dir(&top).unwrap().count(), 2);
        fs::remove_dir_all(top).unwrap();
    }
}
