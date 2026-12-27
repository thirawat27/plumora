//! The keys of the desktop: those of `rc.xml`, what a person has changed about them, and own ones.
//!
//! The file of the system is always there below. What is written for a person only says what is different, so
//! that nobody can end up without keys.

use super::*;
use std::fmt;

/// All keys as they are on the first day.
const USUAL: &str = include_str!("../../../../files/etc/xdg/plumora/labwc/rc.xml");
/// The file of the person.
const FILE: &str = "shortcuts";
/// Nobody has made more of them, or with a longer command.
const LARGEST: usize = 64 << 10;
const MOST: usize = 200;
const LONGEST: usize = 1000;

/// Keys that are pressed together.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Combo {
    pub ctrl: bool,
    pub logo: bool,
    pub alt: bool,
    pub shift: bool,
    /// The last one, with the name that xkb has for it, such as `a`, `Print` or `Super_L`.
    pub key: String,
}

impl Combo {
    /// Reads `C-W-o`, as the compositor writes it.
    pub fn read(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('-').collect();
        let key = clean(parts.pop()?)?;
        let mut combo = Self { key, ..Self::default() };
        for part in parts {
            *match part {
                "C" => &mut combo.ctrl,
                "W" => &mut combo.logo,
                "A" => &mut combo.alt,
                "S" => &mut combo.shift,
                _ => return None,
            } = true;
        }
        Some(combo)
    }

    /// Whether nothing is held with the last key.
    pub fn is_alone(&self) -> bool {
        !(self.ctrl || self.logo || self.alt || self.shift)
    }

    /// Whether it is one key that is else only held, such as Super.
    pub fn is_held_key(&self) -> bool {
        self.is_alone() && is_held(&self.key)
    }
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (held, sign) in [(self.ctrl, "C-"), (self.logo, "W-"), (self.alt, "A-"), (self.shift, "S-")] {
            if held {
                f.write_str(sign)?;
            }
        }
        f.write_str(&self.key)
    }
}

/// Whether a key is held while others are pressed.
pub fn is_held(key: &str) -> bool {
    ["Super_", "Control_", "Alt_", "Shift_", "Meta_", "Hyper_"].iter().any(|start| key.starts_with(start))
        || matches!(key, "ISO_Level3_Shift" | "Mode_switch" | "Multi_key")
}

/// The name of a key in one form. The compositor does not see the difference between them.
fn clean(name: &str) -> Option<String> {
    let is_name =
        (1..=40).contains(&name.len()) && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    if !is_name {
        return None;
    }
    Some(match name.strip_prefix("XF86_") {
        Some(rest) => format!("XF86{rest}"),
        None if name.len() == 1 => name.to_ascii_lowercase(),
        None if name.eq_ignore_ascii_case("space") => "space".to_string(),
        None => name.to_string(),
    })
}

/// Something that the desktop does by a key.
#[derive(Debug)]
pub struct Deed {
    /// What it is called in the file of the person. That stays the same when its keys change.
    pub name: String,
    /// What the compositor does, as it stands in `rc.xml`.
    actions: &'static str,
    /// Its keys on the first day.
    pub keys: Vec<Combo>,
}

/// Everything in `rc.xml` that has a key, in its order.
pub fn deeds() -> &'static [Deed] {
    static DEEDS: std::sync::LazyLock<Vec<Deed>> = std::sync::LazyLock::new(|| read_deeds(USUAL));
    &DEEDS
}

/// The place of the one that has this key on the first day.
pub fn deed_of(key: &str) -> Option<usize> {
    let key = Combo::read(key)?;
    deeds().iter().position(|deed| deed.keys.contains(&key))
}

fn read_deeds(text: &'static str) -> Vec<Deed> {
    let mut deeds: Vec<Deed> = Vec::new();
    for part in text.split("<keybind ").skip(1) {
        let Some((head, rest)) = part.split_once('>') else { continue };
        let Some((actions, _)) = rest.split_once("</keybind>") else { continue };
        let (Some(key), actions) = (value(head, "key").and_then(Combo::read), actions.trim()) else {
            continue;
        };
        match deeds.iter_mut().find(|deed| deed.actions == actions) {
            Some(deed) => deed.keys.push(key),
            None => deeds.push(Deed { name: name_of(actions, &key), actions, keys: vec![key] }),
        }
    }
    deeds
}

/// The command, or the action with what it is about. One that depends on something is called after its key.
fn name_of(actions: &str, key: &Combo) -> String {
    if actions.matches("<action").count() > 1 {
        return key.to_string();
    }
    if let Some(command) = value(actions, "command") {
        return command.to_string();
    }
    let values = actions.split('"').skip(1).step_by(2);
    values.collect::<Vec<_>>().join(" ")
}

fn value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.split_once(&format!("{name}=\""))?.1.split('"').next()
}

/// What an own shortcut does.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum What {
    /// Opens a program, by its identifier.
    Program(String),
    /// Runs a command with its words, without a shell.
    Command(String),
    /// Opens a page of the settings.
    Page(String),
    /// Turns a switch of the settings.
    Switch(String),
}

impl What {
    fn read(kind: &str, text: &str) -> Option<Self> {
        let is_name = |more: &str| {
            !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
        };
        Some(match kind {
            "program" if is_name("_-.+") && !text.starts_with('-') => Self::Program(text.to_string()),
            "page" if is_name("") => Self::Page(text.to_string()),
            "switch" if is_name("-") => Self::Switch(text.to_string()),
            "command" if words(text).is_some() => Self::Command(text.to_string()),
            _ => return None,
        })
    }

    fn parts(&self) -> (&'static str, &str) {
        match self {
            Self::Program(id) => ("program", id),
            Self::Command(text) => ("command", text),
            Self::Page(name) => ("page", name),
            Self::Switch(name) => ("switch", name),
        }
    }

    fn command(&self) -> String {
        match self {
            Self::Program(id) => format!("plumora start {id}"),
            Self::Command(text) => text.clone(),
            Self::Page(name) => format!("plumora settings {name}"),
            Self::Switch(name) => format!("plumora switch {name}"),
        }
    }
}

/// The words of a command, if it can be one: with quotes that end, and nothing that is no text.
pub fn words(command: &str) -> Option<Vec<String>> {
    if command.len() > LONGEST || command.chars().any(char::is_control) {
        return None;
    }
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    let mut letters = command.chars();
    while let Some(letter) = letters.next() {
        match (letter, quote) {
            ('\\', None | Some('"')) => word.get_or_insert_default().push(letters.next()?),
            (_, Some(end)) if letter == end => quote = None,
            (_, Some(_)) => word.get_or_insert_default().push(letter),
            ('"' | '\'', None) => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (_, None) if letter.is_whitespace() => words.extend(word.take()),
            (_, None) => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    (quote.is_none() && words.first().is_some_and(|word| !word.is_empty())).then_some(words)
}

/// One that the person has made.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Own {
    pub what: What,
    pub keys: Vec<Combo>,
}

/// What a key belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum User {
    /// The place in `deeds`.
    Deed(usize),
    /// The place among the own ones.
    Own(usize),
    /// The program on Super and a function key, by its place.
    Program(usize),
}

/// The keys of a person.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Shortcuts {
    /// What the person has changed: the place in `deeds`, and all its keys now.
    changed: Vec<(usize, Vec<Combo>)>,
    pub own: Vec<Own>,
}

impl Shortcuts {
    pub fn kept() -> Self {
        Self::read(&kept(FILE).unwrap_or_default())
    }

    /// Each line is one of them. What nobody understands is left out, and the rest stays.
    fn read(text: &str) -> Self {
        let mut all = Self::default();
        if text.len() > LARGEST {
            return all;
        }
        let read_keys = |text: &str| -> Vec<Combo> {
            let mut keys: Vec<Combo> = Vec::new();
            for key in text.split(' ').filter_map(Combo::read) {
                if !keys.contains(&key) && matches!(check(&key), Verdict::Good | Verdict::Used) {
                    keys.push(key);
                }
            }
            keys
        };
        for line in text.lines() {
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["set", name, keys] => {
                    if let Some(deed) = deeds().iter().position(|deed| deed.name == name) {
                        all.set(User::Deed(deed), read_keys(keys));
                    }
                }
                ["own", keys, kind, text] if all.own.len() < MOST => {
                    if let Some(what) = What::read(kind, text) {
                        all.own.push(Own { what, keys: read_keys(keys) });
                    }
                }
                _ => {}
            }
        }
        // The first one keeps a key that two of them have.
        let users: Vec<User> = all.users().collect();
        for user in users {
            let keys = all.keys(user).iter().filter(|key| all.user_of(key) == Some(user)).cloned().collect();
            all.set(user, keys);
        }
        all
    }

    fn text(&self) -> String {
        let list = |keys: &[Combo]| keys.iter().map(Combo::to_string).collect::<Vec<_>>().join(" ");
        let changed = self.changed.iter();
        let changed = changed.map(|(deed, keys)| format!("set\t{}\t{}\n", deeds()[*deed].name, list(keys)));
        let own = self.own.iter().map(|own| {
            let (kind, text) = own.what.parts();
            format!("own\t{}\t{kind}\t{text}\n", list(&own.keys))
        });
        changed.chain(own).collect()
    }

    pub fn keep(&self) {
        keep(FILE, &self.text());
    }

    /// Those that the person has made come first: they are what somebody wanted last.
    fn users(&self) -> impl Iterator<Item = User> + use<> {
        let own = (0..self.own.len()).map(User::Own);
        let (changed, usual): (Vec<_>, Vec<_>) =
            (0..deeds().len()).partition(|deed| self.changed.iter().any(|(known, _)| known == deed));
        own.chain(changed.into_iter().chain(usual).map(User::Deed))
    }

    pub fn keys(&self, user: User) -> &[Combo] {
        match user {
            User::Deed(deed) => {
                let changed = self.changed.iter().find(|(known, _)| *known == deed).map(|(_, keys)| keys);
                changed.or_else(|| Some(&deeds().get(deed)?.keys)).map_or(&[], Vec::as_slice)
            }
            User::Own(own) => self.own.get(own).map_or(&[], |own| &own.keys),
            User::Program(_) => &[],
        }
    }

    pub fn set(&mut self, user: User, keys: Vec<Combo>) {
        match user {
            User::Deed(deed) => {
                self.changed.retain(|(known, _)| *known != deed);
                if deeds().get(deed).is_some_and(|known| known.keys != keys) {
                    self.changed.push((deed, keys));
                    self.changed.sort_by_key(|(deed, _)| *deed);
                }
            }
            User::Own(own) => {
                if let Some(own) = self.own.get_mut(own) {
                    own.keys = keys;
                }
            }
            User::Program(_) => {}
        }
    }

    pub fn is_changed(&self, user: User) -> bool {
        matches!(user, User::Deed(deed) if self.changed.iter().any(|(known, _)| *known == deed))
    }

    pub fn has_changes(&self) -> bool {
        !self.changed.is_empty()
    }

    /// What a key does now.
    pub fn user_of(&self, key: &Combo) -> Option<User> {
        self.users().find(|user| self.keys(*user).contains(key))
    }

    /// Gives a key to one of them, in the place of one that it has or as another one. Whoever has had it goes
    /// without.
    pub fn give(&mut self, user: User, key: Combo, place: Option<usize>) {
        let others: Vec<User> = self.users().filter(|other| *other != user).collect();
        for before in others.into_iter().filter(|other| self.keys(*other).contains(&key)).collect::<Vec<_>>()
        {
            let rest = self.keys(before).iter().filter(|known| **known != key).cloned().collect();
            self.set(before, rest);
        }
        let mut keys = self.keys(user).to_vec();
        match place.and_then(|place| keys.get_mut(place)) {
            Some(old) => *old = key.clone(),
            None => keys.push(key.clone()),
        }
        let mut first = true;
        keys.retain(|known| *known != key || std::mem::take(&mut first));
        self.set(user, keys);
    }

    pub fn take(&mut self, user: User, place: usize) {
        let mut keys = self.keys(user).to_vec();
        if place < keys.len() {
            keys.remove(place);
            self.set(user, keys);
        }
    }

    /// The keys of the first day for one of them. Whoever has one of these keys now goes without.
    pub fn set_back(&mut self, deed: usize) {
        let Some(known) = deeds().get(deed) else { return };
        self.changed.retain(|(changed, _)| *changed != deed);
        for key in &known.keys {
            while let Some(other) = self.user_of(key).filter(|other| *other != User::Deed(deed)) {
                let rest = self.keys(other).iter().filter(|known| *known != key).cloned().collect();
                self.set(other, rest);
            }
        }
    }

    /// The same for all. Own ones stay, but not on a key that the desktop has.
    pub fn set_all_back(&mut self) {
        self.changed.clear();
        for own in &mut self.own {
            own.keys.retain(|key| !deeds().iter().any(|deed| deed.keys.contains(key)));
        }
    }

    /// What is different from the file of the system, in the form of the compositor. A key without an action
    /// takes away what it did.
    pub fn bindings(&self) -> String {
        let mut text = String::new();
        let mut write = |key: &Combo, actions: &str| {
            let late = if key.is_held_key() { " onRelease=\"yes\"" } else { "" };
            text += &match actions {
                "" => format!("    <keybind key=\"{key}\"/>\n"),
                _ => format!("    <keybind key=\"{key}\"{late}>{actions}</keybind>\n"),
            };
        };
        for (deed, _) in &self.changed {
            let free = deeds()[*deed].keys.iter().filter(|key| self.user_of(key).is_none());
            free.for_each(|key| write(key, ""));
        }
        for (deed, keys) in &self.changed {
            let deed = &deeds()[*deed];
            keys.iter().filter(|key| !deed.keys.contains(key)).for_each(|key| write(key, deed.actions));
        }
        for own in &self.own {
            // In an attribute the compositor would read a sign such as & twice.
            let command = escaped(&own.what.command());
            let actions = format!("<action name=\"Execute\"><command>{command}</command></action>");
            own.keys.iter().for_each(|key| write(key, &actions));
        }
        text
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Whether keys can become a shortcut.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Good,
    /// Programs use them too.
    Used,
    /// They type something.
    Types,
    /// The system has them for its own screens of text.
    Console,
    Refused,
}

pub fn check(key: &Combo) -> Verdict {
    let name = key.key.as_str();
    let number = name.strip_prefix('F').and_then(|number| number.parse::<u8>().ok());
    if key.ctrl
        && key.alt
        && (number.is_some_and(|number| (1..=12).contains(&number)) || name.starts_with("XF86Switch_VT"))
    {
        return Verdict::Console;
    }
    let is_super = matches!(name, "Super_L" | "Super_R");
    if (is_held(name) && !(is_super && key.is_alone()))
        || matches!(name, "Caps_Lock" | "Num_Lock" | "Scroll_Lock" | "NoSymbol" | "Escape")
        || name.starts_with("ISO_")
    {
        return Verdict::Refused;
    }
    let is_special = is_super
        || name.starts_with("XF86")
        || matches!(
            name,
            "Print" | "Sys_Req" | "Pause" | "Break" | "Menu" | "Help" | "Undo" | "Find" | "Cancel"
        );
    if key.logo || is_special {
        return Verdict::Good;
    }
    if number.is_some() {
        return if key.is_alone() { Verdict::Used } else { Verdict::Good };
    }
    match (key.ctrl, key.alt) {
        (false, false) => Verdict::Types,
        (true, true) => Verdict::Good,
        _ => Verdict::Used,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Combo {
        Combo::read(text).unwrap()
    }

    fn deed(text: &str) -> User {
        User::Deed(deed_of(text).unwrap())
    }

    #[test]
    fn all_keys_of_the_desktop_are_known() {
        let count: usize = deeds().iter().map(|deed| deed.keys.len()).sum();
        assert_eq!(count, USUAL.matches("<keybind ").count());
        for (index, one) in deeds().iter().enumerate() {
            assert!(!one.name.contains(['\t', '\n']) && !one.name.is_empty(), "{one:?}");
            assert!(deeds()[index + 1..].iter().all(|other| other.name != one.name), "{one:?}");
            for key in &one.keys {
                assert!(!matches!(check(key), Verdict::Refused | Verdict::Types | Verdict::Console), "{key}");
                assert_eq!(Combo::read(&key.to_string()).as_ref(), Some(key));
                let same = deeds().iter().filter(|deed| deed.keys.contains(key)).count();
                assert_eq!(same, 1, "{key} is there twice");
            }
        }
        assert_eq!(deeds()[deed_of("W-a").unwrap()].name, "plumora panel");
        assert_eq!(deeds()[deed_of("W-Up").unwrap()].name, "W-Up");
        assert_eq!(deeds()[deed_of("W-S-3").unwrap()].name, "SendToDesktop 3");
        assert_eq!(deed_of("XF86AudioMute"), deed_of("XF86_AudioMute"));
        assert_eq!(deed_of("W-F1"), None);
    }

    #[test]
    fn what_was_changed_is_kept() {
        let mut all = Shortcuts::default();
        assert_eq!((all.text(), all.bindings()), (String::new(), String::new()));
        all.give(deed("W-a"), key("C-A-p"), None);
        all.give(deed("W-e"), key("W-g"), Some(0));
        all.own.push(Own { what: What::Command("sh -c \"echo <a> & b\"".into()), keys: vec![key("W-y")] });
        all.own.push(Own { what: What::Program("org.a_b".into()), keys: vec![key("Print")] });
        all.give(User::Own(1), key("Print"), None);
        assert_eq!(Shortcuts::read(&all.text()), all);
        let text = all.bindings();
        for line in [
            "<keybind key=\"C-A-p\"><action name=\"Execute\" command=\"plumora panel\"/></keybind>\n",
            "<keybind key=\"W-e\"/>\n",
            "<keybind key=\"W-g\"><action name=\"Execute\" command=\"plumora program files\"/></keybind>\n",
            "<keybind key=\"W-y\"><action name=\"Execute\"><command>sh -c &quot;echo &lt;a&gt; &amp; b&quot;</command>",
            "<keybind key=\"Print\"><action name=\"Execute\"><command>plumora start org.a_b</command></action>",
        ] {
            assert!(text.contains(line), "{line} is not in {text}");
        }
        // The first key is as before, and one that somebody else has now is not taken away again.
        assert!(!text.contains("\"W-a\"") && !text.contains("\"Print\"/>"), "{text}");
        assert!(all.is_changed(deed("Print")) && all.keys(deed("Print")).is_empty());
        all.set_all_back();
        assert!(!all.has_changes() && all.own[1].keys.is_empty() && all.own[0].keys == [key("W-y")]);
    }

    #[test]
    fn a_key_belongs_to_one() {
        let mut all = Shortcuts::default();
        assert_eq!(all.user_of(&key("W-l")), Some(deed("W-l")));
        all.give(deed("W-a"), key("W-l"), Some(0));
        assert_eq!(all.user_of(&key("W-l")), Some(deed("W-a")));
        assert_eq!(all.user_of(&key("W-a")), None);
        assert!(all.keys(deed("W-l")).is_empty());
        // Twice the same is one.
        all.give(deed("W-a"), key("W-l"), None);
        assert_eq!(all.keys(deed("W-a")), [key("W-l")]);
        all.set_back(deed_of("W-l").unwrap());
        assert_eq!(all.user_of(&key("W-l")), Some(deed("W-l")));
        assert!(all.keys(deed("W-a")).is_empty());
        all.take(deed("W-i"), 0);
        all.take(deed("W-i"), 7);
        assert!(all.bindings().contains("<keybind key=\"W-i\"/>"));
        // The first key of a wide choice goes, the others stay.
        all.take(deed("W-plus"), 0);
        assert_eq!(all.keys(deed("W-plus")).len(), 2);
        all.give(deed("W-i"), key("Super_L"), None);
        assert!(all.bindings().contains("<keybind key=\"Super_L\" onRelease=\"yes\"><action name=\"Execute\" command=\"plumora settings\"/>"));
    }

    #[test]
    fn a_broken_file_takes_no_keys_away() {
        let usual = Shortcuts::default();
        for text in [
            "",
            "\0\0",
            "set",
            "set\tno such thing\tW-q",
            "own\tW-q\tprogram\t",
            "own\tW-q\tprogram\ta b",
            "own\tW-q\tprogram\t--x",
            "own\tW-q\tcommand\t\"a",
            "own\tW-q\tpage\t../a",
            "own\tW-q\tx\ty",
            "x\ty\tz\t\t\t",
        ] {
            assert_eq!(Shortcuts::read(text), usual, "{text:?}");
        }
        assert_eq!(Shortcuts::read(&"set\tplumora panel\t\n".repeat(5000)), usual);
        let odd = "set\tplumora panel\tW-\"/> W-q Q-a a C-A-F1 W-q\nown\tW-q W-j\tprogram\tfoot\n";
        let all = Shortcuts::read(odd);
        // Whoever has made one wanted its key.
        assert_eq!(
            (all.keys(deed("W-a")), all.own[0].keys.as_slice()),
            (&[][..], &[key("W-q"), key("W-j")][..])
        );
        let many = "own\tW-F9\tprogram\tfoot\n".repeat(500);
        assert_eq!(Shortcuts::read(&many).own.len(), MOST);
        assert_eq!(Shortcuts::read(&many).own.iter().filter(|own| !own.keys.is_empty()).count(), 1);
    }

    #[test]
    fn keys_that_type_are_no_shortcuts() {
        for (text, wanted) in [
            ("a", Verdict::Types),
            ("S-a", Verdict::Types),
            ("Return", Verdict::Types),
            ("S-Tab", Verdict::Types),
            ("KP_Add", Verdict::Types),
            ("C-c", Verdict::Used),
            ("A-f", Verdict::Used),
            ("F5", Verdict::Used),
            ("S-F5", Verdict::Good),
            ("C-A-c", Verdict::Good),
            ("W-c", Verdict::Good),
            ("Print", Verdict::Good),
            ("XF86AudioPlay", Verdict::Good),
            ("Super_L", Verdict::Good),
            ("Shift_L", Verdict::Refused),
            ("C-Super_L", Verdict::Refused),
            ("Caps_Lock", Verdict::Refused),
            ("W-ISO_Next_Group", Verdict::Refused),
            ("C-A-F1", Verdict::Console),
            ("C-A-S-F12", Verdict::Console),
            ("W-F1", Verdict::Good),
        ] {
            assert_eq!(check(&key(text)), wanted, "{text}");
        }
    }

    #[test]
    fn a_command_is_split_into_its_words() {
        assert_eq!(words("a 'b c' \"d \\\" e\" f\\ g").unwrap(), ["a", "b c", "d \" e", "f g"]);
        assert_eq!(words("  a   ''  ").unwrap(), ["a", ""]);
        for text in ["", "   ", "'a", "a \"b", "a\\", "a\nb", "''"] {
            assert_eq!(words(text), None, "{text:?}");
        }
        assert_eq!(words(&"a".repeat(LONGEST + 1)), None);
    }
}
