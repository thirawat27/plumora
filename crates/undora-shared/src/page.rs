//! A window that the desktop draws for a program: what it shows, and what the person has answered.
//!
//! The program `plumora page` takes the page to the desktop that runs and waits for the answer, so
//! that the window has the look of the settings. Both sides read and write the lines below.

use std::io::{Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

/// How something stands.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mark {
    #[default]
    None,
    Good,
    /// It needs somebody to look at it.
    Care,
    Bad,
}

/// What a click on a row does.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Way {
    /// Nothing: the rows tell how things are.
    #[default]
    Facts,
    /// It chooses the row for the buttons below.
    One,
    /// It answers at once.
    Doors,
    /// It ticks the row; all are ticked at first.
    Several,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    /// The name of a drawing in `assets/icons`.
    pub icon: String,
    /// With one, the head stands on a ground of its color.
    pub mark: Mark,
    pub head: String,
    pub text: String,
    pub way: Way,
    /// With names the rows that tell how things are stand in a table: what it is, now, and after.
    pub columns: [String; 3],
    pub rows: Vec<Row>,
    pub fields: Vec<Field>,
    /// The button that says yes, and the one that closes the window. An empty one is not there.
    pub yes: String,
    pub no: String,
    /// Other buttons: the word for the answer, and what stands on them.
    pub more: Vec<(String, String)>,
    /// The file of today, with which those of the rows are compared.
    pub beside: String,
    /// After so many seconds the window closes. 0 waits for ever.
    pub seconds: u32,
    /// Whether something is being done, and nobody is asked.
    pub busy: bool,
    /// Whether the Enter key may say yes.
    pub enter: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// The word for the answer.
    pub id: String,
    pub icon: String,
    pub mark: Mark,
    pub name: String,
    pub text: String,
    /// What stands at the end.
    pub value: String,
    /// In a table: what it is now, before it becomes `value`.
    pub now: String,
    /// How full it is, in percent.
    pub share: Option<u8>,
    /// Rows with the same one stand together below it.
    pub group: String,
    /// A button that answers with this row.
    pub action: String,
    /// The file of which the window shows what is in it.
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub name: String,
    pub value: String,
    pub secret: bool,
    /// If there are some, one of them is chosen, and nothing is typed.
    pub choices: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    /// `yes`, or the word of another button. A button in a row says `row`.
    pub button: String,
    pub rows: Vec<String>,
    pub fields: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Shown {
    /// Nobody can draw it, such as in a session of another desktop.
    Nowhere,
    Closed,
    Answered(Answer),
}

const MARKS: [(Mark, &str); 4] =
    [(Mark::None, ""), (Mark::Good, "good"), (Mark::Care, "care"), (Mark::Bad, "bad")];
const WAYS: [(Way, &str); 4] =
    [(Way::Facts, ""), (Way::One, "one"), (Way::Doors, "doors"), (Way::Several, "several")];

/// The first one stands for what is not known.
fn named<T: Copy>(all: &[(T, &str)], name: &str) -> T {
    all.iter().find(|(_, known)| *known == name).unwrap_or(&all[0]).0
}

fn name_of<T: PartialEq>(all: &[(T, &'static str)], wanted: &T) -> &'static str {
    all.iter().find(|(known, _)| known == wanted).map_or("", |(_, name)| name)
}

/// So much room has the text of an answer from the start: one that grows would leave copies behind.
const ROOM: usize = 1 << 16;

/// Overwrites a text that nobody needs any more, such as a password, so that it does not stay in the memory.
pub fn wipe(text: &mut String) {
    wipe_bytes(&mut std::mem::take(text).into_bytes());
}

fn wipe_bytes(bytes: &mut Vec<u8>) {
    bytes.clear();
    bytes.resize(bytes.capacity(), 0);
    // Without this the compiler may leave out what nobody reads.
    std::hint::black_box(&*bytes);
}

/// One line of words, with a tab between them. Neither sign can be in a word then.
fn line(words: &[&str]) -> String {
    let mut line = String::with_capacity(room_of(words));
    add_line(&mut line, words);
    line
}

/// The most that a line can take.
fn room_of(words: &[&str]) -> usize {
    words.iter().map(|word| word.len() * 2 + 1).sum()
}

fn add_line(text: &mut String, words: &[&str]) {
    for (index, word) in words.iter().enumerate() {
        if index > 0 {
            text.push('\t');
        }
        for sign in word.chars() {
            match sign {
                '\\' => text.push_str("\\\\"),
                '\t' => text.push_str("\\t"),
                '\n' => text.push_str("\\n"),
                sign => text.push(sign),
            }
        }
    }
    text.push('\n');
}

fn words(line: &str) -> Vec<String> {
    let word = |word: &str| {
        let (mut plain, mut signs) = (String::with_capacity(word.len()), word.chars());
        while let Some(sign) = signs.next() {
            plain.push(match sign {
                '\\' => match signs.next() {
                    Some('t') => '\t',
                    Some('n') => '\n',
                    Some(other) => other,
                    None => '\\',
                },
                other => other,
            });
        }
        plain
    };
    line.split('\t').map(word).collect()
}

/// The words after the first one, as many as are wanted.
fn rest<const N: usize>(words: &[String]) -> [String; N] {
    std::array::from_fn(|index| words.get(index + 1).cloned().unwrap_or_default())
}

impl Row {
    pub fn new(id: &str, icon: &str, name: &str) -> Self {
        Self { id: id.to_string(), icon: icon.to_string(), name: name.to_string(), ..Self::default() }
    }
}

impl Page {
    pub fn is_table(&self) -> bool {
        self.way == Way::Facts && self.columns.iter().any(|name| !name.is_empty())
    }

    pub fn to_text(&self) -> String {
        let is = |on: bool| if on { "1" } else { "" };
        let mut text = [
            line(&["title", &self.title, &self.icon]),
            line(&["head", name_of(&MARKS, &self.mark), &self.head, &self.text]),
            line(&["buttons", &self.yes, &self.no, is(self.enter)]),
            line(&["way", name_of(&WAYS, &self.way), &self.beside]),
            line(&["columns", &self.columns[0], &self.columns[1], &self.columns[2]]),
            line(&["time", &self.seconds.to_string(), is(self.busy)]),
        ]
        .concat();
        for (word, label) in &self.more {
            text += &line(&["more", word, label]);
        }
        for row in &self.rows {
            let share = row.share.map_or(String::new(), |share| share.to_string());
            let mark = name_of(&MARKS, &row.mark);
            text += &line(&[
                "row",
                &row.id,
                &row.icon,
                mark,
                &row.name,
                &row.text,
                &row.value,
                &share,
                &row.group,
                &row.action,
                &row.file,
                &row.now,
            ]);
        }
        for field in &self.fields {
            let choices = field.choices.iter().map(String::as_str);
            let first = ["field", &field.name, &field.value, is(field.secret)];
            text += &line(&first.into_iter().chain(choices).collect::<Vec<_>>());
        }
        text
    }

    pub fn from_text(text: &str) -> Self {
        let mut page = Self::default();
        for words in text.lines().map(words) {
            match words[0].as_str() {
                "title" => [page.title, page.icon] = rest(&words),
                "head" => {
                    let mark: String;
                    [mark, page.head, page.text] = rest(&words);
                    page.mark = named(&MARKS, &mark);
                }
                "buttons" => {
                    let enter: String;
                    [page.yes, page.no, enter] = rest(&words);
                    page.enter = !enter.is_empty();
                }
                "way" => {
                    let way: String;
                    [way, page.beside] = rest(&words);
                    page.way = named(&WAYS, &way);
                }
                "columns" => page.columns = rest(&words),
                "time" => {
                    let [seconds, busy] = rest(&words);
                    (page.seconds, page.busy) = (seconds.parse().unwrap_or(0), !busy.is_empty());
                }
                "more" => {
                    let [word, label] = rest(&words);
                    page.more.push((word, label));
                }
                "row" => {
                    let [id, icon, mark, name, text, value, share, group, action, file, now] = rest(&words);
                    let mark = named(&MARKS, &mark);
                    let share = share.parse().ok();
                    page.rows.push(Row {
                        id,
                        icon,
                        mark,
                        name,
                        text,
                        value,
                        now,
                        share,
                        group,
                        action,
                        file,
                    });
                }
                "field" => {
                    let [name, value, secret] = rest(&words);
                    let choices = words.into_iter().skip(4).collect();
                    page.fields.push(Field { name, value, secret: !secret.is_empty(), choices });
                }
                _ => {}
            }
        }
        page
    }

    /// Shows the page and waits for the answer.
    pub fn show(&self) -> Shown {
        Self::shown(self.begin().and_then(output))
    }

    /// The same, but the page goes away as soon as there is nothing to ask any more.
    pub fn show_while(&self, is_open: impl Fn() -> bool) -> Shown {
        let wait = |mut child: Child| {
            while child.try_wait()?.is_none() {
                if !is_open() {
                    child.kill()?;
                }
                std::thread::sleep(Duration::from_millis(300));
            }
            output(child)
        };
        Self::shown(self.begin().and_then(wait))
    }

    fn shown(output: std::io::Result<(ExitStatus, Vec<u8>)>) -> Shown {
        match output {
            Ok((status, mut text)) if status.success() => {
                let answer = Answer::from_text(&String::from_utf8_lossy(&text));
                wipe_bytes(&mut text);
                answer.map_or(Shown::Closed, Shown::Answered)
            }
            // Somebody has ended the program, so the page is gone. A desktop that knows no pages says a number.
            Ok((status, _)) if status.code().is_none() => Shown::Closed,
            Ok(_) => Shown::Nowhere,
            Err(error) => {
                eprintln!("undora: cannot run plumora: {error}");
                Shown::Nowhere
            }
        }
    }

    /// Shows the page for as long as the program runs that this gives.
    pub fn begin(&self) -> std::io::Result<Child> {
        let mut child = Command::new("plumora")
            .arg("page")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(self.to_text().as_bytes())?;
        }
        Ok(child)
    }
}

/// Waits for the program, and gives what it has printed.
fn output(mut child: Child) -> std::io::Result<(ExitStatus, Vec<u8>)> {
    let mut text = Vec::with_capacity(ROOM);
    if let Some(mut output) = child.stdout.take() {
        output.read_to_end(&mut text)?;
    }
    Ok((child.wait()?, text))
}

impl Answer {
    pub fn to_text(&self) -> String {
        let rows = self.rows.iter().map(|row| ["row", row]);
        let fields = self.fields.iter().map(|field| ["field", field]);
        let lines = std::iter::once(["button", &self.button]).chain(rows).chain(fields);
        let mut text = String::with_capacity(lines.clone().map(|line| room_of(&line)).sum());
        lines.for_each(|line| add_line(&mut text, &line));
        text
    }

    /// Forgets what was typed, which can be a password.
    pub fn wipe(&mut self) {
        self.fields.iter_mut().for_each(wipe);
    }

    /// `None` if the window was closed.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut answer = Self::default();
        for mut words in text.lines().map(words) {
            // Taken out, not copied: it can be a password.
            let word = words.get_mut(1).map(std::mem::take).unwrap_or_default();
            match words[0].as_str() {
                "button" => answer.button = word,
                "row" => answer.rows.push(word),
                "field" => answer.fields.push(word),
                _ => {}
            }
        }
        (!answer.button.is_empty()).then_some(answer)
    }
}

/// Which drawing a file has, by the end of its name.
pub fn drawing_of(name: &str) -> &'static str {
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "pdf" => "file-pdf",
        "doc" | "docx" | "odt" | "rtf" => "file-document",
        "xls" | "xlsx" | "ods" | "csv" => "file-sheet",
        "ppt" | "pptx" | "odp" => "file-slides",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "avif" | "heic" => "file-picture",
        "mp3" | "ogg" | "opus" | "flac" | "wav" | "m4a" => "file-sound",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "file-video",
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" => "file-archive",
        "deb" | "flatpakref" | "appimage" => "file-package",
        "exe" | "msi" => "file-windows",
        "ttf" | "otf" | "woff2" => "file-font",
        "html" | "htm" => "file-web",
        "rs" | "py" | "js" | "ts" | "c" | "h" | "cpp" | "sh" | "json" | "toml" | "yaml" | "yml" | "css" => {
            "file-code"
        }
        _ => "file-text",
    }
}

/// Whether the desktop runs here and knows pages: one from before an update goes on until the next login.
pub fn has_desktop() -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    *KNOWN.get_or_init(|| {
        let asked = Command::new("plumora")
            .args(["page", "?"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        asked.is_ok_and(|status| status.success())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_is_wiped_is_zeros() {
        let mut bytes = Vec::with_capacity(64);
        bytes.extend(b"a longer password");
        bytes.truncate(3);
        let place = bytes.as_ptr();
        wipe_bytes(&mut bytes);
        assert!(bytes.as_ptr() == place && bytes.len() >= 64 && bytes.iter().all(|byte| *byte == 0));
        let mut text = "password".to_string();
        wipe(&mut text);
        assert!(text.is_empty());
    }

    #[test]
    fn an_answer_arrives_as_it_was_and_leaves_no_copies() {
        let fields = ["a\tb\\n\n", "รหัส ผ่าน", ""].map(str::to_string).to_vec();
        let answer = Answer { button: "yes".to_string(), rows: vec!["1\t2".to_string()], fields };
        let text = answer.to_text();
        assert_eq!(text, "button\tyes\nrow\t1\\t2\nfield\ta\\tb\\\\n\\n\nfield\tรหัส ผ่าน\nfield\t\n");
        assert_eq!(Answer::from_text(&text), Some(answer.clone()));
        // It has all its room from the start, so that it has never moved.
        let lines = [["button", "yes"], ["row", "1\t2"], ["field", &answer.fields[0]]];
        let lines = lines.into_iter().chain([["field", &answer.fields[1]], ["field", ""]]);
        assert_eq!(text.capacity(), lines.map(|line| room_of(&line)).sum::<usize>());
        let mut answer = answer;
        answer.wipe();
        assert!(answer.fields.iter().all(String::is_empty) && answer.rows.len() == 1);
    }

    #[test]
    fn a_page_arrives_as_it_was() {
        let row = Row {
            id: "2026-12-26_10.00.00".to_string(),
            icon: "disk".to_string(),
            mark: Mark::Care,
            name: "a\tb\\n".to_string(),
            text: "two\nlines".to_string(),
            value: "1.5 GB".to_string(),
            now: "2 GB".to_string(),
            share: Some(93),
            group: "วันนี้".to_string(),
            action: "Open".to_string(),
            file: "/home/a/จดหมาย.txt".to_string(),
        };
        let page = Page {
            title: "Computer health".to_string(),
            icon: "monitor".to_string(),
            mark: Mark::Good,
            head: "Everything is fine".to_string(),
            text: "\\ \t \n".to_string(),
            way: Way::One,
            columns: ["What", "Now", "After"].map(str::to_string),
            rows: vec![row, Row::default()],
            fields: vec![
                Field { name: "Password".to_string(), secret: true, ..Default::default() },
                Field { choices: vec!["one".to_string(), "two".to_string()], ..Default::default() },
            ],
            yes: "Yes".to_string(),
            no: "No".to_string(),
            more: vec![("again".to_string(), "Check again".to_string())],
            beside: "/home/a/b".to_string(),
            seconds: 60,
            busy: true,
            enter: true,
        };
        assert_eq!(Page::from_text(&page.to_text()), page);
        assert_eq!(Page::from_text(&Page::default().to_text()), Page::default());
        // One from another version, and no page at all.
        assert_eq!(Page::from_text("new\tthing\nrow\n\ntitle\tA").title, "A");
        assert_eq!(Page::from_text(""), Page::default());
    }

    #[test]
    fn an_answer_arrives_as_it_was() {
        let answer = Answer {
            button: "yes".to_string(),
            rows: vec!["a\nb".to_string(), String::new()],
            fields: vec![" pass\tword \\".to_string(), String::new()],
        };
        assert_eq!(Answer::from_text(&answer.to_text()), Some(answer));
        assert_eq!([Answer::from_text(""), Answer::from_text("button\t\n")], [None, None]);
    }
}
