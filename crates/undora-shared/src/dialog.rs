//! Windows and messages of the tools. The desktop draws them, see `page`. Where it does not run, or is still
//! the one from before an update, Zenity does.

use crate::page::{self, Answer, Field, Mark, Page, Row, Shown, Way};
use crate::run;
use crate::words::{Texts, Word, say, without_place};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;

/// The pictures of windows and messages, by what is in the title or in the text.
pub type Pictures = &'static [(&'static str, &'static [Texts])];

const PICTURES: Pictures = &[
    ("phone", &[Word::Send.all()]),
    ("password", &[Word::NotTheSame.all()]),
    (
        "note",
        &[
            Word::TextCopied.all(),
            Word::ColorCopied.all(),
            Word::NoText.all(),
            Word::SelectFirst.all(),
            Word::NothingCopied.all(),
        ],
    ),
];
/// Those of the program that uses these windows.
static MORE: OnceLock<Pictures> = OnceLock::new();

/// All pictures that there are: `assets/notices`.
pub const NOTICES: [&str; 37] = [
    "backup",
    "battery-low",
    "bluetooth",
    "calendar",
    "camera",
    "diary",
    "error",
    "from-windows",
    "guest",
    "info",
    "install",
    "language",
    "mail",
    "media",
    "message",
    "monitor",
    "move",
    "network",
    "network-off",
    "note",
    "password",
    "phone",
    "printer",
    "program",
    "recent",
    "security",
    "sound",
    "store",
    "success",
    "timer",
    "tools",
    "trash",
    "try",
    "update",
    "usb",
    "users",
    "warning",
];

/// Adds the pictures for the words of the program itself. It does this once, before its first window.
pub fn add_pictures(pictures: Pictures) {
    let _ = MORE.set(pictures);
}
/// The layout of Zenity with the picture above the text, which the package `undora` makes.
const LAYOUT: (&str, &str) = ("G_RESOURCE_OVERLAYS", "/org/gnome/Zenity=/usr/share/plumora/zenity");

/// The drawing in `assets/icons` for one in `assets/notices`.
fn drawing(notice: &str) -> &str {
    match notice {
        "info" => "message",
        "network-off" => "network",
        same => same,
    }
}

/// A page of the desktop with the picture of its subject and a button that closes it.
pub fn page(title: &str, text: &str) -> Page {
    Page {
        title: title.to_string(),
        icon: drawing(subject(title, text).unwrap_or("tools")).to_string(),
        text: text.to_string(),
        no: Word::Close.say().to_string(),
        enter: true,
        ..Page::default()
    }
}

/// Shows a page. `Some(None)` is one that was closed, and without a desktop there is `None`: then it is
/// Zenity's turn.
pub fn show(page: &Page) -> Option<Option<Answer>> {
    match page.show() {
        Shown::Nowhere => None,
        Shown::Closed => Some(None),
        Shown::Answered(answer) => Some(Some(answer)),
    }
}

/// Asks for a decision; everything but the button counts as no.
pub fn ask(title: &str, text: &str, yes: &str, no: &str) -> bool {
    let page = Page { yes: yes.to_string(), no: no.to_string(), ..page(title, text) };
    if let Some(answer) = show(&page) {
        return answer.is_some();
    }
    question(&picture(title, text), 0, title, text, yes, no)
}

/// Asks whether what a page shows may be done. `plain` is the same where no page can be shown.
pub fn decide(page: Page, plain: &str) -> bool {
    if let Some(answer) = show(&page) {
        return answer.is_some();
    }
    question(&picture(&page.title, plain), 0, &page.title, plain, &page.yes, &page.no)
}

/// The question of an AI, with the words for yes and no. After some seconds it counts as no, and 0 wait for
/// ever. It also ends when the question `is_open` no more, because somebody has answered it elsewhere. `plain`
/// is the same where no page can be shown.
pub fn ask_for_ai(
    seconds: u32,
    page: Page,
    plain: &str,
    [yes, no]: [String; 2],
    is_open: impl Fn() -> bool,
) -> bool {
    // Somebody who types meanwhile must not say yes with the Enter key.
    let page = Page { icon: "ai".to_string(), yes, no, seconds, enter: false, ..page };
    match page.show_while(is_open) {
        Shown::Nowhere => {}
        Shown::Closed => return false,
        Shown::Answered(_) => return true,
    }
    question("--icon=undora-ai", seconds, &page.title, plain, &page.yes, &page.no)
}

/// Asks whether what the rows show may be done: what it is, how it is now, and how it is after that.
pub fn compare(page: Page) -> bool {
    // Much can follow from it, and somebody may still be typing or only looking: it needs the button.
    let page = Page { way: Way::Facts, enter: false, ..page };
    if let Some(answer) = show(&page) {
        return answer.is_some();
    }
    // With `--multiple` no row is marked at first, as if only that one were meant.
    let mut words = ["--list", "--imagelist", "--multiple", "--print-column=2"].map(str::to_string).to_vec();
    let height = (220 + 48 * page.rows.len()).clamp(300, 560);
    words.extend(["--width=800".to_string(), format!("--height={height}")]);
    words.push(format!("--text={}", no_markup(&page.text)));
    words.extend([format!("--ok-label={}", page.yes), format!("--cancel-label={}", page.no)]);
    words.push("--column=".to_string());
    words.extend(page.columns.iter().map(|name| format!("--column={name}")));
    let cells = page
        .rows
        .iter()
        .flat_map(|row| [file_of(&row.icon), row.name.clone(), row.now.clone(), row.value.clone()]);
    words.extend(after_all_options(cells));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // For Zenity a double click on a row is a yes. Somebody who only looks at the table must not start it.
    zenity(&page.title, &words).is_some_and(|row| {
        let icon = picture(&page.title, &page.text);
        row.is_empty() || question(&icon, 0, &page.title, &page.text, &page.yes, &page.no)
    })
}

/// 0 seconds wait for ever.
fn question(picture: &str, seconds: u32, title: &str, text: &str, yes: &str, no: &str) -> bool {
    let end = format!("--timeout={seconds}");
    let labels = [format!("--ok-label={yes}"), format!("--cancel-label={no}")];
    let text = [format!("--text={text}"), room(text)];
    let mut words = vec!["--question", picture, "--no-markup", &text[0], &text[1], &labels[0], &labels[1]];
    if seconds > 0 {
        words.push(&end);
    }
    zenity(title, &words).is_some()
}

pub fn tell(title: &str, text: &str) {
    if show(&page(title, text)).is_some() {
        return;
    }
    let label = format!("--ok-label={}", Word::Close.say());
    let picture = picture(title, text);
    zenity(title, &["--info", &picture, "--no-markup", &format!("--text={text}"), &room(text), &label]);
}

/// What helps, for the errors that people meet most often.
fn help(error: &str) -> Option<Word> {
    const CAUSES: [(Word, &[&str]); 4] = [
        (
            Word::NoInternet,
            &[
                "Temporary failure resolving",
                "Temporary failure in name resolution",
                "Could not resolve",
                "Network is unreachable",
                "Could not connect",
                "Unable to connect",
            ],
        ),
        (Word::DiskIsFull, &["No space left on device", "enough free space", "Disk quota exceeded"]),
        (
            Word::IsBusy,
            &["Could not get lock", "Unable to acquire the dpkg", "Unable to lock", "is locked by"],
        ),
        (Word::DiskIsGone, &["Input/output error", "No such device", "Transport endpoint is not connected"]),
    ];
    // Programs written in Go say the same in small letters.
    let error = error.to_lowercase();
    let is_it = |signs: &[&str]| signs.iter().any(|sign| error.contains(&sign.to_lowercase()));
    CAUSES.iter().find(|(_, signs)| is_it(signs)).map(|(word, _)| *word)
}

/// Whether an error is already a sentence for people, and not the words of a command.
fn is_sentence(error: &str) -> bool {
    let first = error.chars().next().unwrap_or_default();
    let start: String = error.chars().take(14).collect();
    !first.is_ascii()
        || first.is_uppercase() && !start.contains([':', '(']) && error.trim().lines().count() == 1
}

/// Says that something did not work, what helps if that is known, and what the system says about it.
pub fn fail(title: &str, error: &str) {
    let (help, head) = (help(error).map(Word::say), without_place(&Word::Failed.with("")));
    let text = help.unwrap_or(if is_sentence(error) { error } else { "" });
    let mut shown = Page { icon: "error".to_string(), head, ..page(title, text) };
    if text != error {
        shown.mark = Mark::Bad;
        let name = Word::SystemSays.say();
        shown.rows = vec![Row { text: error.trim().to_string(), ..Row::new("", "logs", name) }];
    }
    if show(&shown).is_some() {
        return;
    }
    let text = help.map_or(String::new(), |help| format!("{help}\n\n")) + error;
    let (text, label) = (Word::Failed.with(&text), format!("--ok-label={}", Word::Close.say()));
    let picture = "--icon=undora-error";
    zenity(title, &["--info", picture, "--no-markup", &format!("--text={text}"), &room(&text), &label]);
}

pub fn picture(title: &str, text: &str) -> String {
    format!("--icon=undora-{}", subject(title, text).unwrap_or("tools"))
}

/// The text says more than the title, so it comes first.
fn subject(title: &str, text: &str) -> Option<&'static str> {
    let all = || PICTURES.iter().chain(MORE.get().copied().unwrap_or_default());
    let of = |wanted: &str| all().find(|(_, texts)| texts.iter().any(|text| say(*text) == wanted));
    of(text).or_else(|| of(title)).map(|(name, _)| *name)
}

/// A window is as wide as a short text; a long one gets the width at which it is easy to read.
fn room(text: &str) -> String {
    let long = text.lines().any(|line| width(line) > 26);
    format!("--width={}", if long { 330 } else { 200 })
}

/// Shows rows of which one is chosen. Zenity has no place for `more`, so its answer is always a yes.
pub fn choose(page: Page) -> Option<Answer> {
    let page = Page { way: Way::One, ..page };
    if let Some(answer) = show(&page) {
        return answer.filter(|answer| answer.rows.iter().any(|id| !id.is_empty()));
    }
    let mut words =
        ["--list", "--hide-header", "--hide-column=1", "--print-column=1"].map(str::to_string).to_vec();
    words.extend(["--width=620", "--height=440"].map(str::to_string));
    if !page.text.is_empty() {
        words.push(format!("--text={}", no_markup(&page.text)));
    }
    words.push(format!("--ok-label={}", page.yes));
    words.push(format!("--cancel-label={}", page.no));
    words.extend([(); 4].map(|()| "--column=".to_string()));
    words.extend(after_all_options(page.rows.iter().flat_map(cells)));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let id = zenity(&page.title, &words).filter(|id| !id.is_empty())?;
    Some(Answer { button: "yes".to_string(), rows: vec![id], ..Answer::default() })
}

/// A row for the table of Zenity: the word for the answer, the name with the heading above it, and the rest.
fn cells(row: &Row) -> [String; 4] {
    let name = format!("{} {}", row.group, row.name).trim().to_string();
    [row.id.clone(), name, row.text.clone(), row.value.clone()]
}

fn first_row(answer: Option<Answer>) -> Option<String> {
    answer?.rows.into_iter().next().filter(|id| !id.is_empty())
}

fn secret(name: Word) -> Field {
    Field { name: name.say().to_string(), secret: true, ..Field::default() }
}

/// Shows what can be opened, with a picture, and with the state of it as the value.
pub fn menu(title: &str, yes: &str, doors: Vec<Row>) -> Option<String> {
    // One click opens what stands there.
    let doors = Page { way: Way::Doors, rows: doors, no: String::new(), ..page(title, "") };
    if let Some(answer) = show(&doors) {
        return first_row(answer);
    }
    let mut words = ["--list", "--imagelist", "--hide-header", "--hide-column=2", "--print-column=2"]
        .map(str::to_string)
        .to_vec();
    words.extend(["--width=620", "--height=680"].map(str::to_string));
    words.push(format!("--ok-label={yes}"));
    words.push(format!("--cancel-label={}", Word::Close.say()));
    words.extend([(); 4].map(|()| "--column=".to_string()));
    let cells = doors.rows.into_iter().flat_map(|row| [file_of(&row.icon), row.id, row.name, row.value]);
    words.extend(after_all_options(cells));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    zenity(title, &words).filter(|answer| !answer.is_empty())
}

/// The file with a drawing.
fn file_of(icon: &str) -> String {
    format!("/usr/share/plumora/icons/{icon}.svg")
}

/// The cells of a table. A name that begins with a hyphen would be an option before the `--`.
fn after_all_options(cells: impl Iterator<Item = String>) -> impl Iterator<Item = String> {
    std::iter::once("--".to_string()).chain(cells)
}

/// Asks for a line of text with a name. `before` is what was typed the last time, and `wrong` says why that
/// was not taken.
pub fn entry(title: &str, text: &str, name: &str, before: &str, wrong: &str) -> Option<String> {
    let field = Field { name: name.to_string(), value: before.to_string(), ..Field::default() };
    let page = Page { fields: vec![field], yes: Word::Continue.say().to_string(), ..page(title, text) };
    if let Some(answer) = show(&with_reason(page, wrong)) {
        return answer.and_then(|answer| answer.fields.into_iter().next());
    }
    let text = format!("--text={}", fold(&reason_above(&format!("{text}\n\n{name}"), wrong)));
    zenity(title, &["--entry", &text, &format!("--entry-text={before}"), "--width=440"])
}

pub fn folder(title: &str) -> Option<String> {
    zenity(title, &["--file-selection", "--directory"])
}

/// A window that says that something takes a while; `Child::kill` closes it.
pub fn wait(title: &str, text: &str) -> Option<Child> {
    if page::has_desktop() {
        let busy = Page { busy: true, no: String::new(), enter: false, ..page(title, text) };
        return busy.begin().ok();
    }
    Command::new("zenity")
        .args(["--progress", "--pulsate", "--no-cancel", "--width=440"])
        .args([format!("--title={title}"), format!("--text={}", no_markup(text))])
        // Zenity ends when its input ends.
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Runs `undora` with the rights of an administrator, and shows this window meanwhile. It comes only
/// after the password was given: one that opens beside that question would take the keyboard from it.
pub fn wait_for_admin(title: &str, text: &str, words: &[&str]) -> Result<Option<()>, String> {
    let mut window = None;
    let result = run::with_rights_then(words, b"", || window = wait(title, text));
    done(&mut window);
    result
}

/// Closes the window of `wait`.
pub fn done(window: &mut Option<Child>) {
    if let Some(window) = window {
        let _ = window.kill();
        let _ = window.wait();
    }
}

/// Like `choose`, but several rows can be ticked, and all are at first.
pub fn check(title: &str, text: &str, yes: &str, rows: Vec<Row>) -> Option<Vec<String>> {
    let several = Page {
        way: Way::Several,
        rows,
        yes: yes.to_string(),
        no: Word::NotNow.say().to_string(),
        ..page(title, text)
    };
    if let Some(answer) = show(&several) {
        return answer.map(|answer| answer.rows);
    }
    let mut words: Vec<String> =
        ["--list", "--checklist", "--hide-header", "--hide-column=2", "--print-column=2", "--separator=\n"]
            .map(str::to_string)
            .to_vec();
    words.extend(["--width=620", "--height=440", "--column="].map(str::to_string));
    words.extend([format!("--text={}", no_markup(text)), format!("--ok-label={yes}")]);
    words.push(format!("--cancel-label={}", Word::NotNow.say()));
    words.extend([(); 4].map(|()| "--column=".to_string()));
    let cells = several.rows.iter().flat_map(|row| [&["TRUE".to_string()], &cells(row)[..]].concat());
    words.extend(after_all_options(cells));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let answer = zenity(title, &words)?;
    Some(answer.lines().map(str::to_string).collect())
}

/// Asks for a password. `wrong` says why the last one was not taken.
pub fn password(title: &str, text: &str, wrong: &str) -> Option<String> {
    passwords(title, text, false, wrong).map(|[password, _]| password)
}

/// Asks for a new password twice, until both are the same.
pub fn new_password(title: &str, text: &str, may_be_empty: bool) -> Option<String> {
    let mut wrong = "";
    loop {
        let [first, again] = passwords(title, text, true, wrong)?;
        match why_not(&first, &again).filter(|_| !may_be_empty || first != again) {
            Some(why) => wrong = why.say(),
            None => return Some(first),
        }
    }
}

/// Why a new password cannot be taken.
pub fn why_not(first: &str, again: &str) -> Option<Word> {
    match (first, again) {
        ("", "") => Some(Word::ChoosePassword),
        _ => (first != again).then_some(Word::NotTheSame),
    }
}

/// A form that comes back says why, above what was typed.
fn with_reason(page: Page, wrong: &str) -> Page {
    let mark = if wrong.is_empty() { Mark::None } else { Mark::Care };
    Page { mark, head: wrong.to_string(), ..page }
}

/// The same for Zenity, which has only the text.
fn reason_above(text: &str, wrong: &str) -> String {
    [wrong, text].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n")
}

fn passwords(title: &str, text: &str, twice: bool, wrong: &str) -> Option<[String; 2]> {
    let names = [Word::Password, Word::PasswordAgain];
    let fields = names.iter().take(1 + usize::from(twice)).map(|word| secret(*word)).collect();
    let icon = "password".to_string();
    let page = Page { icon, fields, yes: Word::Continue.say().to_string(), ..page(title, text) };
    let mut answers = match show(&with_reason(page, wrong)) {
        Some(answer) => answer?.fields.into_iter(),
        None => ask_zenity(title, &reason_above(text, wrong), twice)?.into_iter(),
    };
    Some(std::array::from_fn(|_| answers.next().unwrap_or_default()))
}

fn ask_zenity(title: &str, text: &str, twice: bool) -> Option<Vec<String>> {
    let mut words = vec!["--forms".to_string(), "--width=440".to_string(), "--separator=\n".to_string()];
    words.extend([
        format!("--text={}", no_markup(&fold(text))),
        format!("--add-password={}", Word::Password.say()),
    ]);
    if twice {
        words.push(format!("--add-password={}", Word::PasswordAgain.say()));
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    Some(zenity(title, &words)?.split('\n').map(str::to_string).collect())
}

/// Asks for a new person: two names, the password twice, and what they may do, with a word before it.
/// `before` is what was typed the last time, and `wrong` says why that was not taken.
pub fn person(
    title: &str,
    entries: &[&str; 2],
    may: &str,
    rights: &[&str; 2],
    before: &[String; 5],
    wrong: &str,
) -> Option<[String; 5]> {
    let mut fields: Vec<Field> =
        entries.iter().map(|name| Field { name: name.to_string(), ..Field::default() }).collect();
    fields.extend([secret(Word::Password), secret(Word::PasswordAgain)]);
    let choices = rights.map(str::to_string).to_vec();
    fields.push(Field { name: may.to_string(), value: choices[0].clone(), choices, secret: false });
    for (field, typed) in fields.iter_mut().zip(before).filter(|(_, typed)| !typed.is_empty()) {
        field.value = typed.clone();
    }
    let yes = Word::Continue.say().to_string();
    let page = Page { icon: "users".to_string(), fields, yes, ..page(title, "") };
    if let Some(answer) = show(&with_reason(page, wrong)) {
        let mut answers = answer?.fields.into_iter();
        return Some(std::array::from_fn(|_| answers.next().unwrap_or_default()));
    }
    let mut words = vec!["--forms".to_string(), "--width=440".to_string(), "--separator=\n".to_string()];
    words.push(format!("--text={}", no_markup(&fold(wrong))));
    words.extend(entries.iter().map(|entry| format!("--add-entry={entry}")));
    words.extend([Word::Password, Word::PasswordAgain].map(|word| format!("--add-password={}", word.say())));
    words.push(format!("--add-combo={may}"));
    words.push(format!("--combo-values={}", rights.join("|")));
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let answer = zenity(title, &words)?;
    let mut answers = answer.split('\n').map(str::to_string);
    Some(std::array::from_fn(|_| answers.next().unwrap_or_default()))
}

pub fn picture_file(title: &str) -> Option<String> {
    let kinds = "--file-filter=PNG, JPEG, WebP | *.png *.jpg *.jpeg *.webp *.PNG *.JPG *.JPEG";
    zenity(title, &["--file-selection", kinds])
}

/// About how many letters wide a text is.
fn width(text: &str) -> usize {
    let one = |c| match c {
        // The vowels and tones of Thai above and below a letter.
        '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}' => 0,
        // The signs of Chinese, Japanese and Korean are twice as wide.
        '\u{1100}'.. => 2,
        _ => 1,
    };
    text.chars().map(one).sum()
}

/// Breaks a text into lines, where the window would become as wide as the text instead.
fn fold(text: &str) -> String {
    let mut lines = vec![String::new()];
    // Chinese and Japanese have no spaces, but they may break after the end of a sentence.
    for word in text.split_inclusive([' ', '。', '，', '、']) {
        let line = lines.last_mut().unwrap();
        if !line.is_empty() && width(line) + width(word.trim_end()) > 64 {
            lines.push(word.to_string());
        } else {
            line.push_str(word);
        }
    }
    lines.iter().map(|line| line.trim_end()).collect::<Vec<_>>().join("\n")
}

fn zenity(title: &str, words: &[&str]) -> Option<String> {
    let mut all = vec![words[0].to_string(), format!("--title={title}")];
    all.extend(words[1..].iter().map(|word| word.to_string()));
    let output = Command::new("zenity")
        .env(LAYOUT.0, LAYOUT.1)
        .args(all)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let output = output.map_err(|error| eprintln!("undora: cannot run zenity: {error}")).ok()?;
    output.status.success().then(|| answer(&output.stdout))
}

/// Without the end of the line that Zenity adds. A space at the end can belong to a password or
/// to the name of a file.
fn answer(printed: &[u8]) -> String {
    let text = String::from_utf8_lossy(printed);
    text.strip_suffix('\n').unwrap_or(&text).to_string()
}

/// For a text that is read as markup, with a backslash before some letters: `<b>` stays `<b>`, and
/// does not become bold letters, or no text at all.
pub fn no_markup(text: &str) -> String {
    text.replace('\\', "\\\\").replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// A message in the corner that goes away by itself.
pub fn notify(title: &str, text: &str) {
    let icon = subject(title, text).map_or("undora".to_string(), |name| format!("undora-{name}"));
    message("Undora OS", &icon, title, text, &[]);
}

/// The same with one of the icons in `assets/notices`.
pub fn notify_as(icon: &str, title: &str, text: &str) {
    message("Undora OS", &format!("undora-{icon}"), title, text, &[]);
}

/// Says where a file is, with the picture itself if it is one.
pub fn notify_of_file(title: &str, file: &str) {
    let home = run::home().unwrap_or_default();
    let short = file
        .strip_prefix(&*home.to_string_lossy())
        .filter(|rest| rest.starts_with('/'))
        .map(|rest| format!("~{rest}"));
    let text = short.as_deref().unwrap_or(file);
    if file.ends_with(".png") {
        // It has a sound of its own.
        message("picture", file, title, text, &["--hint=boolean:suppress-sound:true"]);
    } else {
        message("Undora OS", "undora-media", title, text, &[]);
    }
}

fn message(program: &str, icon: &str, title: &str, text: &str, more: &[&str]) {
    let text = no_markup(text);
    let (program, icon) = (format!("--app-name={program}"), format!("--icon={icon}"));
    let words = [&[program.as_str(), icon.as_str()], more, &["--", title, text.as_str()]].concat();
    if let Err(error) = run::output("notify-send", &words) {
        eprintln!("undora: {error}");
    }
}

/// Whether a tool was started by a click, where nobody sees a terminal.
pub fn is_clicked() -> bool {
    !std::io::IsTerminal::is_terminal(&std::io::stderr()) && std::env::var_os("WAYLAND_DISPLAY").is_some()
}

/// Shows an error of a tool that was started by a click.
pub fn or_tell(result: Result<String, String>) -> Result<String, String> {
    if let Err(error) = &result
        && is_clicked()
    {
        let known = help(error).map(Word::say);
        let text = known.unwrap_or(error);
        notify_as("error", Word::Center.say(), &Word::Failed.with(text));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_has_an_icon() {
        // Relative, because the tests run in Linux also when Windows has built them.
        let folder = "../../assets/notices";
        let mut files: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|file| file.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        files.sort();
        assert_eq!(files, NOTICES);
        for (name, _) in PICTURES {
            assert!(NOTICES.contains(name), "{name}");
        }
    }

    #[test]
    fn every_window_has_a_drawing() {
        for notice in NOTICES.into_iter().chain(["ai"]) {
            let file = format!("../../assets/icons/{}.svg", drawing(notice));
            assert!(std::fs::exists(&file).unwrap(), "{file}");
        }
    }

    #[test]
    fn an_error_says_what_helps() {
        let lock = "E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 812 (apt)";
        assert_eq!(help(lock), Some(Word::IsBusy));
        let net =
            "Err:1 http://deb.debian.org trixie InRelease  Temporary failure resolving 'deb.debian.org'";
        assert_eq!(help(net), Some(Word::NoInternet));
        assert_eq!(help("cp: error writing '/a': No space left on device"), Some(Word::DiskIsFull));
        assert_eq!(help("undora: something else"), None);
        assert!(is_sentence("Plug the disk in") && is_sentence("เสียบดิสก์ก่อน") && !is_sentence(""));
        assert!(!is_sentence("E: Unable to locate package") && !is_sentence("/a: Permission denied"));
        assert!(!is_sentence("Error: no such file"));
        assert!(!is_sentence("Save(<data/a7>) failed: open /a") && !is_sentence("Reading lists\nE: failed"));
        assert_eq!(help("Save(<data/a7>) failed: sync /a: no such device"), Some(Word::DiskIsGone));
    }

    #[test]
    fn a_new_password_is_typed_twice() {
        assert_eq!(why_not("", ""), Some(Word::ChoosePassword));
        assert_eq!([why_not("a", "b"), why_not("", "b")], [Some(Word::NotTheSame); 2]);
        assert_eq!(why_not("a", "a"), None);
        assert_eq!([reason_above("text", ""), reason_above("text", "no")], ["text", "no\n\ntext"]);
    }

    #[test]
    fn a_row_can_be_in_a_table() {
        let row = Row { value: "3 kB".to_string(), ..Row::new("a", "file-text", "10:00") };
        assert_eq!(cells(&row), ["a", "10:00", "", "3 kB"]);
        assert_eq!(cells(&Row { group: "Today".to_string(), ..row })[1], "Today 10:00");
        let answer = |rows: &[&str]| {
            Some(Answer { rows: rows.iter().map(ToString::to_string).collect(), ..Answer::default() })
        };
        assert_eq!([first_row(None), first_row(answer(&[])), first_row(answer(&[""]))], [None, None, None]);
        assert_eq!(first_row(answer(&["a", "b"])).as_deref(), Some("a"));
    }

    #[test]
    fn windows_have_the_picture_of_their_subject() {
        assert_eq!(picture(Word::Send.say(), "text"), "--icon=undora-phone");
        assert_eq!(picture(Word::Center.say(), Word::NoText.say()), "--icon=undora-note");
        assert_eq!(picture("Undora OS", "text"), "--icon=undora-tools");
    }

    #[test]
    fn a_name_is_never_an_option() {
        let words: Vec<String> =
            after_all_options(["-x.txt", "--help"].map(str::to_string).into_iter()).collect();
        assert_eq!(words, ["--", "-x.txt", "--help"]);
    }

    #[test]
    fn an_answer_keeps_its_spaces() {
        assert_eq!([answer(b"pass word \n"), answer(b" \n\n"), answer(b"")], ["pass word ", " \n", ""]);
    }

    #[test]
    fn a_text_is_not_read_as_markup() {
        assert_eq!(no_markup(r"C:\new <b>&"), r"C:\\new &lt;b&gt;&amp;");
    }

    #[test]
    fn long_texts_get_room() {
        assert_eq!((width("ที่นี่"), width("abc"), width("字")), (2, 3, 2));
        assert_eq!(room("It is done"), "--width=200");
        assert_eq!(room("short\nThe disk is nearly full. Delete files."), "--width=330");
    }

    #[test]
    fn long_texts_get_lines() {
        assert_eq!(fold("short text"), "short text");
        let folded = fold(&"twelve signs ".repeat(12));
        assert!(folded.lines().count() == 3 && folded.lines().all(|line| line.len() <= 64), "{folded}");
        assert_eq!(fold(&format!("{0}。{0}。", "字".repeat(20))).lines().count(), 2);
        assert_eq!(fold(&"ก".repeat(90)).lines().count(), 1);
    }
}
