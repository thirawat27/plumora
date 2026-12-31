//! Each test writes a small project that breaks one rule, or none.

use std::fs;
use std::path::PathBuf;

use super::look;

struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("plumora-check-{}-{name}", std::process::id()));
        let project = Self(root);
        project.write("Cargo.toml", "[workspace]\n");
        for (path, text) in files {
            project.write(path, text);
        }
        project
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn found(&self) -> Vec<String> {
        look(&self.0).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PLAIN: &str = "[package]\nname = \"it\"\n";

#[test]
fn a_crate_may_use_what_the_table_allows() {
    let project = Project::new(
        "allowed",
        &[
            ("crates/base/Cargo.toml", PLAIN),
            ("crates/words/Cargo.toml", "[dependencies]\nbase = { path = \"../base\" }\n"),
            ("apps/bar/Cargo.toml", "[dependencies]\nwords = { path = \"../../crates/words\" }\nserde = \"1\"\n"),
        ],
    );
    assert!(project.found().is_empty(), "{:?}", project.found());
}

#[test]
fn a_crate_may_not_use_one_above_it() {
    let project = Project::new("above", &[("crates/base/Cargo.toml", "[dependencies]\nw = { path = \"../words\" }\n")]);
    assert_eq!(project.found(), ["crates/base: may not use crates/words"]);
}

#[test]
fn an_app_may_not_use_an_app_not_even_through_the_workspace_or_for_tests() {
    let project = Project::new(
        "apps",
        &[
            ("Cargo.toml", "[workspace.dependencies]\nmenu = { path = \"apps/menu\" }\n"),
            ("apps/bar/Cargo.toml", "[dev-dependencies]\nmenu.workspace = true\n"),
            ("apps/desk/Cargo.toml", "[target.'cfg(unix)'.dependencies]\nn = { path = \"../../services/network\" }\n"),
            ("apps/daemon/Cargo.toml", "[dependencies]\nn = { path = \"../../services/network\" }\n"),
        ],
    );
    assert_eq!(project.found(), ["apps/bar: may not use apps/menu", "apps/desk: may not use services/network"]);
}

#[test]
fn a_new_crate_must_be_in_the_table() {
    let project = Project::new("new", &[("crates/helpers/Cargo.toml", PLAIN)]);
    assert_eq!(project.found(), ["crates/helpers: is not in the table of docs/PLAN.md"]);
}

#[test]
fn modules_that_need_each_other_are_found() {
    let project = Project::new(
        "circle",
        &[
            ("apps/bar/Cargo.toml", PLAIN),
            ("apps/bar/src/main.rs", "mod a; mod b; mod c; fn main() { a::go(); }"),
            ("apps/bar/src/a.rs", "use crate::b::B; pub fn go() {}"),
            ("apps/bar/src/b.rs", "pub struct B; fn x() { println!(\"{}\", crate::c::d::E); }"),
            ("apps/bar/src/c/mod.rs", "pub mod d;"),
            ("apps/bar/src/c/d.rs", "use super::super::{a::go, b}; pub const E: u8 = 1;"),
        ],
    );
    assert_eq!(project.found(), ["apps/bar: these modules need each other: a, b, c::d"]);
}

#[test]
fn a_child_may_not_need_what_uses_it() {
    let files = [
        ("apps/bar/Cargo.toml", PLAIN),
        ("apps/bar/src/main.rs", "mod a; struct Everything; fn main() { a::go(&Everything) }"),
        ("apps/bar/src/a.rs", "pub fn go(all: &crate::Everything) {}"),
    ];
    assert_eq!(Project::new("child", &files).found(), ["apps/bar: these modules need each other: a, crate"]);
}

#[test]
fn tests_and_names_that_are_no_modules_do_not_count() {
    let project = Project::new(
        "tests",
        &[
            ("apps/bar/Cargo.toml", PLAIN),
            ("apps/bar/src/main.rs", "mod a; mod b; fn main() { a::go(); b::go(); }"),
            (
                "apps/bar/src/a.rs",
                "pub(crate) fn go() { x.b(); X::b::<u8>(); } #[cfg(test)] mod tests { use crate::b; }",
            ),
            ("apps/bar/src/b.rs", "use crate::a; mod inner { use super::go; } pub fn go() { a::go() }"),
        ],
    );
    assert!(project.found().is_empty(), "{:?}", project.found());
}

#[test]
fn long_files_and_unsafe_code_are_found() {
    let long = "// a line\n".repeat(501);
    let project = Project::new(
        "files",
        &[
            ("package/long.sh", &long),
            ("apps/bar/src/emoji_table.rs", &long),
            ("apps/bar/src/main.rs", "fn main() {\n    unsafe { go() }\n}"),
            ("apps/lock/src/pam.rs", "fn ask() { unsafe { go() } }"),
            ("crates/surface/src/lib.rs", "// \"unsafe\"\nfn ask() { unsafe { go() } }"),
        ],
    );
    assert_eq!(
        project.found(),
        ["apps/bar/src/main.rs:2: may not be unsafe", "package/long.sh: has 501 lines, more than 500"]
    );
}

#[test]
fn texts_that_a_language_lacks_are_found() {
    let entry = |english: &str, own: &str| format!("msgid \"{english}\"\nmsgstr \"{own}\"\n\n");
    let thai = [
        "msgctxt \"short\"\nmsgid \"May\"\nmsgstr \"x\"\n",
        &entry("Close", "ปิด"),
        &entry("Until {time}.", "ถึง {tiem}"),
        &entry("Say “{name}”\\nnow", "{name}"),
        &entry("Empty", ""),
        "#, fuzzy\n",
        &entry("Guessed", "x"),
    ];
    let arabic = ["Close", "Until {time}.", "Say “{name}”\\nnow", "Empty", "Guessed", "May", "On", "Off", "Many"];
    let code = r#"
fn show(words: &Words) {
    words.say("Close");
    words.fill("Until {time}.", &[("time", "no text")]);
    words.fill("Say \u{201c}{name}” \
        now", &[]);
    line!(words.say("Empty"), words.say(r"Guessed"));
    words.say(if way == "no text" { "On" } else { log("no text"); "Off" });
    words.say(match kind { "no text" => "May", _ => "Many" });
    words.say(name);
    say("no text"); painter.fill(dot, "no text"); // .say("no text")
}
const ALL: [&str; 1] = [plumora_words::to_say("In a table")];
#[cfg(test)]
mod tests { fn it() { words.say("no text"); } }
"#;
    let project = Project::new(
        "texts",
        &[
            ("assets/words/th.po", &thai.concat()),
            ("assets/words/ar.po", &arabic.map(|text| entry(text, text)).concat()),
            ("apps/bar/src/main.rs", &code.replace(" \\\n", "\\n\\\n")),
            ("apps/bar/src/tests.rs", "fn it() { words.say(\"no text\"); }"),
            ("crates/look/src/lib.rs", "fn it() { words.say(\"Close\"); }"),
        ],
    );
    let lacks = |line: u8, text: &str, files: &str| {
        format!("apps/bar/src/main.rs:{line}: {text:?} has no translation that fits in {files}")
    };
    let (both, thai) = ("assets/words/ar.po, assets/words/th.po", "assets/words/th.po");
    let expected = [
        lacks(4, "Until {time}.", thai),
        lacks(7, "Empty", thai),
        lacks(7, "Guessed", thai),
        lacks(8, "Off", thai),
        lacks(8, "On", thai),
        lacks(9, "Many", thai),
        lacks(9, "May", thai),
        lacks(13, "In a table", both),
    ];
    assert_eq!(project.found(), expected);
}
