//! `extension.json`: what an extension is called, what it shows, and what it asks for.

use super::talk::{clean, clean_name};
use serde_json::Value;
use std::path::Path;

/// The name of the file.
pub const FILE: &str = "extension.json";
/// The file has names in many languages, but nothing that is large.
const MOST: u64 = 256 << 10;
const NAME: usize = 60;
const TEXT: usize = 400;
const SETTINGS: usize = 24;
const CHOICES: usize = 40;
const ACTIONS: usize = 8;
/// Folders of the person that have a name of their own in every language.
pub const FOLDERS: [&str; 6] = ["desktop", "documents", "downloads", "music", "pictures", "videos"];

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub version: String,
    pub name: String,
    pub text: String,
    pub author: String,
    pub link: String,
    /// Who has made it, as it says itself: the author, in the same language for everybody, and the link.
    pub maker: (String, String),
    /// The name of a sign, or of a picture in its folder.
    pub icon: String,
    pub run: Vec<String>,
    pub shows: Shows,
    needs: Vec<Right>,
    /// Seconds between two updates; 0 is never.
    pub update: u32,
    pub settings: Vec<Setting>,
    pub actions: Vec<Action>,
}

/// Where it can show something.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shows {
    pub bar: bool,
    pub tile: bool,
    pub desktop: bool,
    pub search: bool,
}

/// What an extension may do beside showing something.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Right {
    Network,
    /// A folder of `FOLDERS`, or one below the home folder that begins with `~/`.
    Read(String),
    Copy,
    Programs,
    Messages,
    /// Hears what is typed into the search.
    Search,
    /// Reads the files for which it is chosen.
    Files,
    /// Wakes up again and again: after so many seconds.
    Wake(u32),
}

/// What can be done with files.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// Kinds such as `image/*`; none is all of them.
    pub kinds: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub name: String,
    pub label: String,
    pub note: String,
    pub usual: Value,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Switch,
    /// The values, and what people read.
    Choice(Vec<(String, String)>),
    /// The least, the most, the step, and what stands behind the number.
    Number(f64, f64, f64, String),
    Text(String),
}

/// Names such as `org.example.weather`: they are the names of folders too.
pub fn is_id(id: &str) -> bool {
    let is_part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part
                .chars()
                .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-')
    };
    (3..=80).contains(&id.len()) && id.contains('.') && id.split('.').all(is_part)
}

/// Names of settings and actions.
fn is_name(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'))
}

pub fn read(folder: &Path, languages: &[&str]) -> Result<Manifest, String> {
    let text = super::run::read_inside(folder, FILE, MOST).map_err(|error| format!("{FILE}: {error}"))?;
    from_text(&String::from_utf8_lossy(&text), languages)
}

pub fn from_text(text: &str, languages: &[&str]) -> Result<Manifest, String> {
    let all: Value = serde_json::from_str(text).map_err(|error| format!("{FILE}: {error}"))?;
    match all["plumora"].as_u64() {
        Some(super::VERSION) => {}
        Some(other) => return Err(format!("it was made for another Plumora (\"plumora\": {other})")),
        None => return Err("\"plumora\": 1 is missing".to_string()),
    }
    let say = |value: &Value, most: usize| in_language(value, languages, most);
    let id = all["id"].as_str().filter(|id| is_id(id)).ok_or("\"id\" has to be such as org.example.hello")?;
    let name = say(&all["name"], NAME);
    if name.is_empty() {
        return Err("\"name\" is missing".to_string());
    }
    let run: Vec<String> = texts(&all["run"]).map(str::to_string).collect();
    let is_word = |word: &String| !word.contains('\0') && word.len() <= 1000;
    if run.is_empty() || run.len() > 20 || run[0].is_empty() || !run.iter().all(is_word) {
        return Err("\"run\" has to be a list such as [\"python3\", \"hello.py\"]".to_string());
    }
    let is_shown = |place: &str| texts(&all["shows"]).any(|known| known == place);
    let shows = Shows {
        bar: is_shown("bar"),
        tile: is_shown("tile"),
        desktop: is_shown("desktop"),
        search: is_shown("search"),
    };
    let action = |one: &Value| {
        let (id, name) = (one["id"].as_str().filter(|id| is_name(id))?, say(&one["name"], NAME));
        let kinds = texts(&one["kinds"]).take(40).map(|kind| clean(kind, 100)).collect();
        let icon = clean_name(&one["icon"]);
        (!name.is_empty()).then(|| Action { id: id.to_string(), name, icon, kinds })
    };
    let actions: Vec<Action> = list(&all["files"]).filter_map(action).take(ACTIONS).collect();
    let wanted = &all["needs"];
    let mut needs = Vec::new();
    for folder in texts(&wanted["read"]).take(10) {
        if !is_folder(folder) {
            return Err(format!(
                "\"read\" cannot be {folder:?}: it is one of {} or ~/Some folder",
                FOLDERS.join(", ")
            ));
        }
        needs.push(Right::Read(folder.to_string()));
    }
    let simple = [
        ("network", Right::Network),
        ("clipboard", Right::Copy),
        ("programs", Right::Programs),
        ("messages", Right::Messages),
    ];
    needs.extend(simple.into_iter().filter(|(name, _)| wanted[name] == true).map(|(_, right)| right));
    let update = all["update"].as_u64().map_or(0, |seconds| seconds.min(86_400) as u32);
    let link = all["link"].as_str().filter(|link| super::talk::is_address(link)).unwrap_or_default();
    let settings = list(&all["settings"]).take(SETTINGS).map(|one| setting(one, languages));
    Ok(Manifest {
        id: id.to_string(),
        version: clean(all["version"].as_str().unwrap_or_default(), 30),
        name,
        text: say(&all["text"], TEXT),
        author: say(&all["author"], NAME),
        link: link.to_string(),
        maker: (in_language(&all["author"], &["en"], NAME), link.to_string()),
        icon: clean_name(&all["icon"]),
        run,
        shows,
        needs,
        update,
        settings: settings.collect::<Result<_, _>>()?,
        actions,
    })
}

fn setting(one: &Value, languages: &[&str]) -> Result<Setting, String> {
    let name = one["name"].as_str().filter(|name| is_name(name));
    let name = name.ok_or("a setting needs a \"name\" of letters and numbers")?.to_string();
    let say = |value: &Value| in_language(value, languages, NAME * 2);
    let number = |key: &str| one[key].as_f64().filter(|number| number.is_finite());
    let kind = match one["type"].as_str() {
        Some("switch") => Kind::Switch,
        Some("text") => Kind::Text(say(&one["hint"])),
        Some("number") => {
            let (least, most) = (number("least").unwrap_or(0.0), number("most").unwrap_or(100.0));
            if least >= most {
                return Err(format!("the setting {name}: \"least\" has to be less than \"most\""));
            }
            let step = number("step").filter(|step| *step > 0.0).unwrap_or(1.0);
            Kind::Number(least, most, step, clean(one["unit"].as_str().unwrap_or_default(), 12))
        }
        Some("choice") => {
            let choice = |one: &Value| {
                let value = one["value"].as_str().map(|value| clean(value, 100))?;
                let label = say(&one["label"]);
                Some((value.clone(), if label.is_empty() { value } else { label }))
            };
            let choices: Vec<_> = list(&one["choices"]).filter_map(choice).take(CHOICES).collect();
            if choices.is_empty() {
                return Err(format!("the setting {name} has no \"choices\""));
            }
            Kind::Choice(choices)
        }
        // Without it nobody could change something that a later version of Plumora knows.
        _ => return Err(format!("the setting {name}: \"type\" is switch, choice, number or text")),
    };
    let label = say(&one["label"]);
    let label = if label.is_empty() { name.clone() } else { label };
    let mut setting = Setting { name, label, note: say(&one["note"]), usual: Value::Null, kind };
    let first = match &setting.kind {
        Kind::Switch => Value::from(false),
        Kind::Text(_) => Value::from(""),
        Kind::Number(least, ..) => Value::from(*least),
        Kind::Choice(choices) => Value::from(choices[0].0.clone()),
    };
    setting.usual = setting.fitting(&one["usual"]).unwrap_or(first);
    Ok(setting)
}

impl Setting {
    /// The value as this setting can have it, if it can.
    pub fn fitting(&self, value: &Value) -> Option<Value> {
        match &self.kind {
            Kind::Switch => value.as_bool().map(Value::from),
            Kind::Text(_) => value.as_str().map(|text| Value::from(clean(text, 200))),
            Kind::Number(least, most, step, _) => {
                let number = value.as_f64().filter(|number| number.is_finite())?;
                let number = least + ((number.clamp(*least, *most) - least) / step).round() * step;
                Some(Value::from(number.min(*most)))
            }
            Kind::Choice(choices) => {
                let value = value.as_str()?;
                choices.iter().any(|(known, _)| known == value).then(|| Value::from(value))
            }
        }
    }
}

impl Manifest {
    /// Everything that the person has to know before it is turned on.
    pub fn rights(&self) -> Vec<Right> {
        let mut rights = self.needs.clone();
        if self.shows.search {
            rights.push(Right::Search);
        }
        if !self.actions.is_empty() {
            rights.push(Right::Files);
        }
        // Once in a minute the bar wakes up anyway.
        if (1..60).contains(&self.update) {
            rights.push(Right::Wake(self.update));
        }
        rights
    }

    pub fn needs(&self, right: &Right) -> bool {
        self.needs.contains(right)
    }
}

impl Right {
    pub fn text(&self) -> String {
        match self {
            Self::Network => "network".to_string(),
            Self::Read(folder) => format!("read:{folder}"),
            Self::Copy => "clipboard".to_string(),
            Self::Programs => "programs".to_string(),
            Self::Messages => "messages".to_string(),
            Self::Search => "search".to_string(),
            Self::Files => "files".to_string(),
            Self::Wake(seconds) => format!("wake:{seconds}"),
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "network" => Self::Network,
            "clipboard" => Self::Copy,
            "programs" => Self::Programs,
            "messages" => Self::Messages,
            "search" => Self::Search,
            "files" => Self::Files,
            _ => match text.split_once(':')? {
                ("read", folder) if is_folder(folder) => Self::Read(folder.to_string()),
                ("wake", seconds) => Self::Wake(seconds.parse().ok()?),
                _ => return None,
            },
        })
    }

    /// Whether this is among what was allowed. Waking up less often than that needs no new question.
    pub fn is_allowed(&self, allowed: &[Self]) -> bool {
        allowed.iter().any(|known| match (known, self) {
            (Self::Wake(known), Self::Wake(wanted)) => wanted >= known,
            _ => known == self,
        })
    }
}

/// Only what `undora contain` would open too, no way back to the home folder, and no letters that hide the others.
fn is_folder(name: &str) -> bool {
    let below = |rest: &str| {
        let is_part = |part: &str| !part.is_empty() && !part.starts_with('.');
        rest.len() <= 200 && clean(rest, 200) == rest && rest.split('/').all(is_part)
    };
    FOLDERS.contains(&name) || name.strip_prefix("~/").is_some_and(below)
}

/// A text, or one for each language: `{"en": "Hello", "th": "สวัสดี"}`.
fn in_language(value: &Value, languages: &[&str], most: usize) -> String {
    let text = value.as_str().or_else(|| {
        let known = languages.iter().chain(&["en"]).find_map(|language| value.get(language)?.as_str());
        known.or_else(|| value.as_object()?.values().find_map(Value::as_str))
    });
    clean(text.unwrap_or_default(), most)
}

pub(super) fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn texts(value: &Value) -> impl Iterator<Item = &str> {
    list(value).filter_map(Value::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &str = r#"{
        "plumora": 1, "id": "org.example.hello", "version": "1.2", "later": {"unknown": true},
        "name": {"en": "Hello", "th": "สวัสดี"}, "text": "Says hello", "author": "Mali",
        "link": "https://example.org", "icon": "smile", "run": ["python3", "hello.py"],
        "shows": ["bar", "search", "moon"], "needs": {"network": true, "read": ["pictures", "~/My notes"], "x": 1},
        "update": 30,
        "settings": [
            {"name": "who", "type": "text", "label": {"en": "Name"}, "usual": "you"},
            {"name": "often", "type": "number", "least": 5, "most": 60, "step": 5, "usual": 1000, "unit": "min"},
            {"name": "way", "type": "choice", "choices": [{"value": "a", "label": "A"}, {"value": "b"}]}
        ],
        "files": [{"id": "count", "name": "Count", "kinds": ["text/*"]}, {"id": "../x", "name": "No"}]
    }"#;

    #[test]
    fn a_file_is_read_in_the_language_of_the_person() {
        let hello = from_text(HELLO, &["th_TH", "th"]).unwrap();
        assert_eq!((hello.name.as_str(), hello.version.as_str(), hello.update), ("สวัสดี", "1.2", 30));
        assert!(hello.shows.bar && hello.shows.search && !hello.shows.desktop);
        assert_eq!(from_text(HELLO, &["de_DE", "de"]).unwrap().name, "Hello");
        let read = |folder: &str| Right::Read(folder.to_string());
        let rights = [
            read("pictures"),
            read("~/My notes"),
            Right::Network,
            Right::Search,
            Right::Files,
            Right::Wake(30),
        ];
        assert_eq!(hello.rights(), rights);
        assert_eq!(hello.actions.len(), 1);
        let usual: Vec<&Value> = hello.settings.iter().map(|setting| &setting.usual).collect();
        assert_eq!(usual, [&Value::from("you"), &Value::from(60.0), &Value::from("a")]);
        for right in rights {
            assert_eq!(Right::from_text(&right.text()), Some(right));
        }
    }

    #[test]
    fn a_wrong_file_says_what_is_wrong() {
        let wrong = |from: &str, to: &str| from_text(&HELLO.replace(from, to), &["en"]).unwrap_err();
        assert!(wrong("\"plumora\": 1,", "").contains("missing"));
        assert!(wrong("\"plumora\": 1,", "\"plumora\": 7,").contains("another Plumora"));
        assert!(wrong("org.example.hello", "../../etc").contains("id"));
        assert!(wrong("[\"python3\", \"hello.py\"]", "\"python3 hello.py\"").contains("run"));
        assert!(wrong("\"text\", \"label\"", "\"color\", \"label\"").contains("who"));
        for folder in ["/etc", "~/.ssh", "~/../other", "~/", "~/a//b", "everything", "~/a/.git"] {
            assert!(wrong("~/My notes", folder).contains("read"), "{folder}");
        }
        assert!(from_text("[1,2", &[]).is_err() && from_text("7", &[]).is_err());
    }

    #[test]
    fn a_name_is_never_a_path() {
        assert!(is_id("org.example.hello-2"));
        for id in ["", "hello", "..", "a..b", "a/b.c", "A.b", ".a", "a.", "-a.b", "a.b c", &"a.".repeat(60)] {
            assert!(!is_id(id), "{id}");
        }
    }

    #[test]
    fn a_folder_is_called_like_it_is_shown() {
        assert!(is_folder("~/Music/Old ones") && is_folder("~/เพลง/เก่า") && is_folder("~/موسيقى"));
        for name in
            ["~/a\u{202e}cisuM", "~/a\u{2066}b", "~/a\u{2028}b", "~/a\nb", "~/Music ", "~/../x", "~/.ssh"]
        {
            assert!(!is_folder(name), "{name:?}");
        }
    }

    #[test]
    fn a_setting_takes_only_what_fits() {
        let hello = from_text(HELLO, &["en"]).unwrap();
        let [who, often, way] = &hello.settings[..] else { panic!() };
        assert_eq!(who.fitting(&Value::from("a\nb\u{202e}")), Some(Value::from("a b")));
        assert_eq!(who.fitting(&Value::from(3)), None);
        assert_eq!(often.fitting(&Value::from(12.4)), Some(Value::from(10.0)));
        assert_eq!(often.fitting(&Value::from(-9)), Some(Value::from(5.0)));
        assert_eq!((way.fitting(&Value::from("b")).is_some(), way.fitting(&Value::from("c"))), (true, None));
    }

    #[test]
    fn waking_up_less_often_needs_no_question() {
        let allowed = [Right::Wake(10)];
        assert!(Right::Wake(30).is_allowed(&allowed) && !Right::Wake(1).is_allowed(&allowed));
        assert!(!Right::Network.is_allowed(&allowed));
    }
}
