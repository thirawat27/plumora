//! What was copied before: texts and pictures to copy again, with a search, and some that stay.

use super::*;
use crate::clips::{self, Clip, Place, What};
use crate::notices::Small;
use alovira::input::Key;

pub(super) const SIZE: (f32, f32) = (480.0, 540.0);
const HEAD: f32 = 34.0;
const LINE_HIGH: f32 = 56.0;
const FOOT: f32 = 34.0;
/// Each of the two buttons of a line.
const DEED: f32 = 34.0;
/// So many pictures are read. Each of them has to be unpacked, and nobody looks at more.
const PICTURES: usize = 24;

#[derive(Default)]
pub(super) struct Clips {
    all: Vec<Clip>,
    small: Vec<(Place, Option<Small>)>,
    search: String,
    /// The one that Enter takes.
    marked: usize,
    has_moved: bool,
    /// Whether it is known what is there, and whether anything is remembered at all.
    is_known: bool,
    is_off: bool,
    field: Option<Id>,
}

/// What the person does with one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Deed {
    Copy,
    Keep,
    Remove,
}

impl Clips {
    fn found(&self) -> Vec<Clip> {
        let wanted = self.search.trim().to_lowercase();
        let fits = |clip: &&Clip| wanted.is_empty() || clip.text().to_lowercase().contains(&wanted);
        self.all.iter().filter(fits).cloned().collect()
    }

    fn step(&mut self, by: isize, count: usize) {
        let next = self.marked.saturating_add_signed(by).min(count.saturating_sub(1));
        (self.marked, self.has_moved) = (next, true);
    }

    pub(super) fn learn(&mut self, all: Vec<Clip>) {
        self.small.retain(|(place, _)| all.iter().any(|clip| clip.place == *place));
        (self.all, self.is_known) = (all, true);
        self.marked = self.marked.min(self.found().len().saturating_sub(1));
    }

    /// One that cannot be shown is known too, so that nobody reads it again.
    fn know_small(&mut self, place: Place, small: Option<Small>) {
        if self.small.iter().all(|(known, _)| *known != place) {
            self.small.push((place, small));
        }
    }
}

impl Shell {
    pub(super) fn begin_clips(&mut self) {
        let clips = &mut self.clips;
        (clips.search, clips.marked, clips.field) = (String::new(), 0, None);
        clips.is_off = kept("clipboard").is_some_and(|text| text.trim() == "off");
        self.read_clips();
    }

    fn read_clips(&self) {
        self.worker.ask("clips", clips::all, |shell, all| {
            shell.clips.learn(all);
            shell.read_small_clips();
        });
    }

    /// The pictures come one after the other, so that the first ones are there at once.
    fn read_small_clips(&self) {
        let is_new = |place: &&Place| self.clips.small.iter().all(|(known, _)| known != *place);
        let pictures = self.clips.all.iter().filter(|clip| matches!(clip.what, What::Picture(_)));
        let places: Vec<Place> =
            pictures.take(PICTURES).map(|clip| &clip.place).filter(is_new).cloned().collect();
        if places.is_empty() {
            return;
        }
        let teller = self.worker.teller();
        self.worker.tell("small clips", move || {
            for place in places {
                let small = clips::small(&place);
                if !teller.tell(move |shell| shell.clips.know_small(place, small)) {
                    return;
                }
            }
        });
    }

    fn do_with_clip(&mut self, clip: &Clip, deed: Deed) {
        let (place, is_kept) = (clip.place.clone(), clip.is_kept());
        if deed == Deed::Copy {
            self.open = None;
        }
        let work = move || {
            let done = match deed {
                Deed::Copy => clips::copy(&place),
                Deed::Keep if is_kept => clips::let_go(&place),
                Deed::Keep => clips::keep(&place),
                Deed::Remove => clips::remove(&place),
            };
            _ = done.inspect_err(|error| eprintln!("the clipboard: {error}"));
        };
        self.worker.change("clip deeds", work, |shell, ()| shell.read_clips());
    }

    pub(super) fn show_clips(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let color = ui.surface.text();
        let title = rect(area.min.x + 4.0, area.min.y, area.width() - 8.0, HEAD - 8.0);
        let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
        self.label(ui, title, self.say(Word::Copied), bold, color);

        let field = rect(area.min.x, area.min.y + HEAD, area.width(), ui.ctx.theme.control_height + 4.0);
        let entered = take_enter(ui, self.clips.field);
        let field = ui.at(Id::new("clip-search"), field, |ui| self.clip_field(ui)).inner;
        let found = self.clips.found();
        let mut chosen = None;
        if entered {
            chosen = found.get(self.clips.marked).cloned().map(|clip| (clip, Deed::Copy));
        }

        let has_foot = self.clips.all.iter().any(|clip| !clip.is_kept());
        let foot = if has_foot { FOOT + 6.0 } else { 0.0 };
        let list = Rect::from_min_max(
            vec2(area.min.x, field.rect.max.y + 10.0),
            vec2(area.max.x, area.max.y - foot),
        );
        if found.is_empty() {
            self.no_clips(ui, list);
        } else {
            chosen = self.list_clips(ui, list, &found).or(chosen);
        }
        if has_foot {
            self.clear_clips(ui, rect(area.min.x, area.max.y - FOOT + 2.0, area.width(), FOOT - 2.0));
        }
        if let Some((clip, deed)) = chosen {
            self.do_with_clip(&clip, deed);
        }
    }

    fn clip_field(&mut self, ui: &mut Ui) -> Response {
        let name = self.say(Word::Find);
        let id = ui.id().with(("field", name));
        keep_typing(ui, self.clips.field, id);
        if self.clips.field.is_none() || ui.ctx.focus() == Some(id) {
            let count = self.clips.found().len();
            for (key, by) in [(Key::Up, -1), (Key::Down, 1), (Key::PageUp, -6), (Key::PageDown, 6)] {
                while ui.ctx.input.take_key(key) {
                    self.clips.step(by, count);
                }
            }
        }
        let width = ui.available_width();
        let glass = std::mem::replace(&mut ui.surface.glass, true);
        let field =
            ui.add(TextField::new(name, &mut self.clips.search).search().width(width).max_length(200));
        ui.surface.glass = glass;
        self.clips.field = Some(field.id);
        if field.changed {
            (self.clips.marked, self.clips.has_moved) = (0, true);
        }
        field
    }

    /// Says why there is nothing, and turns it on where it is off.
    fn no_clips(&mut self, ui: &mut Ui, list: Rect) {
        if !self.clips.is_known {
            return;
        }
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let middle = list.center();
        ui.painter().icon(middle - vec2(0.0, 34.0), 44.0, icons::CLIPBOARD, quiet.fade(0.5));
        let note = Rect::from_center_size(middle + vec2(0.0, 14.0), vec2(list.width() - 60.0, 36.0));
        let style = TextStyle::new(13.0).max_lines(2);
        if !self.clips.search.trim().is_empty() {
            let text = self.say(Word::NothingFound);
            announce(ui, text);
            return write(ui, note, text, style, quiet, 0.5);
        }
        if !self.clips.is_off {
            return write(ui, note, undora_shared::words::Word::NothingCopied.say(), style, quiet, 0.5);
        }
        write(ui, note, self.say(Word::ClipboardNote), style, quiet, 0.5);
        let word = self.say(Word::ClipboardKept);
        let wide = (width_of(ui, word, &TextStyle::new(13.5), 340.0) + 40.0).max(120.0);
        let place = Rect::from_center_size(middle + vec2(0.0, 62.0), vec2(wide, 38.0));
        let (r, _) = tile(ui, "remember", place, false);
        named(ui, &r, word);
        label(ui, place.shrink(8.0), word, TextStyle::new(13.5).max_lines(1), color, 0.5);
        if r.clicked {
            self.change_setting("clipboard", "yes");
            self.clips.is_off = false;
        }
    }

    fn list_clips(&mut self, ui: &mut Ui, list: Rect, found: &[Clip]) -> Option<(Clip, Deed)> {
        let mut chosen = None;
        let has_moved = std::mem::take(&mut self.clips.has_moved);
        ui.at(Id::new("clips"), list, |ui| {
            ui.spacing = 0.0;
            let scroll = Scroll::vertical().height(list.height()).fade(FADE, FADE);
            if has_moved {
                let (top, now) = (LINE_HIGH * self.clips.marked as f32, scroll.offset(ui).y);
                let wanted = now.min(top).max(top + LINE_HIGH - list.height());
                if wanted != now {
                    scroll.scroll_to(ui, vec2(0.0, wanted));
                }
            }
            let mut top = list.min.y;
            scroll.show_rows(ui, LINE_HIGH, found.len(), |ui, rows| {
                let all = ui.allocate(vec2(ui.available_width(), LINE_HIGH * rows.len() as f32));
                top = all.min.y - LINE_HIGH * rows.start as f32;
                for (row, index) in rows.enumerate() {
                    let top = all.min.y + LINE_HIGH * row as f32;
                    let place = rect(all.min.x, top, all.width() - 12.0, LINE_HIGH - 2.0);
                    if let Some(deed) = self.show_clip(ui, place, index, &found[index]) {
                        chosen = Some((found[index].clone(), deed));
                    }
                }
            });
            show_rest(ui, list, top, LINE_HIGH * found.len() as f32);
        });
        chosen
    }

    fn show_clip(&mut self, ui: &mut Ui, place: Rect, index: usize, clip: &Clip) -> Option<Deed> {
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let line = self
            .turn(place, rect(place.min.x, place.min.y, place.width() - 2.0 * DEED - 4.0, place.height()));
        if self.clips.marked == index {
            let tint = self.tint();
            ui.painter().fill(place, 12.0, tint);
        }
        let r = spot(ui, ("clip", index), line, false);
        named(ui, &r, clip.text());
        if self.clips.marked == index {
            told::is_at(ui, r.id);
        }
        let sign = self.turn(line, rect(line.min.x + 6.0, line.min.y + 5.0, 44.0, 44.0));
        let small = self.clips.small.iter().find(|(known, _)| *known == clip.place).map(|(_, small)| small);
        let picture = small.and_then(|small| letter::small_picture(ui, small.as_ref()?));
        match (&clip.what, picture) {
            (_, Some(picture)) => ui.painter().image(sign, 8.0, picture),
            (What::Picture(_), None) => ui.painter().icon(sign.center(), 20.0, icons::PHOTO, quiet),
            (What::Text(_), None) => ui.painter().icon(sign.center(), 18.0, icons::DOCUMENT, quiet),
        }
        let text = self.turn(line, rect(line.min.x + 58.0, line.min.y, line.width() - 64.0, line.height()));
        self.write(ui, text, clip.text(), TextStyle::new(13.5).max_lines(2), color);

        let accent = ui.ctx.theme.accent;
        let (star, word) =
            if clip.is_kept() { (accent, Word::FromFavorites) } else { (quiet, Word::ToFavorites) };
        let star_icon = if clip.is_kept() { icons::STAR } else { icons::STAR_LINE };
        let mut chosen = r.clicked.then_some(Deed::Copy);
        let deeds = [(star_icon, star, word, Deed::Keep), (icons::TRASH, quiet, Word::Remove, Deed::Remove)];
        for (number, (icon, color, word, deed)) in deeds.into_iter().enumerate() {
            let left = place.max.x - DEED * (2 - number) as f32 - 2.0;
            let button =
                self.turn(place, rect(left, place.min.y + (place.height() - DEED) / 2.0, DEED, DEED));
            let r = spot(ui, ("clip deed", index, number), button, false);
            named(ui, &r, &format!("{}: {}", self.say(word), clip.text()));
            ui.painter().icon(button.center(), 17.0, icon, color);
            if r.clicked {
                chosen = Some(deed);
            }
        }
        chosen
    }

    /// Forgets all that was not marked to stay.
    fn clear_clips(&mut self, ui: &mut Ui, foot: Rect) {
        let quiet = ui.surface.secondary();
        let word = self.say(Word::ClearList);
        let style = TextStyle::new(12.5).max_lines(1);
        let wide = width_of(ui, word, &style, foot.width() - 60.0) + 48.0;
        let place = self.turn(foot, rect(foot.max.x - wide, foot.min.y, wide, foot.height()));
        let r = spot(ui, "forget", place, false);
        let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y, 18.0, place.height()));
        ui.painter().icon(sign.center(), 16.0, icons::TRASH, quiet);
        let text = self.turn(place, rect(place.min.x + 36.0, place.min.y, wide - 42.0, place.height()));
        self.write(ui, text, word, style, quiet);
        named(ui, &r, word);
        if r.clicked {
            self.clips.all.retain(Clip::is_kept);
            let work = || _ = clips::forget(false).inspect_err(|error| eprintln!("the clipboard: {error}"));
            self.worker.change("clip deeds", work, |shell, ()| shell.read_clips());
        }
    }
}

/// So many texts that were copied, for a test.
#[cfg(test)]
pub(super) fn some(count: usize) -> Vec<Clip> {
    (0..count).map(|number| tests::clip(number, &format!("Text {number}"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::input::Event;

    pub(super) fn clip(number: usize, text: &str) -> Clip {
        Clip { place: Place::Lately(format!("{number}\t{text}")), what: What::Text(text.to_string()) }
    }

    fn shell() -> Shell {
        let mut shell = told::tests::desktop();
        shell.open = Some(View::Clips);
        let mut all = vec![Clip { place: Place::Kept("00".into()), what: What::Text("Kept address".into()) }];
        all.extend(some(30));
        shell.clips.learn(all);
        shell
    }

    /// Presses keys, and gives what was marked then.
    fn press(shell: &mut Shell, keys: &[Key]) -> usize {
        let mut ctx = Context::default();
        super::super::tests::frame(shell, &mut ctx, View::Clips, Vec::new());
        for key in keys {
            super::super::tests::frame(shell, &mut ctx, View::Clips, vec![Event::Key(*key)]);
        }
        shell.clips.marked
    }

    #[test]
    fn the_search_finds_without_capitals() {
        let mut shell = shell();
        shell.clips.search = " text 1 ".to_string();
        assert_eq!(shell.clips.found()[0].text(), "Text 1");
        shell.clips.search = "ADDRESS".to_string();
        assert_eq!(shell.clips.found()[0].text(), "Kept address");
    }

    #[test]
    fn the_arrows_stay_in_the_list() {
        assert_eq!(press(&mut shell(), &[Key::Up]), 0);
        assert_eq!(press(&mut shell(), &[Key::Down, Key::Down, Key::Up]), 1);
        assert_eq!(press(&mut shell(), &[Key::PageDown; 9]), 30);
        // The list became shorter meanwhile.
        let mut short = shell();
        press(&mut short, &[Key::PageDown; 9]);
        short.clips.learn(vec![clip(1, "one")]);
        assert_eq!(short.clips.marked, 0);
        short.clips.learn(Vec::new());
        assert_eq!(press(&mut short, &[Key::Down, Key::Enter]), 0);
        assert_eq!(short.open, Some(View::Clips));
    }

    #[test]
    fn everything_can_be_heard() {
        let mut shell = shell();
        shell.clips.all.truncate(4);
        let parts = told::tests::go_through(&mut shell, View::Clips);
        for name in ["Text 1", "Add to favorites: Text 1", "Remove: Text 1", "Clear this list"] {
            assert!(told::tests::has(&parts, Role::Button, name), "{name}: {parts:?}");
        }
        assert!(told::tests::has(&parts, Role::Button, "Remove from favorites: Kept address"));
        // Where nothing is remembered, one button changes that.
        shell.clips.learn(Vec::new());
        shell.clips.is_off = true;
        let parts = told::tests::go_through(&mut shell, View::Clips);
        assert!(told::tests::has(&parts, Role::Button, "Remember what was copied"), "{parts:?}");
    }

    #[test]
    fn space_presses_what_the_tab_key_has_reached() {
        let mut shell = shell();
        let mut ctx = Context::default();
        super::super::tests::frame(&mut shell, &mut ctx, View::Clips, Vec::new());
        super::super::tests::frame(&mut shell, &mut ctx, View::Clips, vec![Event::Key(Key::Tab)]);
        assert!(ctx.focus() != shell.clips.field);
        let space = vec![Event::Key(Key::Space), Event::Text(" ".into())];
        super::super::tests::frame(&mut shell, &mut ctx, View::Clips, space);
        // It was copied, and nothing was typed.
        assert_eq!((shell.clips.search.as_str(), shell.open), ("", None));
    }
}
