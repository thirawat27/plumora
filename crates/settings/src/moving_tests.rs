use std::fs;
use std::path::{Path, PathBuf};

use super::{Arrival, pack_all, runs};
use crate::file::Settings;
use crate::{BARS, DARK, FOLLOW, KEYS, LANGUAGE, PROGRAM_SETS, SCREENS, SHOT_FOLDER, WALLPAPER};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-moving-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const MARK: &str = "[moving]\nversion = 1\n";

fn read(text: &str) -> Arrival {
    Arrival::read(&format!("{MARK}{text}")).unwrap()
}

#[test]
fn everything_of_a_person_goes_to_another_computer() {
    let folder = Folder::new("all");
    fs::write(folder.0.join("sea.jpg"), [0, 255, 7]).unwrap();
    fs::write(folder.0.join("sky.png"), [1, 2]).unwrap();
    let old = Settings::read(
        "[look]\ndark = true\nwallpaper = \"~/sea.jpg\"\n[windows]\nfollow = true\n\
         [screens]\nall = [\"DP-1 = scale 2\"]\n[language]\ndesktop = \"th_TH.UTF-8\"\n\
         [programs]\nsets = [{ name = \"Work\", programs = [\"foot\"], wallpaper = \"~/sky.png\" }, \
         { name = \"Lost\", programs = [], wallpaper = \"/gone.png\" }]\n",
    );
    let parcel = pack_all(&old, &folder.0);
    assert!(parcel.left.len() == 1 && parcel.left[0].starts_with("/gone.png"), "{:?}", parcel.left);
    let arrival = Arrival::read(&parcel.text).unwrap();
    assert!(arrival.skipped.is_empty() && arrival.commands.is_empty(), "{:?}", arrival.skipped);
    let mut new = Settings::read("[windows]\ngap = 3\n[screens]\nall = [\"eDP-1 = scale 1\"]\n");
    let names: Vec<_> = arrival.changes(&new, true).iter().map(|change| change.name).collect();
    assert_eq!(names, ["look.dark", "look.wallpaper", "programs.sets", "windows.gap", "windows.follow"]);
    arrival.settle(&mut new, &folder.0.join("pictures"), true).unwrap();
    assert!(new.get(&DARK) && new.get(&FOLLOW) && new.chosen("windows.gap").is_none());
    assert_eq!(new.get(&WALLPAPER), folder.0.join("pictures/sea.jpg").to_string_lossy());
    let sets = new.get(&PROGRAM_SETS);
    let papers: Vec<_> = sets.iter().map(|set| set.work.as_ref().unwrap().wallpaper.clone()).collect();
    assert_eq!(papers, [Some(folder.0.join("pictures/sky.png").to_string_lossy().into_owned()), None]);
    assert_eq!((new.get(&SCREENS)[0].0.as_str(), new.get(&LANGUAGE)), ("eDP-1", "system".into()));
    // What is usual is not written, so that it can still become another usual.
    assert!(!new.text().contains("font"), "{}", new.text());
}

#[test]
fn a_file_from_somebody_cannot_do_anything_else() {
    for wrong in ["", "a picture", "[look]\ndark = true\n", "[moving]\nversion = 2\n", "[moving]\nversion = \"1\"\n"] {
        assert!(Arrival::read(wrong).is_err(), "{wrong}");
    }
    for name in ["../a.png", "/etc/a.png", ".a.png", "a.desktop", "a\\nb.png", "a\\\\b.png", ""] {
        let text = format!("{MARK}[[picture]]\nname = \"{name}\"\ndata = \"TWFu\"\n");
        assert!(Arrival::read(&text).is_err(), "{name}");
    }
    assert!(Arrival::read(&format!("{MARK}[[picture]]\nname = \"a.png\"\ndata = \"?\"\n")).is_err());
    assert!(Arrival::read(&format!("{MARK}{}", "[[picture]]\nname = \"a.png\"\ndata = \"\"\n".repeat(25))).is_err());
    let arrival = read(
        "[look]\nwallpaper = \"/etc/passwd\"\ndark = 7\n[shot]\nfolder = \"../../.config\"\n[new]\nthing = 1\n\
         [screens]\nall = [\"DP-1 = off\"]\n[programs]\nsets = [{ name = \"A\", wallpaper = \"~/x\" }]\n",
    );
    assert_eq!(arrival.skipped, ["look.dark", "new.thing", "screens.all", "look.wallpaper", "shot.folder"]);
    let mut settings = Settings::default();
    arrival.settle(&mut settings, Path::new("/nowhere"), true).unwrap();
    assert_eq!(settings.get(&PROGRAM_SETS)[0].work.as_ref().unwrap().wallpaper, None);
    assert_eq!((settings.get(&WALLPAPER), settings.get(&SHOT_FOLDER)), ("Plumora".into(), "Screenshots".into()));
    assert_eq!(read("[look]\nwallpaper = \"picture 1\"\n").skipped, ["look.wallpaper"]);
}

#[test]
fn keys_with_commands_come_only_when_somebody_wants_them() {
    for does in ["run foot", "tabs, run a", "if focus then run a", "RUN a", "run trusted a", "run plumora a; b"] {
        assert!(runs(does), "{does}");
    }
    for does in ["close", "run plumora lock", "run plumora microphone on", "ask overview", "workspace next"] {
        assert!(!runs(does), "{does}");
    }
    let arrival = read("[keyboard]\nkeys = [\"super+b = run sh -c x\", \"super+q = close\"]\n");
    assert_eq!(arrival.commands, [("super+b".into(), "run sh -c x".into())]);
    let keys = |with| {
        let mut settings = Settings::default();
        arrival.settle(&mut settings, Path::new("/nowhere"), with).unwrap();
        settings.get(&KEYS).len()
    };
    assert_eq!((keys(false), keys(true)), (1, 2));
}

#[test]
fn bars_of_other_screens_are_on_all() {
    let arrival = read(
        "[bar]\nall = [{ edge = \"top\", screen = \"DP-1\" }, { edge = \"top\", screen = \"DP-2\" }, \
         { edge = \"left\", screen = \"DP-2\" }]\n",
    );
    let mut settings = Settings::default();
    arrival.settle(&mut settings, Path::new("/nowhere"), false).unwrap();
    let bars = settings.get(&BARS);
    assert!(bars.len() == 2 && bars.iter().all(|bar| bar.screen.is_none()));
}

#[test]
fn a_pipe_and_a_file_that_is_too_large_are_not_read() {
    let folder = Folder::new("large");
    let file = folder.0.join("large");
    fs::File::create(&file).unwrap().set_len(super::WHOLE + 1).unwrap();
    assert!(Arrival::open(&file).err().unwrap().contains("too large"));
    assert!(Arrival::open(&folder.0).err().unwrap().contains("no file"));
    assert!(Arrival::open(Path::new("/dev/zero")).err().unwrap().contains("no file"));
}
