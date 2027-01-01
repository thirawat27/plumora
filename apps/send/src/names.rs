//! Names of files on their way: what a browser is told, and what a phone may call the file that it sends.

use std::ffi::{OsStr, OsString};

use plumora_base::escaped;
use plumora_files::{halves, title};

/// In bytes. There has to be room for a number, and for the end of a file that is not whole yet.
const LONGEST: usize = 180;

/// The line that lets a browser keep the file under its name. The old form of it only knows plain letters.
pub fn disposition(name: &str) -> String {
    let plain = |sign: char| if sign.is_ascii_alphanumeric() || " ._-()".contains(sign) { sign } else { '_' };
    let simple: String = name.chars().map(plain).collect();
    format!("attachment; filename=\"{simple}\"; filename*=UTF-8''{}", escaped(OsStr::new(name)).replace('/', "%2F"))
}

/// A name that can go nowhere else and hides nothing.
pub fn kept(name: &str) -> OsString {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean = title(OsStr::new(last));
    let clean = clean.trim().trim_start_matches(['.', ' ']);
    if clean.is_empty() {
        return "file".into();
    }
    let (stem, end) = halves(OsStr::new(clean));
    let (stem, end) = (stem.to_string_lossy(), end.to_string_lossy());
    format!("{}{end}", &stem[..stem.floor_char_boundary(LONGEST - end.len())]).into()
}

/// For a page of the web.
pub fn in_page(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    for sign in text.chars() {
        match sign {
            '&' => all.push_str("&amp;"),
            '<' => all.push_str("&lt;"),
            '>' => all.push_str("&gt;"),
            '"' => all.push_str("&quot;"),
            '\'' => all.push_str("&#39;"),
            sign => all.push(sign),
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::{disposition, in_page, kept};

    #[test]
    fn a_browser_hears_any_name() {
        assert_eq!(disposition("a b.txt"), "attachment; filename=\"a b.txt\"; filename*=UTF-8''a%20b.txt");
        assert_eq!(
            disposition("รูป\"\r\n.png"),
            "attachment; filename=\"______.png\"; filename*=UTF-8''%E0%B8%A3%E0%B8%B9%E0%B8%9B%22%0D%0A.png"
        );
    }

    #[test]
    fn a_name_from_outside_leads_nowhere() {
        for (name, is) in [
            ("รูป 1.jpg", "รูป 1.jpg"),
            ("../../.ssh/authorized_keys", "authorized_keys"),
            (r"C:\a\b.txt", "b.txt"),
            (".bashrc", "bashrc"),
            ("...", "file"),
            ("", "file"),
            ("a/", "file"),
            ("a\0b\n.txt", "a\u{fffd}b\u{fffd}.txt"),
            ("gpj.\u{202e}exe", "gpj.\u{fffd}exe"),
        ] {
            assert_eq!(kept(name), is, "{name}");
        }
        let long = kept(&format!("{}.jpeg", "ก".repeat(300)));
        assert!(long.len() <= 180 && long.to_str().unwrap().ends_with("ก.jpeg"));
    }

    #[test]
    fn a_name_is_no_part_of_a_page() {
        assert_eq!(in_page("<b>\"&'"), "&lt;b&gt;&quot;&amp;&#39;");
    }
}
