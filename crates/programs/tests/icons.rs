//! Icons in small themes, and how long hundreds of programs take.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use plumora_programs::{Folders, Icons, installed};

struct Disk(PathBuf);

impl Disk {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("plumora-icons-{}-{name}", std::process::id())))
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn folders(&self) -> Folders {
        Folders::new(vec![self.0.join("own"), self.0.join("system")], Some(self.0.join("home")))
    }

    fn finder(&self, theme: &str) -> impl FnMut(&str, u32) -> Option<String> {
        let (mut icons, root) = (Icons::new(&self.folders(), theme), self.0.clone());
        move |name, pixels| {
            icons.find(name, pixels).map(|it| it.strip_prefix(&root).unwrap().to_str().unwrap().to_string())
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn index(parents: &str, sizes: &[&str]) -> String {
    let mut text = format!("[Icon Theme]\nName=A\nInherits={parents}\nDirectories={}\n", sizes.join(","));
    for size in sizes {
        let kind = size
            .parse::<u32>()
            .map_or("Size=64\nType=Scalable\nMinSize=16\nMaxSize=512".into(), |it| format!("Size={it}\nType=Fixed"));
        text += &format!("[{size}]\n{kind}\n");
    }
    text
}

#[test]
fn the_best_size_of_the_best_theme_is_found() {
    let disk = Disk::new("best");
    disk.write("system/icons/A/index.theme", &index("B,hicolor", &["16", "48", "any"]));
    disk.write("system/icons/B/index.theme", &index("A,C", &["32"]));
    disk.write("system/icons/C/index.theme", &index("", &["32"]));
    for file in [
        "system/icons/A/16/edit.png",
        "system/icons/A/48/edit.png",
        "system/icons/A/any/edit.svg",
        "own/icons/A/48/edit.png",
        "system/icons/A/16/small.png",
        "system/icons/B/32/small.png",
        "system/icons/B/32/parent.png",
        "system/icons/C/32/grand.svg",
        "system/icons/hicolor/48x48/apps/program.png",
        "system/icons/hicolor/scalable/apps/program.svg",
        "home/.icons/loose.svg",
        "system/pixmaps/old.png",
        "system/pixmaps/older.xpm",
        "system/icons/B/outside.png",
    ] {
        disk.write(file, "");
    }
    let mut find = disk.finder("A");
    let mut is = |name: &str, pixels: u32, file: &str| {
        assert_eq!(find(name, pixels).as_deref(), (!file.is_empty()).then_some(file), "{name} {pixels}");
    };
    // The own file of a theme counts before that of the system.
    is("edit", 48, "own/icons/A/48/edit.png");
    is("edit", 48, "own/icons/A/48/edit.png");
    is("edit", 16, "system/icons/A/16/edit.png");
    is("edit", 200, "system/icons/A/any/edit.svg");
    // A bad size of the theme counts before a good one of another.
    is("small", 32, "system/icons/A/16/small.png");
    is("parent", 48, "system/icons/B/32/parent.png");
    is("grand.svg", 48, "system/icons/C/32/grand.svg");
    // The last theme has no index here.
    is("program", 48, "system/icons/hicolor/48x48/apps/program.png");
    is("program", 40, "system/icons/hicolor/scalable/apps/program.svg");
    is("loose", 48, "home/.icons/loose.svg");
    is("old", 0, "system/pixmaps/old.png");
    is("older.xpm", 48, "system/pixmaps/older.xpm");
    for name in ["nothing", "", ".", "..", "../B/outside", ".png", "a\0b"] {
        is(name, 48, "");
    }
    let mut find = disk.finder("no-such-theme");
    assert_eq!(find("program", 512).as_deref(), Some("system/icons/hicolor/scalable/apps/program.svg"));
    assert_eq!(find("edit", 48), None);
}

#[test]
fn a_theme_does_not_lead_out_of_its_folder() {
    let disk = Disk::new("out");
    let out =
        "[Icon Theme]\nDirectories=../../secret,/etc,48\n[../../secret]\nSize=48\n[/etc]\nSize=48\n[48]\nSize=x\n";
    disk.write("system/icons/A/index.theme", out);
    disk.write("system/icons/A/48/a.png", "");
    disk.write("system/secret/a.png", "");
    for theme in ["A", "../icons/A", "", "..", "/"] {
        assert_eq!(disk.finder(theme)("a", 48), None, "{theme}");
    }
}

#[test]
fn a_place_is_taken_as_it_is() {
    let disk = Disk::new("place");
    disk.write("opt/logo.PNG", "");
    disk.write("opt/logo.txt", "");
    fs::create_dir(disk.0.join("opt/folder.png")).unwrap();
    let mut icons = Icons::new(&disk.folders(), "hicolor");
    let mut find = |name: &str| icons.find(disk.0.join(name).to_str().unwrap(), 48);
    assert_eq!(find("opt/logo.PNG"), Some(disk.0.join("opt/logo.PNG")));
    assert_eq!(["opt/logo.txt", "opt/folder.png", "opt/no.svg"].map(&mut find), [None, None, None]);
}

/// Shows the times with `--nocapture`.
#[test]
fn hundreds_of_programs_are_quick() {
    const MANY: usize = 300;
    let disk = Disk::new("many");
    let sizes = [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512];
    let kinds = ["actions", "apps", "categories", "devices", "emblems", "mimetypes", "places", "status"];
    let mut index = String::new();
    let mut names = Vec::new();
    for size in sizes {
        for kind in kinds {
            names.push(format!("{size}x{size}/{kind}"));
            index += &format!("[{size}x{size}/{kind}]\nSize={size}\n");
            disk.write(&format!("system/icons/hicolor/{size}x{size}/{kind}/other.png"), "");
        }
    }
    disk.write("system/icons/hicolor/index.theme", &format!("[Icon Theme]\nDirectories={}\n{index}", names.join(",")));
    for number in 0..MANY {
        // As many languages as large programs have.
        let mut text =
            format!("[Desktop Entry]\nType=Application\nName=P{number}\nExec=p{number} %U\nIcon=p{number}\n");
        for language in 0..80 {
            text += &format!(
                "Name[l{language}]=Name\nComment[l{language}]=Some words about it\nKeywords[l{language}]=a;b;\n"
            );
        }
        disk.write(&format!("system/applications/org.example.P{number}.desktop"), &text);
        let size = sizes[number % sizes.len()];
        // Every tenth has no icon, which takes longest.
        if !number.is_multiple_of(10) {
            disk.write(&format!("system/icons/hicolor/{size}x{size}/apps/p{number}.png"), "");
        }
    }
    let begin = Instant::now();
    let programs = installed(&disk.folders(), &["th_TH", "th"]);
    let read = begin.elapsed();
    let begin = Instant::now();
    let mut icons = Icons::new(&disk.folders(), "Papirus");
    let found = programs.iter().filter(|it| icons.find(&it.icon, 48).is_some()).count();
    let first = begin.elapsed();
    let begin = Instant::now();
    let again = programs.iter().filter(|it| icons.find(&it.icon, 48).is_some()).count();
    let again_time = begin.elapsed();
    let begin = Instant::now();
    for _ in 0..1000 {
        assert!(plumora_programs::of_window(&programs, "org.unknown.Window").is_none());
    }
    let window = begin.elapsed() / 1000;
    println!("{MANY} programs: read {read:?}, icons {first:?}, again {again_time:?}, a window {window:?}");
    assert_eq!((programs.len(), found, again), (MANY, 270, 270));
    assert!(read + first < Duration::from_secs(3) && window < Duration::from_millis(3));
    assert!(Path::new(&programs[0].file).starts_with(&disk.0));
}
