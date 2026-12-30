//! The page of the shortcuts: each can have other keys, and people make their own.

use super::*;
use crate::system::shortcuts::{Combo, Own, Shortcuts, User, Verdict, What, check, is_held, words};
use alovira::input::Key;
use sheet::{Cap, caps_of};

/// What the page knows while the settings are open.
#[derive(Default)]
pub(in crate::shell) struct Mine {
    pub(in crate::shell) all: Shortcuts,
    /// Whether the file of the compositor belongs to the person, and nothing here counts.
    is_kept_out: bool,
    /// What is searched among them.
    pub(super) wanted: String,
    /// The command that is typed for a new one, and whether there is no such program.
    command: String,
    is_unknown: bool,
    /// Whether somebody has to say that all go back.
    is_asked: bool,
    recorder: Option<Recorder>,
}

/// What the new keys are for.
#[derive(Clone, Debug, PartialEq)]
enum For {
    /// One that is there, and the place of the keys that they replace.
    One(User, Option<usize>),
    New(What),
}

/// Waits for keys.
struct Recorder {
    wanted: For,
    /// Whether Ctrl, Super, Alt and Shift are held, and which of them were clicked.
    held: [bool; 4],
    clicked: [bool; 4],
    /// One of those keys, as long as nothing else was pressed with it.
    alone: Option<String>,
    /// Keys that cannot be, and why.
    refused: Option<(Combo, Word)>,
    /// Keys about which there is a question: who has them, or nobody but the programs.
    asked: Option<(Combo, Option<User>)>,
    /// Whether the question is new, and wants the keyboard.
    is_new: bool,
}

impl Recorder {
    fn new(wanted: For) -> Self {
        let none = [false; 4];
        Self { wanted, held: none, clicked: none, alone: None, refused: None, asked: None, is_new: false }
    }
}

/// How high the place is where the new keys are pressed.
const RECORDER: f32 = 236.0;

/// What a new one can do: its picture, its name, and what comes next.
const KINDS: [(&str, Word, Act); 3] = [
    ("program", Word::OpenApp, Act::NewProgram),
    ("shortcuts", Word::PageOrSwitch, Act::NewPage),
    ("terminal", Word::RunCommand, Act::NewCommand),
];

/// Lists of the settings that are made of cards, not of choices.
pub(super) fn is_form(act: Act) -> bool {
    matches!(act, Act::Shortcut(_) | Act::NewShortcut | Act::NewCommand | Act::Startup(_) | Act::StartCommand)
}

impl Shell {
    pub(super) fn read_shortcuts(&mut self) {
        let own = &mut self.settings.mine;
        *own = Mine { all: Shortcuts::kept(), is_kept_out: !Hands::are_followed(), ..Mine::default() };
    }

    /// What an own shortcut is called.
    pub(in crate::shell) fn name_of_own(&self, what: &What) -> String {
        match what {
            What::Program(id) => self.app_name(id),
            What::Command(text) => text.clone(),
            What::Page(name) => Page::named(name)
                .and_then(index::entry_of)
                .map_or_else(|| name.clone(), |(.., word)| self.name(*word)),
            What::Switch(name) => {
                let word = changes::switches().into_iter().find(|(known, _)| known == name);
                word.map_or_else(|| name.clone(), |(_, word)| self.name(word))
            }
        }
    }

    pub(super) fn name_of_user(&self, user: User) -> String {
        match user {
            User::Deed(deed) => {
                let entry = sheet::entries().iter().find(|entry| entry.deed == deed);
                entry.map_or_else(String::new, |entry| entry.name(&self.language))
            }
            User::Own(own) => self
                .settings
                .mine
                .all
                .own
                .get(own)
                .map_or_else(String::new, |own| self.name_of_own(&own.what)),
            User::Program(key) => self.app_name(&self.settings.hands.keys[key]),
        }
    }

    pub(super) fn keys_page(&self, card: pages::Add) {
        let own = &self.settings;
        let wanted = own.mine.wanted.trim().to_lowercase();
        card(vec![Row::FindKeys], own.mine.is_kept_out.then_some(Word::OwnFileNote));
        let row = |user: User, name: String| {
            Row::Shortcut(user, name, caps_of(own.mine.all.keys(user)), own.mine.all.is_changed(user))
        };
        // "super e" finds what is on these keys.
        let fits = |row: &Row| {
            let (name, other, caps) = match row {
                Row::Shortcut(user, name, caps, _) => (name, self.english_name(*user), caps),
                _ => return wanted.is_empty(),
            };
            let keys: Vec<&str> = caps.iter().map(Cap::text).collect();
            wanted.is_empty()
                || [name, &other, &keys.join(" "), &keys.join("+")]
                    .iter()
                    .any(|text| text.to_lowercase().contains(&wanted))
        };
        let mut rows: Vec<Row> = own
            .mine
            .all
            .own
            .iter()
            .enumerate()
            .map(|(index, own)| row(User::Own(index), self.name_of_own(&own.what)))
            .filter(&fits)
            .collect();
        if wanted.is_empty() {
            rows.push(Row::Button(icons::PLUS, Word::NewKeys, Act::NewShortcut));
        }
        if !rows.is_empty() {
            card(vec![Row::Heading(Word::MyKeys)], None);
            card(rows, None);
        }
        let key = |(index, id): (usize, &String)| {
            let name = if id.is_empty() { self.name(Word::Nothing) } else { self.app_name(id) };
            Row::List(format!("Super+F{}", index + 1), name, Act::Key(index))
        };
        if wanted.is_empty() {
            card(own.hands.keys.iter().enumerate().map(key).collect(), Some(Word::KeysNote));
        }
        let mut is_found = wanted.is_empty();
        for group in [Word::WindowKeys, Word::SpaceKeys, Word::DesktopPage, Word::Tools, Word::Media] {
            let entries = sheet::entries().iter().filter(|entry| entry.group == group);
            let rows: Vec<Row> = entries
                .map(|entry| row(User::Deed(entry.deed), entry.name(&self.language)))
                .filter(&fits)
                .collect();
            if !rows.is_empty() {
                is_found = true;
                card(vec![Row::Heading(group)], None);
                card(rows, None);
            }
        }
        if !is_found {
            card(vec![Row::Heading(Word::NothingFound)], None);
        }
        if !wanted.is_empty() {
            return;
        }
        if own.mine.is_asked {
            card(vec![Row::KeysBack], Some(Word::SetAllBackNote));
        } else if own.mine.all.has_changes() {
            card(vec![Row::Button(icons::REFRESH, Word::SetAllBack, Act::AllKeysBack)], None);
        }
        card(vec![], Some(Word::ConsoleKeys));
    }

    fn english_name(&self, user: User) -> String {
        match user {
            User::Deed(deed) => {
                let entry = sheet::entries().iter().find(|entry| entry.deed == deed);
                entry.map_or("", |entry| entry.word.english()).to_string()
            }
            _ => String::new(),
        }
    }

    /// The cards of one shortcut, or of a new one.
    pub(super) fn cards_of_keys(&self, act: Act) -> Vec<Card> {
        let own = &self.settings.mine;
        let card = |rows| Card { rows, note: None };
        if own.recorder.is_some() {
            return vec![card(vec![Row::Recorder])];
        }
        let user = match act {
            Act::Shortcut(user) => user,
            Act::Startup(index) => return self.cards_of_startup(index),
            Act::NewCommand | Act::StartCommand => {
                let note = Some(if own.is_unknown { Word::NoCommand } else { Word::CommandHint });
                return vec![Card { rows: vec![Row::CommandField], note }];
            }
            _ => return vec![card(KINDS.map(|(drawing, word, act)| Row::Way(drawing, word, act)).into())],
        };
        let keys = own.all.keys(user);
        let mut cards = Vec::new();
        let mut rows: Vec<Row> = keys
            .iter()
            .enumerate()
            .map(|(place, key)| Row::OneOfKeys(user, place, caps_of(std::slice::from_ref(key))))
            .collect();
        rows.push(Row::Button(icons::PLUS, Word::AddKeys, Act::AddKeys(user)));
        cards.push(card(rows));
        match user {
            User::Deed(deed) if own.all.is_changed(user) => {
                let usual = crate::system::shortcuts::deeds().get(deed).map_or(&[][..], |deed| &deed.keys);
                cards.push(card(vec![Row::KeysWere(user, caps_of(usual))]));
            }
            User::Own(_) => {
                cards.push(card(vec![Row::Button(icons::TRASH, Word::Remove, Act::ForgetKeys(user))]))
            }
            _ => {}
        }
        cards
    }

    /// What a new shortcut can open or turn: the pages, and then the switches. For each its name in a file.
    fn pages_and_switches(&self) -> Vec<(What, Word, &'static str)> {
        let pages =
            SECTIONS.iter().flat_map(|(_, pages)| pages.iter()).filter(|(page, ..)| self.has_page(*page));
        let pages = pages.map(|(page, drawing, word)| (What::Page(page.name()), *word, *drawing));
        let switches = changes::switches().into_iter().filter(|(_, word)| self.is_there(*word));
        pages.chain(switches.map(|(name, word)| (What::Switch(name), word, ""))).collect()
    }

    pub(super) fn offers_for_keys(&self, act: Act) -> Vec<Choice> {
        if matches!(act, Act::NewProgram | Act::StartProgram) {
            return self.apps.iter().map(Choice::program).collect();
        }
        let turned = format!("{} / {}", self.say(Word::On), self.say(Word::Off));
        let all = self.pages_and_switches().into_iter();
        all.map(|(what, word, drawing)| {
            let detail =
                if matches!(what, What::Switch(_)) { turned.as_str() } else { self.say(Word::Settings) };
            Choice::drawing(self.name(word), if drawing.is_empty() { "tools" } else { drawing }, detail)
        })
        .collect()
    }

    /// Does what a row about shortcuts is for. Returns whether it was one.
    pub(super) fn act_on_keys(&mut self, act: Act, index: usize) -> bool {
        match act {
            Act::Shortcut(_) | Act::NewShortcut | Act::NewProgram | Act::NewPage | Act::NewCommand
                if self.settings.list != Some(act) =>
            {
                self.settings.list = Some(act);
            }
            Act::NewProgram => {
                if let Some(id) = self.apps.get(index).map(|app| app.id.clone()) {
                    self.record_new(What::Program(id));
                }
            }
            Act::NewPage => {
                if let Some((what, ..)) = self.pages_and_switches().into_iter().nth(index) {
                    self.record_new(what);
                }
            }
            Act::NewCommand => {
                if let Some(command) = self.typed_command() {
                    self.record_new(What::Command(command));
                }
            }
            Act::AddKeys(user) => self.settings.mine.recorder = Some(Recorder::new(For::One(user, None))),
            Act::ForgetKeys(User::Own(own)) if own < self.settings.mine.all.own.len() => {
                self.settings.mine.all.own.remove(own);
                self.settings.list = None;
                self.keep_shortcuts();
            }
            Act::AllKeysBack => self.settings.mine.is_asked = true,
            _ => return false,
        }
        true
    }

    /// The command that somebody has typed, if its program is there.
    pub(super) fn typed_command(&mut self) -> Option<String> {
        let own = &mut self.settings.mine;
        let command = own.command.trim().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        let is_there = |words: Vec<String>| {
            words.first().is_some_and(|program| apps::is_there(&program.replacen('~', &home, 1)))
        };
        own.is_unknown = !words(&command).is_some_and(is_there);
        if own.is_unknown {
            return None;
        }
        own.command.clear();
        Some(command)
    }

    fn record_new(&mut self, what: What) {
        self.settings.mine.recorder = Some(Recorder::new(For::New(what)));
        self.settings.list = Some(Act::NewShortcut);
    }

    /// The compositor hears of it when the hand rests.
    fn keep_shortcuts(&mut self) {
        self.later(Act::AllKeysBack);
    }

    /// Writes them. The settings of the hands go to the compositor in the same file.
    pub(super) fn hand_over_shortcuts(&self) {
        self.settings.mine.all.keep();
    }

    // ---- New keys

    /// Whether every key that is pressed belongs to the settings, also one that does something else.
    pub fn is_recording(&self) -> bool {
        self.open == Some(View::Settings)
            && self.settings.list.is_some_and(is_form)
            && self.settings.mine.recorder.as_ref().is_some_and(|recorder| recorder.asked.is_none())
    }

    /// What is held now: Ctrl, Super, Alt and Shift.
    pub fn hold_keys(&mut self, held: [bool; 4]) {
        if let Some(recorder) = &mut self.settings.mine.recorder {
            recorder.held = held;
        }
    }

    /// A key goes down or up while keys are recorded.
    pub fn record_key(&mut self, name: &str, down: bool) {
        let Some(recorder) = &mut self.settings.mine.recorder else { return };
        let is_super = matches!(name, "Super_L" | "Super_R");
        if is_held(name) {
            // Super alone is a shortcut when it comes up again and nothing else was pressed.
            if down {
                let is_first = recorder.held == [false; 4] && recorder.alone.is_none();
                recorder.alone = (is_super && is_first).then(|| name.to_string());
                recorder.refused = None;
            } else if recorder.alone.take().is_some_and(|alone| alone == name) {
                self.take_keys(Combo { key: name.to_string(), ..Combo::default() });
            }
            return;
        }
        if !down {
            return;
        }
        recorder.alone = None;
        let both = |index: usize| recorder.held[index] || recorder.clicked[index];
        let [ctrl, logo, alt, shift] = std::array::from_fn(both);
        if name == "Escape" && ![ctrl, logo, alt, shift].contains(&true) {
            return self.stop_recording();
        }
        if let Some(combo) = Combo::read(name) {
            self.take_keys(Combo { ctrl, logo, alt, shift, ..combo });
        }
    }

    fn stop_recording(&mut self) {
        if let Some(Recorder { wanted: For::New(_), .. }) = self.settings.mine.recorder.take() {
            self.settings.list = None;
        }
    }

    /// Who has these keys now, with the programs on Super and a function key.
    fn user_of(&self, combo: &Combo) -> Option<User> {
        let program = combo.key.strip_prefix('F').and_then(|number| number.parse::<usize>().ok());
        let program = program.and_then(|number| number.checked_sub(1)).filter(|index| {
            let only = Combo { logo: true, key: combo.key.clone(), ..Combo::default() };
            *combo == only && self.settings.hands.keys.get(*index).is_some_and(|id| !id.is_empty())
        });
        self.settings.mine.all.user_of(combo).or(program.map(User::Program))
    }

    /// Keys were pressed: they are taken at once if they are free, else there is something to say or to ask.
    fn take_keys(&mut self, combo: Combo) {
        let hands = &self.settings.hands;
        let turns = combo == Combo { logo: true, key: "space".to_string(), ..Combo::default() }
            && hands.change == 0
            && hands.layouts.len() > 1;
        let user = self.user_of(&combo);
        let Some(recorder) = &mut self.settings.mine.recorder else { return };
        recorder.refused = None;
        let verdict = check(&combo);
        let refused = match verdict {
            _ if turns => Some(Word::LanguageKeys),
            Verdict::Console => Some(Word::ConsoleKeys),
            Verdict::Types => Some(Word::NeedsHeld),
            Verdict::Refused => return,
            Verdict::Good | Verdict::Used => None,
        };
        if let Some(word) = refused {
            recorder.refused = Some((combo, word));
            return;
        }
        let own = match recorder.wanted {
            For::One(user, _) => Some(user),
            For::New(_) => None,
        };
        let is_other = user.is_some() && user != own;
        if is_other || (user.is_none() && verdict == Verdict::Used) {
            (recorder.asked, recorder.is_new) = (Some((combo, user)), true);
            return;
        }
        self.give_keys(combo);
    }

    fn give_keys(&mut self, combo: Combo) {
        if let Some(User::Program(key)) = self.user_of(&combo) {
            self.settings.hands.keys[key].clear();
        }
        let own = &mut self.settings.mine;
        let Some(recorder) = own.recorder.take() else { return };
        let (user, place) = match recorder.wanted {
            For::One(user, place) => (user, place),
            For::New(what) => {
                own.all.own.push(Own { what, keys: Vec::new() });
                (User::Own(own.all.own.len() - 1), None)
            }
        };
        own.all.give(user, combo, place);
        self.settings.list = Some(Act::Shortcut(user));
        self.keep_shortcuts();
    }

    // ---- How it looks

    pub(super) fn find_keys(&mut self, ui: &mut Ui, row: Rect) {
        let hint = self.say(Word::Find);
        let place = rect(row.min.x, row.min.y, row.width(), 36.0);
        ui.at(Id::new("find keys"), place, |ui| {
            ui.surface.glass = true;
            ui.add(TextField::new(hint, &mut self.settings.mine.wanted).search().width(place.width()));
        });
    }

    /// The command of a new shortcut, and the way on.
    pub(super) fn command_field(&mut self, ui: &mut Ui, row: Rect) {
        let inner = rect(row.min.x + 14.0, row.min.y + 8.0, row.width() - 28.0, 36.0);
        let field = self.turn(inner, rect(inner.min.x, inner.min.y, inner.width() - 152.0, 36.0));
        let hint = self.say(Word::RunCommand);
        let mut is_done = false;
        ui.at(Id::new("command"), field, |ui| {
            ui.surface.glass = true;
            let before = self.settings.mine.command.clone();
            let text = ui.add(TextField::new(hint, &mut self.settings.mine.command).width(field.width()));
            is_done = text.submitted(ui);
            self.settings.mine.is_unknown &= before == self.settings.mine.command;
            if std::mem::take(&mut self.settings.is_new) {
                ui.ctx.set_focus(Some(text.id));
            }
        });
        let button = self.turn(inner, rect(inner.max.x - 140.0, inner.min.y, 140.0, 36.0));
        let act = self.settings.list.unwrap_or(Act::NewCommand);
        let word = if act == Act::StartCommand { Word::AtLogin } else { Word::PressKeys };
        let word = [(self.name(word), true)];
        if self.one_of(ui, button, "next", &word).is_some() || is_done {
            ui.ctx.request_repaint();
            self.act(act, 0);
        }
    }

    pub(super) fn show_shortcut(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        user: User,
        name: &str,
        caps: &[Cap],
        new: bool,
    ) {
        let r = spot(ui, ("shortcut", format!("{user:?}")), row, false);
        let end = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 58.0, row.height()));
        let wide = if caps.is_empty() {
            self.state_of(ui, end, self.say(Word::Nothing));
            90.0
        } else {
            self.show_caps(ui, end, caps)
        };
        let mut start = 16.0;
        if new {
            // It is not as on the first day.
            let dot = self.turn(row, rect(row.min.x + 6.0, row.center().y - 3.0, 6.0, 6.0));
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(dot, Corners::Capsule, accent);
        }
        if let User::Own(own) = user {
            self.show_own(ui, self.sign_of(row), own);
            start = 58.0;
        }
        let place = rect(row.min.x + start, row.min.y, row.width() - start - 54.0 - wide, row.height());
        let (style, color) = (TextStyle::new(13.5).max_lines(2), ui.surface.text());
        self.write(ui, self.turn(row, place), name, style, color);
        self.arrow(ui, row);
        if r.clicked {
            self.settings.list = Some(Act::Shortcut(user));
        }
    }

    /// The picture of an own one: the logo of its program, or that of its page.
    fn show_own(&self, ui: &mut Ui, place: Rect, own: usize) {
        let Some(own) = self.settings.mine.all.own.get(own) else { return };
        match &own.what {
            What::Program(id) => {
                if let Some(app) = self.apps.iter().find(|app| app.id == *id) {
                    show_icon(ui, place, app);
                } else {
                    show_drawing(ui, place, "program");
                }
            }
            What::Command(_) => show_drawing(ui, place, "terminal"),
            What::Page(name) => {
                let entry = Page::named(name).and_then(index::entry_of);
                show_drawing(ui, place, entry.map_or("tools", |(_, drawing, _)| drawing));
            }
            What::Switch(_) => show_drawing(ui, place, "tools"),
        }
    }

    /// One combination, with what can be done with it.
    pub(super) fn show_one_of_keys(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        user: User,
        place: usize,
        caps: &[Cap],
    ) {
        let start = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 280.0, row.height()));
        // They stand at the start of this row.
        let wide = self.width_of_caps(ui, caps);
        self.show_caps(ui, self.turn(start, rect(start.min.x, start.min.y, wide, start.height())), caps);
        let end = self.turn(row, rect(row.max.x - 254.0, row.min.y + 9.0, 240.0, row.height() - 18.0));
        let words = [Word::ChangeIt, Word::Remove].map(|word| (self.name(word), false));
        match self.one_of(ui, end, ("keys", place), &words) {
            Some(0) => {
                self.settings.mine.recorder = Some(Recorder::new(For::One(user, Some(place))));
            }
            Some(_) => {
                self.settings.mine.all.take(user, place);
                self.keep_shortcuts();
            }
            None => {}
        }
    }

    /// The keys of the first day, and the way back to them.
    pub(super) fn show_keys_before(&mut self, ui: &mut Ui, row: Rect, user: User, caps: &[Cap]) {
        let r = spot(ui, "keys back", row, false);
        let color = ui.surface.text();
        let sign = self.turn(row, rect(row.min.x + 14.0, row.min.y, 24.0, row.height())).center();
        ui.painter().icon(sign, 18.0, icons::REFRESH, color);
        let end = self.turn(row, rect(row.min.x + 48.0, row.min.y, row.width() - 64.0, row.height()));
        let wide = self.show_caps(ui, end, caps);
        let text = rect(row.min.x + 48.0, row.min.y, row.width() - 76.0 - wide, row.height());
        self.write(
            ui,
            self.turn(row, text),
            self.say(Word::SetBackTo),
            TextStyle::new(13.5).max_lines(1),
            color,
        );
        if let (true, User::Deed(deed)) = (r.clicked, user) {
            self.settings.mine.all.set_back(deed);
            self.keep_shortcuts();
        }
    }

    pub(super) fn ask_keys_back(&mut self, ui: &mut Ui, row: Rect) {
        let place = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 300.0, row.height()));
        let (style, color) = (TextStyle::new(13.5).max_lines(2), ui.surface.text());
        self.write(ui, place, self.say(Word::SetAllBack), style, color);
        let end = self.turn(row, rect(row.max.x - 274.0, row.min.y + 9.0, 260.0, row.height() - 18.0));
        let words = [(self.name(Word::Undo), true), (self.name(Word::Cancel), false)];
        if let Some(index) = self.one_of(ui, end, "all back", &words) {
            self.settings.mine.is_asked = false;
            if index == 0 {
                self.settings.mine.all.set_all_back();
                self.keep_shortcuts();
            }
        }
    }

    /// The place where the new keys are pressed. It shows them while they are held, and what is in their way.
    pub(super) fn show_recorder(&mut self, ui: &mut Ui, area: Rect) {
        let Some(recorder) = &self.settings.mine.recorder else { return };
        let (color, quiet, accent) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.accent);
        let name = match &recorder.wanted {
            For::One(user, _) => self.name_of_user(*user),
            For::New(what) => self.name_of_own(what),
        };
        ui.painter().stroke(area.shrink(1.0), 14.0, 2.0, accent.fade(0.6));
        let line =
            |top: f32, height: f32| rect(area.min.x + 20.0, area.min.y + top, area.width() - 40.0, height);
        let bold = TextStyle::new(16.0).weight(Weight::Bold).max_lines(1);
        write(ui, line(16.0, 26.0), self.say(Word::PressKeys), bold, color, 0.5);
        write(ui, line(42.0, 20.0), &name, TextStyle::new(12.5).max_lines(1), quiet, 0.5);

        let held: Vec<bool> = (0..4).map(|index| recorder.held[index] || recorder.clicked[index]).collect();
        let shown = recorder.asked.as_ref().map(|(combo, _)| combo);
        let shown =
            shown.or(recorder.refused.as_ref().map(|(combo, _)| combo).filter(|_| !held.contains(&true)));
        let caps = match shown {
            Some(combo) => caps_of(std::slice::from_ref(combo)),
            None => {
                let names = ["Ctrl", "Super", "Alt", "Shift"].into_iter().zip(&held);
                let mut caps: Vec<Cap> =
                    names.filter(|(_, on)| **on).map(|(name, _)| Cap::Key(name.into())).collect();
                caps.push(Cap::Sign("\u{2026}"));
                caps
            }
        };
        let wide = self.width_of_caps(ui, &caps);
        let middle = Rect::from_center_size(line(74.0, 30.0).center(), vec2(wide, 30.0));
        self.show_caps(ui, middle, &caps);

        let text = match (&recorder.asked, &recorder.refused) {
            (Some((_, Some(user))), _) => self.say(Word::UsedBy).replace("{}", &self.name_of_user(*user)),
            (Some((_, None)), _) => self.name(Word::ProgramsUseIt),
            (_, Some((_, word))) => self.name(*word),
            _ if self.can_have_all_keys => self.name(Word::EscCancels),
            _ => self.name(Word::HeldFirst),
        };
        let strong = if recorder.asked.is_some() || recorder.refused.is_some() { color } else { quiet };
        write(ui, line(112.0, 44.0), &text, TextStyle::new(13.0).max_lines(2), strong, 0.5);
        self.show_buttons_of_recorder(ui, line(174.0, 36.0));
    }

    /// What can be answered, or which keys are held, or the way back.
    fn show_buttons_of_recorder(&mut self, ui: &mut Ui, bottom: Rect) {
        let Some(recorder) = &self.settings.mine.recorder else { return };
        let (asked, is_new, clicked) = (recorder.asked.clone(), recorder.is_new, recorder.clicked);
        if let Some((combo, user)) = asked {
            let take = if user.is_some() { Word::TakeOver } else { Word::UseAnyway };
            let words = [(self.name(take), true), (self.name(Word::OtherKeys), false)];
            let place = Rect::from_center_size(bottom.center(), vec2(bottom.width().min(420.0), 36.0));
            if is_new {
                // Whoever has pressed keys goes on with them: Tab goes from the first answer to the next one.
                let first = ui.name(("one of", "take keys", 0_usize));
                ui.ctx.set_focus(Some(first));
            }
            let answer = self.one_of(ui, place, "take keys", &words);
            let answer = answer.or_else(|| ui.ctx.input.take_key(Key::Enter).then_some(0));
            let Some(recorder) = &mut self.settings.mine.recorder else { return };
            recorder.is_new = false;
            if answer.is_some() {
                ui.ctx.request_repaint();
            }
            match answer {
                Some(0) => self.give_keys(combo),
                Some(_) => (recorder.asked, recorder.held) = (None, [false; 4]),
                None => {}
            }
            return;
        }
        // Another compositor does something by some of these keys before anybody hears of them.
        if !self.can_have_all_keys {
            let place = Rect::from_center_size(bottom.center(), vec2(bottom.width().min(420.0), 36.0));
            let names = ["Ctrl", "Super", "Alt", "Shift"].into_iter().zip(clicked);
            let names: Vec<(String, bool)> = names.map(|(name, on)| (name.to_string(), on)).collect();
            if let Some(index) = self.one_of(ui, place, "held", &names)
                && let Some(recorder) = &mut self.settings.mine.recorder
            {
                recorder.clicked[index] = !clicked[index];
            }
            return;
        }
        let place = Rect::from_center_size(bottom.center(), vec2(160.0, 36.0));
        if self.one_of(ui, place, "stop", &[(self.name(Word::Cancel), false)]).is_some() {
            self.stop_recording();
        }
    }

    /// Nobody waits for keys on a page that is not there any more.
    pub(super) fn follow_recorder(&mut self) {
        if !self.settings.list.is_some_and(is_form) {
            self.settings.mine.recorder = None;
        }
    }
}

pub(super) fn height(row: &Row) -> Option<f32> {
    Some(match row {
        Row::FindKeys => 36.0,
        Row::Heading(_) => 24.0,
        Row::Recorder => RECORDER,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::tests::frame;
    use super::*;
    use crate::system::shortcuts::deed_of;

    const NONE: [bool; 4] = [false; 4];
    const SUPER: [bool; 4] = [false, true, false, false];

    fn deed(key: &str) -> User {
        User::Deed(deed_of(key).unwrap())
    }

    fn shell(language: usize) -> Shell {
        let mut shell = Shell {
            language: Language::new(language),
            open: Some(View::Settings),
            screen: (1366, 768),
            can_have_all_keys: true,
            ..Default::default()
        };
        shell.settings.hands.layouts = vec!["us".to_string(), "th".to_string()];
        shell.settings.page = Page::Keys;
        shell.settings.read = Some(Page::Keys);
        shell
    }

    fn record(shell: &mut Shell, wanted: For) {
        shell.settings.list = Some(match &wanted {
            For::One(user, _) => Act::Shortcut(*user),
            For::New(_) => Act::NewShortcut,
        });
        shell.settings.mine.recorder = Some(Recorder::new(wanted));
        assert!(shell.is_recording());
    }

    fn press(shell: &mut Shell, held: [bool; 4], key: &str) {
        shell.hold_keys(held);
        shell.record_key(key, true);
        shell.record_key(key, false);
        shell.hold_keys(NONE);
    }

    fn keys(shell: &Shell, user: User) -> Vec<String> {
        shell.settings.mine.all.keys(user).iter().map(Combo::to_string).collect()
    }

    #[test]
    fn free_keys_are_taken_at_once() {
        let mut shell = shell(0);
        record(&mut shell, For::One(deed("W-e"), Some(0)));
        press(&mut shell, SUPER, "g");
        assert_eq!(keys(&shell, deed("W-e")), ["W-g", "XF86Explorer"]);
        assert!(!shell.is_recording() && shell.settings.list == Some(Act::Shortcut(deed("W-e"))));
        record(&mut shell, For::One(deed("W-e"), None));
        press(&mut shell, NONE, "Print");
        // Somebody else has this one.
        assert!(!shell.is_recording() && shell.settings.mine.recorder.is_some());
        assert_eq!(keys(&shell, deed("W-e")), ["W-g", "XF86Explorer"]);
        shell.give_keys(Combo::read("Print").unwrap());
        assert_eq!(keys(&shell, deed("W-e")), ["W-g", "XF86Explorer", "Print"]);
        assert!(keys(&shell, deed("Print")).is_empty());
    }

    #[test]
    fn super_alone_is_one_only_without_others() {
        let mut shell = shell(0);
        shell.settings.mine.all.take(deed("Super_L"), 0);
        record(&mut shell, For::New(What::Program("a".to_string())));
        shell.record_key("Super_L", true);
        shell.hold_keys(SUPER);
        assert!(shell.is_recording());
        shell.record_key("Super_L", false);
        assert_eq!(keys(&shell, User::Own(0)), ["Super_L"]);
        record(&mut shell, For::One(User::Own(0), Some(0)));
        shell.record_key("Super_L", true);
        shell.hold_keys(SUPER);
        shell.record_key("Shift_L", true);
        shell.record_key("Shift_L", false);
        shell.record_key("Super_L", false);
        assert!(shell.is_recording(), "two held keys are no shortcut");
        shell.hold_keys(NONE);
        shell.record_key("Escape", true);
        assert!(!shell.is_recording() && keys(&shell, User::Own(0)) == ["Super_L"]);
    }

    #[test]
    fn what_cannot_be_is_said() {
        let mut shell = shell(0);
        let said = |shell: &mut Shell, held, key: &str| {
            record(shell, For::One(deed("W-e"), None));
            press(shell, held, key);
            assert!(shell.is_recording(), "{key}");
            shell.settings.mine.recorder.as_ref().unwrap().refused.as_ref().map(|(_, word)| *word)
        };
        assert_eq!(said(&mut shell, NONE, "a"), Some(Word::NeedsHeld));
        assert_eq!(said(&mut shell, [true, false, true, false], "F2"), Some(Word::ConsoleKeys));
        assert_eq!(said(&mut shell, SUPER, "space"), Some(Word::LanguageKeys));
        assert_eq!(said(&mut shell, NONE, "Caps_Lock"), None);
        // With one layout there is nothing to change.
        shell.settings.hands.layouts.pop();
        record(&mut shell, For::One(deed("W-e"), None));
        press(&mut shell, SUPER, "space");
        assert_eq!(keys(&shell, deed("W-e")).last().unwrap(), "W-space");
    }

    #[test]
    fn a_program_on_a_function_key_is_known_too() {
        let mut shell = shell(0);
        shell.settings.hands.keys[1] = "foot".to_string();
        record(&mut shell, For::One(deed("W-e"), Some(0)));
        press(&mut shell, SUPER, "F2");
        let recorder = shell.settings.mine.recorder.as_ref().unwrap();
        assert_eq!(recorder.asked.as_ref().unwrap().1, Some(User::Program(1)));
        shell.give_keys(Combo::read("W-F2").unwrap());
        assert!(shell.settings.hands.keys[1].is_empty());
    }

    #[test]
    fn the_buttons_stand_in_for_held_keys() {
        let mut shell = Shell { can_have_all_keys: false, ..shell(0) };
        record(&mut shell, For::One(deed("W-e"), Some(0)));
        shell.settings.mine.recorder.as_mut().unwrap().clicked = [true, false, true, false];
        press(&mut shell, NONE, "e");
        assert_eq!(keys(&shell, deed("W-e"))[0], "C-A-e");
    }

    #[test]
    fn keys_are_found_by_their_name_and_by_themselves() {
        let mut shell = shell(1);
        let found = |shell: &mut Shell, text: &str| {
            shell.settings.mine.wanted = text.to_string();
            let rows = shell.cards().into_iter().flat_map(|card| card.rows);
            rows.filter(|row| matches!(row, Row::Shortcut(..))).count()
        };
        let all = found(&mut shell, "");
        assert_eq!(all, sheet::entries().len());
        let thai = shell.name_of_user(deed("W-l")).to_lowercase();
        for text in ["lock", "Super L", "super+l", &thai] {
            assert!((1..9).contains(&found(&mut shell, text)), "{text}");
        }
        assert_eq!(found(&mut shell, "no such thing"), 0);
    }

    #[test]
    fn every_page_of_keys_is_drawn_in_every_language() {
        for index in 0..LANGUAGES.len() {
            let mut shell = shell(index);
            let what = [
                What::Program("no-such".into()),
                What::Command("x ".repeat(300)),
                What::Page("keys".into()),
                What::Page("nowhere".into()),
                What::Switch("dark".into()),
            ];
            shell.settings.mine.all.own = what.map(|what| Own { what, keys: Vec::new() }).into();
            shell.settings.mine.all.give(User::Own(0), Combo::read("C-W-A-S-udiaeresis").unwrap(), None);
            shell.settings.mine.is_kept_out = true;
            shell.settings.mine.is_asked = true;
            let mut ctx = Context::default();
            let own = (0..5).map(|own| Act::Shortcut(User::Own(own)));
            let lists = [
                None,
                Some(Act::NewShortcut),
                Some(Act::NewProgram),
                Some(Act::NewPage),
                Some(Act::NewCommand),
            ];
            let lists = lists.into_iter().chain(own.map(Some)).chain([Some(Act::Shortcut(deed("W-plus")))]);
            for list in lists.collect::<Vec<_>>() {
                shell.settings.list = list;
                frame(&mut shell, &mut ctx, View::Settings, Vec::new());
            }
            for (asked, refused) in [
                (None, None),
                (Some(Some(deed("W-e"))), None),
                (Some(None), None),
                (None, Some(Word::ProgramsUseIt)),
            ] {
                record(&mut shell, For::One(User::Own(1), None));
                let key = Combo::read("C-A-S-W-F12").unwrap();
                let recorder = shell.settings.mine.recorder.as_mut().unwrap();
                recorder.asked = asked.map(|user| (key.clone(), user));
                recorder.refused = refused.map(|word| (key, word));
                shell.can_have_all_keys = !shell.can_have_all_keys;
                frame(&mut shell, &mut ctx, View::Settings, Vec::new());
            }
        }
    }
}
