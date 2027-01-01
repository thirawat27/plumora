//! Runs the command in a folder of its own, where no desktop runs.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-command-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// With which number it ends, and what it says.
    fn run(&self, words: &str) -> (i32, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plumora"));
        command
            .env("XDG_CONFIG_HOME", &self.0)
            .env("XDG_RUNTIME_DIR", &self.0)
            .env("XDG_STATE_HOME", self.0.join("state"))
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env_remove("WAYLAND_SOCKET")
            .args(words.split_whitespace());
        let ended = command.output().unwrap();
        let said = String::from_utf8([ended.stdout, ended.stderr].concat()).unwrap();
        (ended.status.code().unwrap(), said.trim_end().to_string())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn settings_can_be_seen_and_changed() {
    let home = Home::new("settings");
    let is = |text: &str| (0, text.to_string());
    assert_eq!(home.run("setting look.dark"), is("false"));
    assert_eq!(home.run("setting look.dark on"), is(""));
    assert_eq!(home.run("setting look.dark"), is("true"));
    assert_eq!(home.run("setting time.hours 24"), is(""));
    assert_eq!(home.run("--json setting time.hours"), is("\"24\""));
    let all: serde_json::Value = serde_json::from_str(&home.run("--json setting").1).unwrap();
    assert_eq!((&all["look.dark"], &all["bar.date"]), (&true.into(), &true.into()));
    assert_eq!(home.run("setting bar.programs files,org.a.Web"), is(""));
    assert_eq!(home.run("setting bar.programs"), is("files,org.a.Web"));
    assert_eq!(home.run("--json setting bar.programs"), is("[\"files\",\"org.a.Web\"]"));
    assert_eq!(home.run("setting bar.programs usual"), is(""));
    let table = home.run("setting").1;
    let is_hours = |line: &str| line.split_whitespace().eq("time.hours 24 one of usual, 12, 24".split(' '));
    assert!(table.lines().any(is_hours), "{table}");
    assert_eq!(home.run("setting look.dark usual"), is(""));
    assert_eq!(fs::read_to_string(home.0.join("plumora/settings.toml")).unwrap(), "[time]\nhours = \"24\"\n");
}

#[test]
fn sets_of_programs_are_kept() {
    let home = Home::new("sets");
    let is = |text: &str| (0, text.to_string());
    assert_eq!(home.run("sets keep Work firefox foot firefox"), is(""));
    assert_eq!(home.run("sets keep Play mpv"), is(""));
    assert_eq!(home.run("sets keep Work foot"), is(""));
    assert_eq!(home.run("sets"), is("Work  foot\nPlay  mpv"));
    assert_eq!(home.run("sets forget Work"), is(""));
    assert_eq!(home.run("--json sets"), is("{\"name\":\"Play\",\"programs\":[\"mpv\"]}"));
    assert_eq!((home.run("sets open Work").0, home.run("sets forget Work").0, home.run("sets keep Work").0), (2, 2, 2));
    assert_eq!(home.run("sets keep Lost no.such.program"), is(""));
    assert_eq!(home.run("sets open Lost").0, 1);
}

#[test]
fn all_settings_go_to_another_computer_and_back() {
    let (old, new) = (Home::new("old"), Home::new("new"));
    for words in ["look.dark on", "windows.gap 3", "bar.date off"] {
        assert_eq!(old.run(&format!("setting {words}")).0, 0);
    }
    let text = "\n[keyboard]\nkeys = [\"super+b = run foot\"]\n";
    let place = old.0.join("plumora/settings.toml");
    fs::write(&place, fs::read_to_string(&place).unwrap() + text).unwrap();
    let file = old.0.join("all").display().to_string();
    assert_eq!(old.run(&format!("move save {file}")), (0, String::new()));
    assert_eq!(new.run("setting windows.corners 5").0, 0);
    let (code, said) = new.run(&format!("move show {file}"));
    assert!(code == 0 && said.contains("look.dark") && said.contains("false -> true"), "{said}");
    assert!(said.contains("super+b runs `run foot`") && !said.contains("screens"), "{said}");
    assert_eq!(new.run("setting look.dark").1, "false");
    assert!(new.run(&format!("move open {file}")).1.starts_with("4 settings"));
    assert_eq!((new.run("setting look.dark").1, new.run("setting windows.corners").1), ("true".into(), "12".into()));
    assert_eq!(new.run("setting keyboard.keys").1, "");
    assert_eq!(new.run(&format!("move open {file} --commands")).0, 0);
    assert_eq!(new.run("setting keyboard.keys").1, "super+b = run foot");
    assert_eq!(new.run("move back"), (0, String::new()));
    assert_eq!((new.run("setting keyboard.keys").1, new.run("move back").0), (String::new(), 1));
    assert_eq!(new.run("move open /nowhere").0, 1);
}

#[test]
fn it_ends_as_it_should_when_nobody_reads_its_words() {
    let home = Home::new("unread");
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut command = Command::new(env!("CARGO_BIN_EXE_plumora"));
    command.env("XDG_CONFIG_HOME", &home.0).env("XDG_RUNTIME_DIR", &home.0).arg("dance").stderr(writer);
    assert_eq!(command.status().unwrap().code(), Some(2));
}

#[test]
fn mistakes_are_told() {
    let home = Home::new("mistakes");
    let blue = "plumora: look.dark has to be true or false, or usual";
    assert_eq!(home.run("setting look.dark blue"), (2, blue.into()));
    assert_eq!(home.run("setting look.light").0, 2);
    assert_eq!(home.run("dance").0, 2);
    assert_eq!(home.run("events").0, 1);
    assert_eq!((home.run("notices").0, home.run("notice Hello").0, home.run("notice").0), (1, 1, 2));
    assert_eq!((home.run("panel").0, home.run("play").0, home.run("next song").0), (1, 1, 2));
    assert_eq!((home.run("trace").0, home.run("trace soon").0, home.run("trace 0").0), (1, 2, 2));
    assert_eq!(home.run("check"), (0, "everything counts".into()));
    fs::create_dir_all(home.0.join("plumora")).unwrap();
    fs::write(home.0.join("plumora/settings.toml"), "[look]\ndark = 3\n???\n").unwrap();
    let said = "line 3 cannot be understood\nlook.dark has to be true or false\nplumora: these 2 do not count";
    assert_eq!(home.run("check"), (1, said.into()));
}

#[test]
fn a_picture_needs_a_session_and_clear_words() {
    let home = Home::new("shots");
    let there = home.0.join("there.png");
    fs::write(&there, "").unwrap();
    for wrong in ["cat", "screen window", "--save", "--copy --save a.png", "--after soon", "--after 900"] {
        assert_eq!(home.run(&format!("shot {wrong}")).0, 2, "{wrong}");
    }
    assert!(home.run(&format!("shot --save {}", there.display())).1.ends_with("is there already"));
    for words in ["shot", "shot screen --copy", "shot area --pointer --after 3 --save a.png", "color"] {
        let (code, said) = home.run(words);
        assert_eq!((code, said.contains("no picture")), (1, true), "{words}: {said}");
    }
}

#[test]
fn nobody_leaves_without_a_desktop() {
    let home = Home::new("leave");
    assert_eq!(home.run("leave away").0, 2);
    for words in ["leave", "leave off", "restart"] {
        let (code, said) = home.run(words);
        assert_eq!((code, said.contains("answers")), (1, true), "{words}: {said}");
    }
}

#[test]
fn screens_need_a_desktop() {
    let home = Home::new("screens");
    for words in ["screens", "--json screens", "screens DP-1", "screens DP-1 off"] {
        let (code, said) = home.run(words);
        assert_eq!((code, said.contains("cannot be seen")), (1, true), "{words}: {said}");
    }
}
