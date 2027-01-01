use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use plumora_look::link::{Guard, Secret};

use super::{Found, Reader, Unread, cameras_in, parse, read, text};

fn of(code: &str) -> (String, Guard, Option<String>, bool) {
    let found = parse(code).unwrap_or_else(|why| panic!("{code}: {why:?}"));
    let password = found.password.map(|Secret(password)| password);
    (String::from_utf8(found.net.name).unwrap(), found.net.guard, password, found.is_hidden)
}

fn closed(name: &str, password: &str) -> (String, Guard, Option<String>, bool) {
    (name.into(), Guard::Password, Some(password.into()), false)
}

#[test]
fn a_code_of_a_network_is_read() {
    assert_eq!(of("WIFI:T:WPA;S:Home;P:long enough;;"), closed("Home", "long enough"));
    assert_eq!(of("wifi:S:Home;P:long enough;T:WPA2"), closed("Home", "long enough"));
    assert_eq!(of("WIFI:S:Home;P:long enough;;"), closed("Home", "long enough"));
    assert_eq!(of("WIFI:T:WPA;R:1;S:Home;P:long enough;K:abc=;;"), closed("Home", "long enough"));
    assert_eq!(
        of("WIFI:T:WPA;S:บ้าน;P:long enough;H:true;;"),
        ("บ้าน".into(), closed("", "long enough").1, Some("long enough".into()), true)
    );
    assert_eq!(of("WIFI:T:nopass;S:Cafe;;"), ("Cafe".into(), Guard::Open, None, false));
    assert_eq!(of("WIFI:S:Cafe;P:;H:false;;"), ("Cafe".into(), Guard::Open, None, false));
    // WPA3 takes a password of any length, and a key has 64 signs.
    assert_eq!(of("WIFI:T:SAE;S:New;P:abc;;"), closed("New", "abc"));
    let key = "0123456789abcdef".repeat(4);
    assert_eq!(of(&format!("WIFI:T:WPA;S:A;P:{key};;")), closed("A", &key));
}

#[test]
fn signs_with_a_meaning_can_be_in_it() {
    assert_eq!(of(r#"WIFI:T:WPA;S:a\:b\,\"c\\;P:p\;a\\ss\:wo\"rd;;"#), closed(r#"a:b,"c\"#, r#"p;a\ss:wo"rd"#));
    assert_eq!(of(r#"WIFI:T:WPA;S:"1234";P:"12345678";;"#), closed("1234", "12345678"));
    assert_eq!(of(r#"WIFI:T:WPA;S:\"1234\";P:a:b:c:d:e;;"#), closed("\"1234\"", "a:b:c:d:e"));
    assert_eq!(of("WIFI:T:WPA;S:\";P:12345678;;").0, "\"");
    assert_eq!(of(r"WIFI:S:end\").0, "end");
}

#[test]
fn what_cannot_be_joined_has_a_reason() {
    let why = |code: &str| parse(code).unwrap_err();
    for other in ["", "WIFI", "https://example.com", "ไทยWIFI:S:a;;", "MECARD:N:a;;"] {
        assert_eq!(why(other), Unread::Other, "{other}");
    }
    let long = format!("WIFI:S:{};;", "ก".repeat(11));
    let broken =
        ["WIFI:", "WIFI:;;", "WIFI:S:;;", "WIFI:T:WPA;S:a;;", "WIFI:T:WPA;S:a;P:short;;", "WIFI:T:X;S:a;;", &long];
    for broken in broken {
        assert_eq!(why(broken), Unread::Broken, "{broken}");
    }
    for company in ["WIFI:T:WPA2-EAP;S:a;E:PEAP;I:me;P:12345678;;", "WIFI:T:WPA;S:a;PH2:MSCHAPV2;P:12345678;;"] {
        assert_eq!(why(company), Unread::Company, "{company}");
    }
    assert_eq!(why("WIFI:T:WEP;S:a;P:12345;;"), Unread::Old);
}

#[test]
fn old_letters_are_read_and_nothing_is_told_of_a_password() {
    let found = read(text(b"WIFI:S:caf\xe9;T:WPA;P:geheim123;;\n".to_vec())).unwrap();
    assert_eq!(found.net.name, "café".as_bytes());
    assert!(!format!("{found:?}").contains("geheim"));
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-scan-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    /// A program that does as if it was ZBar.
    fn program(&self, does: &str) -> PathBuf {
        let program = self.0.join("zbar");
        fs::write(&program, format!("#!/bin/sh\n{does}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn told(program: &Path, patience: Duration) -> Result<Found, Unread> {
    let reader = Reader::new(program.to_str().unwrap(), &[], Path::new("/dev/null"), patience);
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(20) {
        if let Some(told) = reader.told() {
            return told;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("nothing was told");
}

#[test]
fn a_program_looks_for_the_code() {
    let folder = Folder::new("program");
    let long = Duration::from_secs(20);
    let found = told(&folder.program("sleep 0.2; printf 'WIFI:T:WPA;S:Home;P:long enough;;'"), long).unwrap();
    assert_eq!(found.net.name, b"Home");
    assert_eq!(told(&folder.program("exit 4"), long), Err(Unread::NoCode));
    assert_eq!(told(&folder.program("exit 1"), long), Err(Unread::Closed));
    assert_eq!(told(&folder.0.join("none"), long), Err(Unread::Closed));
    assert_eq!(told(&folder.program("exec sleep 60"), Duration::from_millis(300)), Err(Unread::Late));
}

#[test]
fn the_camera_goes_off_when_nobody_wants_it_any_more() {
    let folder = Folder::new("ends");
    let (begun, ended) = (folder.0.join("begun"), folder.0.join("process"));
    let program = folder.program(&format!("echo $$ > {}; touch {}; exec sleep 60", ended.display(), begun.display()));
    let reader = Reader::new(program.to_str().unwrap(), &[], Path::new("/dev/null"), Duration::from_secs(60));
    let wait = |is: &dyn Fn() -> bool| {
        (0..500).any(|_| {
            is() || {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        })
    };
    assert!(wait(&|| begun.exists()));
    drop(reader);
    let process = fs::read_to_string(&ended).unwrap();
    assert!(wait(&|| !Path::new("/proc").join(process.trim()).exists()));
}

#[test]
fn cameras_are_found_without_their_second_entries() {
    let folder = Folder::new("cameras");
    for (name, index) in [("video10", "0"), ("video2", "0"), ("video3", "1"), ("vbi0", "0")] {
        fs::create_dir_all(folder.0.join(name)).unwrap();
        fs::write(folder.0.join(name).join("index"), format!("{index}\n")).unwrap();
    }
    assert_eq!(cameras_in(&folder.0), [Path::new("/dev/video2"), Path::new("/dev/video10")]);
    assert!(cameras_in(Path::new("/nowhere")).is_empty());
}
