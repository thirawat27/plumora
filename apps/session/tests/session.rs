//! Runs the program with a window manager that is only a script.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use plumora_link::{
    Began, CastAsked, CastDoes, CastTold, CastWanted, SessionAct, ShotDone, ShotWanted, ShotWhat, VideoWanted,
    VideoWhat, ask_session, ask_shot, line,
};

struct Folder(PathBuf);

/// Another process writes it. While this one has a file open for writing, a test beside this one may start a program,
/// which has it open as well for a moment, and then nobody can start the file.
fn write_program(path: &Path, does: &str) {
    let write = "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod 755 \"$0\"";
    let written = Command::new("/bin/sh").arg("-c").arg(write).arg(path).arg(does).status().unwrap();
    assert!(written.success());
}

impl Folder {
    /// A folder with a `luminus` that does this, and with the programs that hear of the session.
    fn new(name: &str, manager: &str) -> Self {
        Self::with_bar(name, manager, "exec >&- 2>&-; exec sleep 5")
    }

    fn with_bar(name: &str, manager: &str, bar: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-session-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let tells = "echo \"$(basename \"$0\") $*\" >&2";
        for (program, does) in [
            ("luminus", manager),
            ("plumora-bar", bar),
            ("plumora-desk", "exec >&- 2>&-; exec sleep 5"),
            ("plumora-menu", "exec >&- 2>&-; exec sleep 5"),
            ("plumora-ask", "exec >&- 2>&-; exec sleep 5"),
            ("plumora-frames", "exec >&- 2>&-; exec sleep 5"),
            // Its input ends with the session.
            (
                "plumora-daemon",
                "[ \"$*\" = --with-input ] || exit 9; exec > /dev/null 2>&1; cat; echo $WAYLAND_DISPLAY > \"$0.ended\"",
            ),
            ("plumora-portal", "exec > /dev/null 2>&1; exec cat"),
            ("dbus-update-activation-environment", tells),
            ("systemctl", tells),
        ] {
            write_program(&folder.join(program), does);
        }
        Self(folder)
    }

    fn session(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plumora-session"));
        let path = format!("{}:/usr/bin:/bin", self.0.display());
        command.env("PLUMORA_PROGRAMS", &self.0).env("PATH", path).stderr(Stdio::piped());
        command.env("XDG_CONFIG_HOME", &self.0).env("XDG_RUNTIME_DIR", self.0.join("run"));
        command
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn it_tells_the_system_and_ends_with_the_window_manager() {
    let folder = Folder::new(
        "ends",
        "[ \"$1 $2 $3 $4 $5\" = '--ready 1 --trusted 0 --config' ] && grep -q 'gap = 20' \"$6\" || exit 9; printf 'wayland-7\\n:7\\n'; exec >&-; sleep 1",
    );
    fs::create_dir_all(folder.0.join("plumora")).unwrap();
    fs::write(folder.0.join("plumora/settings.toml"), "[windows]\ngap = 20\n").unwrap();
    let ended = folder.session().output().unwrap();
    let said = String::from_utf8(ended.stderr).unwrap();
    assert!(ended.status.success(), "{said}");
    let daemon = || fs::read_to_string(folder.0.join("plumora-daemon.ended")).unwrap_or_default();
    assert!((0..200).any(|_| daemon() == "wayland-7\n" || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
    assert_eq!(
        said,
        "dbus-update-activation-environment --systemd WAYLAND_DISPLAY=wayland-7 DISPLAY=:7 XDG_CURRENT_DESKTOP=Plumora \
         XDG_SESSION_TYPE=wayland QT_QPA_PLATFORMTHEME=gtk3\n\
         systemctl --user unset-environment WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE \
         QT_QPA_PLATFORMTHEME\n"
    );
}

#[test]
fn it_works_without_systemd() {
    let folder = Folder::new("other-init", "printf 'wayland-7\\n\\n'; exec >&-; sleep 0.2");
    fs::remove_file(folder.0.join("systemctl")).unwrap();
    // Not even the one of the system, but the scripts need these.
    for tool in ["sh", "sleep", "basename", "cat"] {
        write_program(&folder.0.join(tool), &format!("exec /usr/bin/{tool} \"$@\""));
    }
    let ended = folder.session().env("PATH", &folder.0).output().unwrap();
    let said = String::from_utf8(ended.stderr).unwrap();
    assert!(ended.status.success(), "{said}");
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.starts_with("dbus-update-activation-environment"), "{said}");
}

#[test]
fn it_says_when_the_window_manager_does_not_start_or_breaks() {
    let folder = Folder::new("fails", "exit 5");
    let ended = folder.session().output().unwrap();
    assert_eq!(ended.status.code(), Some(1));
    let said = String::from_utf8(ended.stderr).unwrap();
    assert_eq!(said, "plumora-session: the window manager did not start: exit status: 5\n");

    let folder = Folder::new("breaks", "printf 'wayland-7\\n:7\\n'; exec >&-; sleep 0.1; exit 4");
    let ended = folder.session().output().unwrap();
    assert_eq!(ended.status.code(), Some(1));
    let said = String::from_utf8(ended.stderr).unwrap();
    assert!(said.contains("systemctl --user unset-environment"), "{said}");
    assert!(said.ends_with("the window manager has ended: exit status: 4\n"), "{said}");
}

#[test]
fn a_computer_without_3d_gets_the_plain_window_manager() {
    let folder = Folder::new("plain", "echo one >&2; exit 3");
    let plain = folder.0.join("luminus-plain");
    write_program(&plain, "echo one >&2; exit 3");
    let ended = folder.session().output().unwrap();
    let said = String::from_utf8(ended.stderr).unwrap();
    assert_eq!(said, "one\none\nplumora-session: the window manager did not start: exit status: 3\n");

    write_program(&plain, "[ -S /dev/stdin ] || exit 9; printf 'wayland-7\\n\\n'; exec >&-; sleep 0.2");
    let ended = folder.session().output().unwrap();
    let said = String::from_utf8(ended.stderr).unwrap();
    assert!(ended.status.success(), "{said}");
    assert!(said.starts_with("one\ndbus-update-activation-environment --systemd WAYLAND_DISPLAY=wayland-7"), "{said}");
}

#[test]
fn it_passes_on_that_it_is_to_end() {
    // A loop, because a shell hears a signal only between two programs.
    let manager =
        "trap 'echo asked >&2; exit 0' TERM; printf 'wayland-7\\n:7\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("asked", manager);
    let mut child = folder.session().spawn().unwrap();
    let mut said = BufReader::new(child.stderr.take().unwrap()).lines();
    assert!(said.next().unwrap().unwrap().starts_with("dbus-update-activation-environment"));
    rustix::process::kill_process(rustix::process::Pid::from_child(&child), rustix::process::Signal::TERM).unwrap();
    assert_eq!(said.next().unwrap().unwrap(), "asked");
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_bar_that_crashes_comes_back() {
    let manager = "printf 'wayland-7\\n\\n'; exec >&-; sleep 1.5";
    let bar = "[ -S /dev/stdin ] && echo \"bar $WAYLAND_DISPLAY $WAYLAND_SOCKET ${DISPLAY-none}\" >&2; exit 7";
    let ended = Folder::with_bar("crashes", manager, bar).session().env("DISPLAY", ":9").output().unwrap();
    let said = String::from_utf8(ended.stderr).unwrap();
    assert!(ended.status.success(), "{said}");
    assert_eq!(
        said.matches("bar wayland-7 0 none\nplumora-session: plumora-bar has ended: exit status: 7").count(),
        2,
        "{said}"
    );
}

#[test]
fn the_screens_are_locked_until_the_lock_itself_opens_them() {
    let manager = "trap 'exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("locks", manager);
    // It is killed once, then breaks, and at last somebody has shown who they are.
    let lock = "echo \"start $* $WAYLAND_SOCKET\" >> \"$0.did\"; [ -S /dev/stdin ] || exit 9; echo locked; \
                case $(wc -l < \"$0.did\") in 1) kill -9 $$;; 2) exit 4;; esac; \
                until [ -e \"$0.opens\" ]; do sleep 0.02; done";
    write_program(&folder.0.join("plumora-lock"), lock);
    let did = || fs::read_to_string(folder.0.join("plumora-lock.did")).unwrap_or_default();
    let mut child = folder.session().spawn().unwrap();
    ask(&folder, SessionAct::Lock { away: true });
    assert!((0..1000).any(|_| did().lines().count() == 3 || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
    // Whoever has ended it does not come in without a password, and nobody locks twice.
    ask(&folder, SessionAct::Lock { away: true });
    assert_eq!(did(), "start --away 0\nstart  0\nstart  0\n");
    fs::write(folder.0.join("plumora-lock.opens"), "").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    ask(&folder, SessionAct::Lock { away: false });
    assert!(did().lines().count() == 4, "it can be locked again");
    ask(&folder, SessionAct::End);
    assert!(child.wait().unwrap().success());
}

#[test]
fn nothing_is_locked_that_nobody_could_open() {
    let manager = "trap 'exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("unable", manager);
    write_program(&folder.0.join("plumora-lock"), "echo start >> \"$0.did\"; exit 4");
    let mut child = folder.session().spawn().unwrap();
    let socket = folder.0.join("run/plumora/wayland-7.session");
    assert!((0..500).any(|_| socket.exists() || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
    let refused = ask_session(&socket, SessionAct::Lock { away: false }).unwrap_err().to_string();
    assert!(refused.contains("no PAM"), "{refused}");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(fs::read_to_string(folder.0.join("plumora-lock.did")).unwrap(), "start\n");
    ask(&folder, SessionAct::End);
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_picture_is_taken_by_one_at_a_time_and_never_of_locked_screens() {
    let manager = "trap 'exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("shots", manager);
    write_program(&folder.0.join("plumora-lock"), "echo locked; until [ -e \"$0.opens\" ]; do sleep 0.02; done");
    let shot = "[ -S /dev/stdin ] && [ \"$WAYLAND_SOCKET\" = 0 ] || exit 9; case $1 in *'\"after\":7'*) ;; *) exit 8;; \
                esac; echo \"$1\" > \"$0.wanted\"; echo start >> \"$0.did\"; \
                until [ -e \"$0.goes\" ]; do sleep 0.02; done; \
                echo '{\"Ok\":{\"saved\":\"/a/b.png\"}}'; exec >&-; exec sleep 5";
    write_program(&folder.0.join("plumora-shot"), shot);
    let did = |count| {
        let did = || fs::read_to_string(folder.0.join("plumora-shot.did")).unwrap_or_default().lines().count();
        assert!((0..500).any(|_| did() == count || {
            std::thread::sleep(Duration::from_millis(10));
            false
        }));
    };
    let mut child = folder.session().spawn().unwrap();
    ask(&folder, SessionAct::Restart);
    let socket = folder.0.join("run/plumora/wayland-7.session");
    let begin = || {
        let socket = socket.clone();
        std::thread::spawn(move || {
            let done = ask_shot(&socket, ShotWanted { after: 7, ..ShotWanted::default() });
            done.map_err(|error| error.to_string())
        })
    };
    let first = begin();
    did(1);
    assert!(begin().join().unwrap().unwrap_err().contains("already"));
    // Nobody may see anything any more.
    ask(&folder, SessionAct::Lock { away: false });
    assert!(first.join().unwrap().unwrap_err().contains("has ended"));
    assert!(begin().join().unwrap().unwrap_err().contains("locked"));
    fs::write(folder.0.join("plumora-lock.opens"), "").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // Whoever has asked for it goes away.
    let mut gone = UnixStream::connect(&socket).unwrap();
    gone.write_all(line(&SessionAct::Shot(ShotWanted { after: 7, ..ShotWanted::default() })).as_bytes()).unwrap();
    did(2);
    drop(gone);
    std::thread::sleep(Duration::from_millis(200));
    // One that is done holds what was copied, and is in nobody's way.
    fs::write(folder.0.join("plumora-shot.goes"), "").unwrap();
    for _ in 0..2 {
        assert_eq!(begin().join().unwrap(), Ok(ShotDone::Saved("/a/b.png".into())));
    }
    // This test is no part of the desktop, and somebody has to say yes to what it wants at once.
    let wanted = ShotWanted { what: ShotWhat::Screen, after: 7, ..ShotWanted::default() };
    ask_shot(&socket, wanted).unwrap();
    let heard = fs::read_to_string(folder.0.join("plumora-shot.wanted")).unwrap();
    assert!(heard.contains("\"who\":\""), "{heard}");
    ask(&folder, SessionAct::End);
    assert!(child.wait().unwrap().success());
}

#[test]
fn somebody_draws_on_the_screen_beside_the_pictures_until_the_same_comes_again() {
    let manager = "trap 'exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("draws", manager);
    write_program(&folder.0.join("plumora-lock"), "echo locked; exec sleep 5");
    let shot = "case $1 in *'\"draw\"'*) echo start >> \"$0.did\"; exec sleep 50;; esac; echo '{\"Ok\":\"copied\"}'";
    write_program(&folder.0.join("plumora-shot"), shot);
    let did = |count| {
        let did = || fs::read_to_string(folder.0.join("plumora-shot.did")).unwrap_or_default().lines().count();
        assert!((0..500).any(|_| did() == count || {
            std::thread::sleep(Duration::from_millis(10));
            false
        }));
    };
    let mut child = folder.session().spawn().unwrap();
    ask(&folder, SessionAct::Restart);
    let socket = folder.0.join("run/plumora/wayland-7.session");
    let begin = || {
        let socket = socket.clone();
        let wanted = ShotWanted { what: ShotWhat::Draw, ..ShotWanted::default() };
        std::thread::spawn(move || ask_shot(&socket, wanted).map_err(|error| error.to_string()))
    };
    let first = begin();
    did(1);
    // What was drawn can be on a picture.
    assert_eq!(ask_shot(&socket, ShotWanted::default()).unwrap(), ShotDone::Copied);
    assert!(!first.is_finished());
    assert_eq!(begin().join().unwrap(), Ok(ShotDone::Left));
    assert_eq!(first.join().unwrap(), Ok(ShotDone::Left));
    // And it can begin anew, until nobody may see the screens any more.
    let second = begin();
    did(2);
    ask(&folder, SessionAct::Lock { away: false });
    assert_eq!(second.join().unwrap(), Ok(ShotDone::Left));
    assert!(begin().join().unwrap().unwrap_err().contains("locked"));
    ask(&folder, SessionAct::End);
    assert!(child.wait().unwrap().success());
}

#[test]
fn what_is_shown_to_somebody_talks_with_whoever_asked() {
    let manager = "trap 'exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("casts", manager);
    write_program(&folder.0.join("plumora-lock"), "echo locked; exec sleep 5");
    let cast = "[ -S /dev/stdin ] && [ \"$WAYLAND_SOCKET\" = 0 ] || exit 9; echo \"$1\" > \"$0.wanted\"; \
                echo '{\"began\":{\"streams\":[],\"uses\":{},\"remembers\":null}}'; \
                IFS= read -r does <&1; echo \"$does\" > \"$0.did\"; echo '\"left\"'";
    write_program(&folder.0.join("plumora-cast"), cast);
    let mut child = folder.session().spawn().unwrap();
    ask(&folder, SessionAct::Restart);
    let socket = folder.0.join("run/plumora/wayland-7.session");
    let asked = CastAsked::new(&socket, CastWanted { screens: true, ..CastWanted::default() }).unwrap();
    let mut hears = asked.hears().unwrap();
    assert_eq!(hears.hear().unwrap(), CastTold::Began(Began::default()));
    asked.does(&CastDoes::Move(1.5, -2.0)).unwrap();
    assert_eq!(hears.hear().unwrap(), CastTold::Left);
    assert!(hears.hear().is_err(), "it has ended");
    let read = |what: &str| fs::read_to_string(folder.0.join(format!("plumora-cast.{what}"))).unwrap();
    assert_eq!(read("did").trim(), line(&CastDoes::Move(1.5, -2.0)).trim());
    assert!(read("wanted").contains("\"who\":\""), "somebody has to know who wants it: {}", read("wanted"));
    ask(&folder, SessionAct::Lock { away: false });
    let locked = CastAsked::new(&socket, CastWanted::default()).unwrap().hears().unwrap().hear().unwrap();
    assert!(matches!(&locked, CastTold::Failed(why) if why.contains("locked")), "{locked:?}");
    ask(&folder, SessionAct::End);
    assert!(child.wait().unwrap().success());
}

#[test]
fn a_video_comes_instead_of_a_picture_when_somebody_wants_that() {
    let manager = "trap 'exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done";
    let folder = Folder::new("films", manager);
    write_program(&folder.0.join("plumora-shot"), "echo '{\"Ok\":{\"film\":{\"part\":[\"HDMI-A-1\",[1,2,30,40]]}}}'");
    // It ends by itself if nobody is at the other side any more.
    let cast = "echo \"$1\" > \"$0.part\"; mv \"$0.part\" \"$0.wanted\"; read -r _ <&1; echo > \"$0.ended\"";
    write_program(&folder.0.join("plumora-cast"), cast);
    let mut child = folder.session().spawn().unwrap();
    ask(&folder, SessionAct::Restart);
    let socket = folder.0.join("run/plumora/wayland-7.session");
    let what = VideoWhat::Part("HDMI-A-1".into(), [1, 2, 30, 40]);
    assert_eq!(ask_shot(&socket, ShotWanted::default()).unwrap(), ShotDone::Film(what.clone()));
    let wanted = folder.0.join("plumora-cast.wanted");
    assert!((0..500).any(|_| wanted.exists() || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
    let video = Some(VideoWanted { what, ..VideoWanted::default() });
    let wanted = fs::read_to_string(wanted).unwrap();
    assert_eq!(wanted.trim(), line(&CastWanted { video, ..CastWanted::default() }).trim(), "it needs no other yes");
    std::thread::sleep(Duration::from_millis(200));
    assert!(!folder.0.join("plumora-cast.ended").exists(), "somebody has to hold the other side");
    ask(&folder, SessionAct::End);
    assert!(child.wait().unwrap().success());
}

/// Says it as `plumora` does, as soon as there is somebody to hear it.
fn ask(folder: &Folder, act: SessionAct) {
    let socket = folder.0.join("run/plumora/wayland-7.session");
    assert!((0..500).any(|_| ask_session(&socket, act.clone()).is_ok() || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
}

#[test]
fn all_parts_start_anew_while_the_window_manager_goes_on() {
    let manager = "echo manager >> \"$0.starts\"; trap 'echo asked >&2; exit 0' TERM; printf 'wayland-7\\n\\n'; \
                   exec >&-; while :; do sleep 0.05; done";
    let counts = "echo $$ >> \"$0.starts\"; exec >&- 2>&-; exec sleep 5";
    let folder = Folder::with_bar("anew", manager, counts);
    for program in ["plumora-desk", "plumora-menu", "plumora-ask", "plumora-frames", "plumora-daemon"] {
        write_program(&folder.0.join(program), counts);
    }
    let starts = |program: &str| {
        let starts = fs::read_to_string(folder.0.join(format!("{program}.starts"))).unwrap_or_default();
        starts.lines().count()
    };
    let all = ["plumora-daemon", "plumora-frames", "plumora-desk", "plumora-bar", "plumora-menu", "plumora-ask"];
    let wait = |count: usize| {
        let is = || all.iter().all(|program| starts(program) == count);
        assert!((0..500).any(|_| is() || {
            std::thread::sleep(Duration::from_millis(10));
            false
        }));
    };
    let mut child = folder.session().spawn().unwrap();
    wait(1);
    // More often than a program that crashes may come back.
    for count in 2..9 {
        // A program that has just begun may be as good as new.
        std::thread::sleep(Duration::from_millis(50));
        ask(&folder, SessionAct::Restart);
        wait(count);
    }
    assert_eq!(starts("luminus"), 1);
    ask(&folder, SessionAct::End);
    let mut said = String::new();
    child.stderr.take().unwrap().read_to_string(&mut said).unwrap();
    assert!(child.wait().unwrap().success(), "{said}");
    assert!(said.contains("\nasked\n") && !said.contains("again and again"), "{said}");
    assert!(!folder.0.join("run/plumora/wayland-7.session").exists());
}
