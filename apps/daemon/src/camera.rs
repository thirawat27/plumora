//! Which programs have a camera open. The kernel tells when somebody opens or closes one, so nothing has to be looked at
//! again and again.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io;
use std::mem::MaybeUninit;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use plumora_base::complain;
use plumora_busy::{Of, Reader as Processes, works};
use plumora_link::State;
use plumora_programs::{Folders, installed};
use plumora_words::Language;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fd::OwnedFd;
use rustix::fs::inotify::{CreateFlags, Reader, WatchFlags, add_watch, init};
use rustix::io::Errno;

/// Many programs open a camera only to see which ones there are.
const PAUSE: Duration = Duration::from_millis(700);
/// They hand the picture of a camera on to others, and nobody knows to whom.
const BETWEEN: [&str; 2] = ["pipewire", "wireplumber"];

/// `tell` hears it once at the beginning, and whenever it changes.
pub fn start(tell: impl Fn(State) + Send + 'static) {
    thread::spawn(move || {
        if let Err(error) = follow(Path::new("/dev"), &tell) {
            complain!("plumora-daemon: nobody sees whether a camera is used: {error}");
        }
    });
}

fn follow(folder: &Path, tell: &dyn Fn(State)) -> io::Result<()> {
    let ears = init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?;
    // A new one may only be opened a little after it has come.
    add_watch(&ears, folder, WatchFlags::CREATE | WatchFlags::DELETE | WatchFlags::ATTRIB)?;
    let mut last = None;
    loop {
        for camera in cameras(folder) {
            // One that this person may not open is used by nobody here. The same one again changes nothing.
            let _ = add_watch(&ears, &camera, WatchFlags::OPEN | WatchFlags::CLOSE);
        }
        let users = users(folder, Path::new("/proc"));
        let now = if users.is_empty() { BTreeSet::new() } else { names(&users) };
        if last.as_ref() != Some(&now) {
            tell(State::Camera(now.iter().cloned().collect()));
            last = Some(now);
        }
        wait(&ears, folder)?;
    }
}

fn is_camera(name: &str) -> bool {
    name.strip_prefix("video").is_some_and(|number| !number.is_empty() && number.bytes().all(|it| it.is_ascii_digit()))
}

fn cameras(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    all.filter(|entry| entry.file_name().to_str().is_some_and(is_camera)).map(|entry| entry.path()).collect()
}

/// Until something has happened with a camera, and nothing more does.
fn wait(ears: &OwnedFd, folder: &Path) -> io::Result<()> {
    let mut has_news = false;
    loop {
        let pause = Timespec::try_from(PAUSE).map_err(io::Error::other)?;
        match poll(&mut [PollFd::new(ears, PollFlags::IN)], has_news.then_some(&pause)) {
            Ok(0) => return Ok(()),
            Ok(_) => has_news |= hear(ears, folder)?,
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// Reads all that has come. Other things come and go in this folder, too.
fn hear(ears: &OwnedFd, folder: &Path) -> io::Result<bool> {
    let mut space = [MaybeUninit::uninit(); 4096];
    let mut reader = Reader::new(ears, &mut space);
    let mut has_news = false;
    loop {
        match reader.next() {
            // Without a name it is a camera itself.
            Ok(event) => {
                has_news |= event.file_name().is_none_or(|name| name.to_str().is_ok_and(is_camera));
            }
            Err(Errno::INTR) => {}
            Err(Errno::AGAIN) => return Ok(has_news),
            Err(error) => {
                return Err(io::Error::new(io::Error::from(error).kind(), format!("{}: {error}", folder.display())));
            }
        }
    }
}

/// The processes of this person that have one open. Nobody may look into those of others.
fn users(folder: &Path, processes: &Path) -> Vec<u32> {
    if cameras(folder).is_empty() {
        return Vec::new();
    }
    let has_one = |process: &Path| {
        let files = fs::read_dir(process.join("fd")).into_iter().flatten().flatten();
        files.filter_map(|file| fs::read_link(file.path()).ok()).any(|file| {
            file.parent() == Some(folder) && file.file_name().and_then(|name| name.to_str()).is_some_and(is_camera)
        })
    };
    let all = fs::read_dir(processes).into_iter().flatten().flatten();
    let numbers = all.filter_map(|entry| Some((entry.file_name().to_str()?.parse().ok()?, entry.path())));
    numbers.filter(|(_, process)| has_one(process)).map(|(number, _)| number).collect()
}

/// For people. One that is not known has no name.
fn names(users: &[u32]) -> BTreeSet<String> {
    let languages = Language::of_session().names();
    let programs = installed(&Folders::of_session(), &languages.iter().map(String::as_str).collect::<Vec<_>>());
    let named: HashMap<&str, &str> = programs.iter().map(|it| (it.id.as_str(), it.name.as_str())).collect();
    let all = works(&Processes::default().read(), &programs, plumora_base::User::own_number());
    let used = all.into_iter().filter(|work| work.all.iter().any(|number| users.contains(number)));
    let names = used.map(|work| match work.of {
        Of::Program(id) => named.get(id.as_str()).map_or(id.clone(), ToString::to_string),
        Of::Other(name) if BETWEEN.iter().any(|one| name.starts_with(one)) => String::new(),
        Of::Other(name) => name,
        Of::Desktop | Of::System => String::new(),
    });
    names.collect()
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use plumora_link::State;

    use super::{follow, is_camera};

    #[test]
    fn whoever_opens_a_camera_is_told_until_it_is_closed() {
        let folder = std::env::temp_dir().join(format!("plumora-camera-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (says, heard) = channel();
        let place = folder.clone();
        thread::spawn(move || follow(&place, &|state| says.send(state).unwrap()));
        let next = || match heard.recv_timeout(Duration::from_secs(20)) {
            Ok(State::Camera(all)) => all.len(),
            other => panic!("{other:?}"),
        };
        assert_eq!(next(), 0);
        // It is plugged in later, and something else beside it does not count.
        fs::write(folder.join("video0"), "").unwrap();
        fs::write(folder.join("null"), "").unwrap();
        let _other = File::open(folder.join("null")).unwrap();
        assert!(heard.recv_timeout(Duration::from_millis(1500)).is_err());
        let open = File::open(folder.join("video0")).unwrap();
        assert_eq!(next(), 1);
        drop(open);
        assert_eq!(next(), 0);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_cameras_are_cameras() {
        assert_eq!(
            ["video0", "video12", "video", "videodev", "null"].map(is_camera),
            [true, true, false, false, false]
        );
    }
}
