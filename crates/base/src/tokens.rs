//! Security keys that somebody plugs in, such as those of FIDO2. What they are known by lies in the home of the person,
//! as `pam_u2f` reads it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::files::write_whole;

/// In the home. The module of PAM looks there, too, as `plumora-key` tells it. The usual file of that module is another
/// one, because whoever wants a key besides the password does not want it instead of the password.
const PLACE: &str = ".local/share/plumora/keys";
/// So the description of such a device begins: what it is for is the alliance of FIDO.
const SIGN: [u8; 3] = [0x06, 0xd0, 0xf1];

fn place() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(PLACE))
}

/// Whether one is plugged in.
pub fn has_token() -> bool {
    is_in(Path::new("/sys/class/hidraw"))
}

fn is_in(folder: &Path) -> bool {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    all.into_iter().any(|it| fs::read(it.path().join("device/report_descriptor")).is_ok_and(|it| it.starts_with(&SIGN)))
}

/// What the keys that may unlock the screens are known by, one for each.
pub fn tokens() -> Vec<String> {
    place().and_then(|place| fs::read_to_string(place).ok()).map(|text| read(&text)).unwrap_or_default()
}

pub fn keep_tokens(login: &str, all: &[String]) -> io::Result<()> {
    let place = place().ok_or(io::ErrorKind::NotFound)?;
    if all.is_empty() {
        return fs::remove_file(place);
    }
    write_whole(&place, format!("{login}:{}\n", all.join(":")).as_bytes())
}

fn read(text: &str) -> Vec<String> {
    let line = text.lines().next().unwrap_or_default();
    line.split(':').skip(1).filter(|it| is_token(it)).map(String::from).collect()
}

/// A handle, a key, and its kind, with nothing that would end the line.
pub fn is_token(text: &str) -> bool {
    let is_part = |part: &str| part.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+/=_*-".contains(&byte));
    text.split(',').count() >= 3 && text.split(',').take(3).all(|part| !part.is_empty()) && text.split(',').all(is_part)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{SIGN, is_in, is_token, read};

    #[test]
    fn each_key_stands_for_itself() {
        let all = read("emma:aGk=,a2V5,es256,+presence:eW8=,bW9y,eddsa,+presence+pin\nbob:no,no,es256,\n");
        assert_eq!(all, ["aGk=,a2V5,es256,+presence", "eW8=,bW9y,eddsa,+presence+pin"]);
        assert!(read("").is_empty() && read("emma").is_empty());
        assert!(!is_token("a,b") && !is_token("a,,es256,") && !is_token("a,b\nroot,es256,"));
    }

    #[test]
    fn a_mouse_is_no_key() {
        let folder = std::env::temp_dir().join(format!("plumora-tokens-{}", std::process::id()));
        let add = |name: &str, text: &[u8]| {
            fs::create_dir_all(folder.join(name).join("device")).unwrap();
            fs::write(folder.join(name).join("device/report_descriptor"), text).unwrap();
        };
        add("hidraw0", &[0x05, 0x01, 0x09, 0x02]);
        assert!(!is_in(&folder));
        add("hidraw1", &[&SIGN[..], &[0x09, 0x01]].concat());
        assert!(is_in(&folder));
        fs::remove_dir_all(folder).unwrap();
    }
}
