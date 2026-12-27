//! What everybody may change of themselves: the password and the picture. The rights for it come through
//! `pkexec`, which asks for the password.

use crate::dialog;
use crate::run::{filter, need_root, output, who_asks, with_rights};
use crate::words::Word;
use std::io::Read;
use std::path::Path;
use undora_shared::page::{self, Page, Row, Way};
use undora_shared::people::{NUMBERS, PICTURES, read_password, set_password};

/// No picture of a face is larger than this.
const MOST: u64 = 2 << 20;

/// Who asks through `pkexec`. This cannot be the guest, whose account has no password for others.
fn own_name() -> Result<String, String> {
    need_root()?;
    let number = who_asks().filter(|number| NUMBERS.contains(number));
    let number = number.ok_or("this is only for a person who asks for it with pkexec")?;
    output("id", &["-un", &number.to_string()])
}

/// Takes the password of the one who asks from the input. Nobody else can be named, so the system
/// can allow it to everybody who knows their present one.
pub fn set_own_password() -> Result<String, String> {
    let name = own_name()?;
    set_password(&name, &read_password()?)?;
    Ok(format!("{name} has a new password"))
}

/// Takes the picture of the one who asks from the input.
pub fn set_face() -> Result<String, String> {
    let name = own_name()?;
    let mut picture = Vec::new();
    std::io::stdin().take(MOST + 1).read_to_end(&mut picture).map_err(|error| error.to_string())?;
    if picture.len() as u64 > MOST || !picture.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("this is not a small PNG picture".to_string());
    }
    std::fs::create_dir_all(PICTURES).map_err(|error| format!("{PICTURES}: {error}"))?;
    let file = Path::new(PICTURES).join(&name);
    undora_shared::files::write_whole(&file, &picture)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(format!("{name} has a new picture"))
}

/// The programs that can take a picture with a camera, and their words for it. The first pictures are left
/// out: they are dark until the camera has seen the light.
fn ways_to_take(camera: &str, file: &str) -> [(&'static str, Vec<String>); 2] {
    let words = |words: &[&str]| words.iter().map(|word| word.to_string()).collect();
    [
        (
            "ffmpeg",
            words(&[
                "-nostdin",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "video4linux2",
                "-i",
                camera,
                "-vf",
                "select=gte(n\\,25)",
                "-frames:v",
                "1",
                file,
            ]),
        ),
        (
            "fswebcam",
            words(&["--quiet", "--no-banner", "--skip", "25", "--device", camera, "--png", "1", file]),
        ),
    ]
}

/// The first camera. Some have a second file, which gives no pictures.
fn camera() -> Option<String> {
    let cameras = std::fs::read_dir("/dev").ok()?.flatten();
    let number = |name: &str| name.strip_prefix("video")?.parse::<u32>().ok();
    let first = cameras.filter_map(|file| number(file.file_name().to_str()?)).min()?;
    Some(format!("/dev/video{first}"))
}

fn is_installed(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
}

/// Takes pictures until the person likes one. `None` is somebody who has closed the window.
fn picture_of_camera(camera: &str, program: usize) -> Result<Option<Vec<u8>>, String> {
    let title = Word::MyPicture.say();
    let folder = std::env::var("XDG_RUNTIME_DIR").map_err(|error| error.to_string())?;
    let file = format!("{folder}/undora-face-{}.png", std::process::id());
    let (program, words) = ways_to_take(camera, &file)[program].clone();
    let words: Vec<&str> = ["15", program].into_iter().chain(words.iter().map(String::as_str)).collect();
    loop {
        let mut window = dialog::wait(title, Word::LookHere.say());
        let taken = output("timeout", &words);
        dialog::done(&mut window);
        let picture = taken.and_then(|_| std::fs::read(&file).map_err(|error| format!("{camera}: {error}")));
        let answer = picture.is_ok().then(|| {
            let row =
                Row { name: title.to_string(), icon: "camera".into(), file: file.clone(), ..Row::default() };
            dialog::show(&Page {
                icon: "users".to_string(),
                way: Way::One,
                rows: vec![row],
                yes: Word::Continue.say().to_string(),
                more: vec![("again".to_string(), Word::OnceMore.say().to_string())],
                ..dialog::page(title, "")
            })
        });
        let _ = std::fs::remove_file(&file);
        let button = answer.flatten().flatten().map(|answer| answer.button);
        match (picture, button.as_deref()) {
            (Err(error), _) => return Err(error),
            (_, Some("again")) => {}
            (Ok(picture), Some(_)) => return Ok(Some(picture)),
            (Ok(_), None) => return Ok(None),
        }
    }
}

/// The picture that the person wants. Only where there is a camera, and a program for it, it asks which way.
fn chosen_picture() -> Result<Option<(String, Vec<u8>)>, String> {
    let title = Word::MyPicture.say();
    let program = ways_to_take("", "").iter().position(|(program, _)| is_installed(program));
    let camera = camera().zip(program).filter(|_| page::has_desktop());
    if let Some((camera, program)) = camera {
        let door = |id: &str, icon: &str, word: Word| Row {
            id: id.to_string(),
            icon: icon.to_string(),
            name: word.say().to_string(),
            ..Row::default()
        };
        let doors =
            vec![door("file", "pictures", Word::FromFile), door("camera", "camera", Word::FromCamera)];
        match dialog::menu(title, Word::Continue.say(), doors).as_deref() {
            Some("camera") => {
                let picture = picture_of_camera(&camera, program)?;
                return Ok(picture.map(|picture| (camera, picture)));
            }
            Some(_) => {}
            None => return Ok(None),
        }
    }
    let Some(file) = dialog::picture_file(title) else { return Ok(None) };
    let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
    Ok(Some((file, bytes)))
}

/// Lets the person choose a picture, and makes it as large as the login needs it.
pub fn face_window() -> Result<String, String> {
    let Some((file, bytes)) = chosen_picture()? else { return Ok(String::new()) };
    let kind = match &bytes[..] {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpeg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return Err(format!("{file}: PNG, JPEG, WebP")),
    };
    let encoded = filter("base64", &["--wrap=0"], &bytes)?;
    let drawing = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"256\" height=\"256\"><image width=\"256\" \
         height=\"256\" preserveAspectRatio=\"xMidYMid slice\" href=\"data:image/{kind};base64,{}\"/></svg>",
        String::from_utf8_lossy(&encoded)
    );
    let picture = filter("rsvg-convert", &["--unlimited"], drawing.as_bytes())
        .map_err(|error| format!("{file}: {error}"))?;
    with_rights(&["set-own", "face"], &picture)?;
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_has_a_program_that_writes_the_file() {
        for (program, words) in ways_to_take("/dev/video0", "/run/a.png") {
            assert_eq!(words.last().map(String::as_str), Some("/run/a.png"), "{program}");
            assert!(words.iter().any(|word| word == "/dev/video0"), "{program}");
        }
        assert!(is_installed("sh") && !is_installed("no-such-program"));
    }
}
