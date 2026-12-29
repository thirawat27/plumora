//! What a person can choose among fonts and among the themes of others, and what it looks like.

use super::lists::{Choice, Look};
use super::*;
use crate::letters::samples;
use crate::themes;

/// For the font of the interface, of titles, of documents and of code.
const FONTS: [Act; 4] = [Act::Font, Act::TitleFont, Act::DocumentFont, Act::CodeFont];
/// Letters that are easily taken for each other, and signs that code has.
const CODE: &str = "0Oo 1lI| {} [] => != ;";
/// For a font without the letters of the person.
const LATIN: &str = "AaBbCc 123";
/// Under this name the interface remembers the pictures of the samples, and how many at most.
const PICTURES: &str = "samples";
const MOST: usize = 48;

pub(super) fn is_font_list(act: Act) -> bool {
    FONTS.contains(&act)
}

pub(super) fn kind_of(act: Act) -> Option<Kind> {
    match act {
        Act::IconTheme => Some(Kind::Icons),
        Act::PointerTheme => Some(Kind::Pointers),
        Act::ProgramTheme => Some(Kind::Programs),
        _ => None,
    }
}

impl Shell {
    // ---- Fonts

    fn families(&self, act: Act) -> impl Iterator<Item = &Family> {
        self.settings.fonts.iter().filter(move |family| act != Act::CodeFont || family.is_even)
    }

    fn font_of(&self, act: Act) -> &str {
        match act {
            Act::TitleFont => &self.style.font_title,
            Act::DocumentFont => &self.style.font_document,
            Act::CodeFont => &self.style.font_code,
            _ => &self.style.font,
        }
    }

    /// The way to the list, with what is chosen.
    pub(super) fn font_row(&self, act: Act) -> Option<Row> {
        let now = self.font_of(act);
        let now = if now.is_empty() { self.name(Word::LikeInterface) } else { now.to_string() };
        Some(Row::List(self.name(about_of(act)?.word), now, act))
    }

    pub(super) fn font_offers(&self, act: Act) -> Vec<Choice> {
        let now = self.font_of(act);
        let like =
            (act == Act::TitleFont).then(|| Choice::new(self.name(Word::LikeInterface), now.is_empty()));
        let families = self.families(act).map(|family| {
            let look = Look::Sample { fits: family.fits };
            Choice::new(family.name.clone(), family.name == now).with(look, "")
        });
        like.into_iter().chain(families).collect()
    }

    pub(super) fn choose_font(&mut self, act: Act, index: usize) {
        let index = if act == Act::TitleFont { index.checked_sub(1) } else { Some(index) };
        let name = index.and_then(|index| self.families(act).nth(index)).map(|family| family.name.clone());
        match (act, name) {
            (Act::TitleFont, name) => self.style.font_title = name.unwrap_or_default(),
            (Act::DocumentFont, Some(name)) => self.style.font_document = name,
            (Act::CodeFont, Some(name)) => self.style.font_code = name,
            (Act::Font, Some(name)) => self.style.font = name,
            _ => return,
        }
        self.later(act);
    }

    /// Writes a line with the font at the end of a row. One that is not drawn yet is wished for.
    pub(super) fn show_sample(&self, ui: &mut Ui, place: Rect, name: &str) {
        let Some(sample) = self.settings.samples.get(name) else { return };
        let Some(sample) = sample else { return };
        let mut known: Vec<(String, ImageId)> = ui.ctx.get(Id::new(PICTURES));
        let image = match known.iter().find(|(known, _)| known == name) {
            Some((_, image)) => *image,
            None => {
                let (width, height) = sample.size;
                let Some(image) = ui.ctx.add_image(width, height, sample.pixels.clone()) else { return };
                known.push((name.to_string(), image));
                ui.ctx.set(Id::new(PICTURES), known);
                image
            }
        };
        let (wide, high) = sample.size();
        let width = wide.min(place.width());
        let line = rect(place.max.x - width, place.center().y - high / 2.0, width, high);
        let color = ui.surface.secondary();
        let part = rect(0.0, 0.0, width / wide, 1.0);
        ui.painter().image_part(self.turn(place, line), 0.0, image, part, color);
    }

    /// Asks for the lines that can be seen and are not drawn yet, and lets go those that are far away.
    pub(super) fn follow_samples(&mut self, ui: &mut Ui, act: Act, seen: &[(String, bool)]) {
        let known: Vec<(String, ImageId)> = ui.ctx.get(Id::new(PICTURES));
        let is_seen = |name: &String| seen.iter().any(|(seen, _)| seen == name);
        if known.len() > MOST || (seen.is_empty() && !known.is_empty()) {
            let (stay, go): (Vec<_>, Vec<_>) = known.into_iter().partition(|(name, _)| is_seen(name));
            go.into_iter().for_each(|(_, image)| ui.ctx.remove_image(image));
            ui.ctx.set(Id::new(PICTURES), stay);
            self.settings.samples.retain(|name, _| is_seen(name));
        }
        let missing = seen.iter().filter(|(name, _)| !self.settings.samples.contains_key(name));
        let now = Now::read().date(dates::FULL, &self.language);
        let text = |fits: bool| {
            if act == Act::CodeFont {
                CODE
            } else if fits {
                &now
            } else {
                LATIN
            }
        };
        let wanted: Vec<_> = missing.map(|(name, fits)| (name.clone(), text(*fits).to_string())).collect();
        if wanted.is_empty() || self.worker.is_busy("samples") {
            return;
        }
        self.worker.ask(
            "samples",
            move || samples(&wanted),
            move |shell, samples| {
                // Meanwhile another list can be open, in which the lines say something else.
                if shell.settings.list == Some(act) {
                    shell.settings.samples.extend(samples);
                }
            },
        );
    }

    // ---- Themes

    fn theme_of(&self, kind: Kind) -> &str {
        match kind {
            Kind::Icons => &self.style.icon_theme,
            Kind::Pointers => &self.style.pointer_theme,
            Kind::Programs => &self.style.program_theme,
        }
    }

    pub(super) fn theme_row(&self, act: Act) -> Option<Row> {
        let now = self.theme_of(kind_of(act)?);
        let now = if now.is_empty() { "Plumora" } else { now };
        Some(Row::List(self.name(about_of(act)?.word), now.to_string(), act))
    }

    fn themes_of(&self, kind: Kind) -> &[Theme] {
        let all = self.settings.themes.iter().find(|(known, _)| *known == kind);
        all.map_or(&[], |(_, themes)| themes)
    }

    /// Ours, and those of others behind it.
    pub(super) fn theme_offers(&self, kind: Kind) -> Vec<Choice> {
        let now = self.theme_of(kind);
        let ours = match kind {
            Kind::Icons => Look::Drawing("files"),
            Kind::Pointers => Look::Drawing("mouse"),
            Kind::Programs => Look::Colors([0xFBFBFC, 0xFFFFFF, 0x26272C, self.style.accent]),
        };
        let ours = Choice::new("Plumora".to_string(), now.is_empty()).with(ours, "");
        let others = self.themes_of(kind).iter().map(|theme| {
            let look = match &theme.look {
                themes::Look::Picture(path) => Look::Program(Some(path.clone())),
                themes::Look::Colors(colors) => Look::Colors(*colors),
                themes::Look::Unknown => Look::Program(None),
            };
            Choice::new(theme.name.clone(), theme.name == now).with(look, "")
        });
        std::iter::once(ours).chain(others).collect()
    }

    pub(super) fn choose_theme(&mut self, act: Act, kind: Kind, index: usize) {
        let theme = index.checked_sub(1).and_then(|index| self.themes_of(kind).get(index));
        let name = theme.map(|theme| theme.name.clone()).unwrap_or_default();
        match kind {
            Kind::Icons => self.style.icon_theme = name,
            Kind::Pointers => self.style.pointer_theme = name,
            Kind::Programs => self.style.program_theme = name,
        }
        self.later(act);
    }

    /// Looks for the themes that a page offers, and draws them small.
    pub(super) fn find_themes(&mut self, kinds: &'static [Kind]) {
        let find = move || kinds.iter().map(|kind| (*kind, kind.all())).collect::<Vec<_>>();
        self.worker.ask("themes", find, |shell, found| {
            for (kind, themes) in found {
                if shell.themes_of(kind) != themes {
                    shell.settings.themes.retain(|(known, _)| *known != kind);
                    shell.settings.themes.push((kind, themes));
                    shell.settings.listed = None;
                }
            }
        });
    }

    /// The programs and our own views take the icons and the look that were chosen.
    pub(super) fn tell_themes(&mut self) {
        look::tell_icons(self.dark, &self.style);
        look::tell_accent(&self.style, self.dark);
        self.follow_themes();
    }

    /// Our own views show other icons if the theme has changed, or its form for the light.
    pub(in crate::shell) fn follow_themes(&mut self) {
        let now = Kind::Icons.form(&self.style.icon_theme, self.dark).unwrap_or_default();
        if self.settings.icons_now.as_ref() == Some(&now) {
            return;
        }
        let is_first = self.settings.icons_now.replace(now).is_none();
        if !(is_first && self.style.icon_theme.is_empty()) {
            self.read_apps();
            self.read_icons();
        }
    }

    /// Takes the themes out of an archive. The list in which they stand opens then.
    pub fn add_theme(&mut self, archive: &str) {
        let archive = PathBuf::from(archive);
        let add = move || themes::add(&archive).map_err(|error| (archive, error));
        self.worker.change("add theme", add, |shell, added| match added {
            Ok(added) => {
                let Some((kind, _)) = added.first() else { return };
                let (page, act) = match kind {
                    Kind::Icons => (Page::Look, Act::IconTheme),
                    Kind::Programs => (Page::Look, Act::ProgramTheme),
                    Kind::Pointers => (Page::Mouse, Act::PointerTheme),
                };
                shell.show_settings(page);
                shell.settings.list = Some(act);
            }
            Err((archive, error)) => shell.tell_not_added(&archive, &error),
        });
    }

    /// Says why nothing came out of a file.
    pub(super) fn tell_not_added(&self, archive: &Path, error: &std::io::Error) {
        eprintln!("{}: {error}", archive.display());
        // Then the error is the name of the program that opens such a file.
        let lacks = ["gzip", "xz", "zstd", "bzip2"].into_iter().find(|name| error.to_string() == *name);
        let name = archive.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let (title, text) = match lacks {
            Some(program) => (program.to_string(), Word::Missing),
            None => (name, Word::NotAdded),
        };
        run(&["notify-send", "--app-name=undora", "--icon=dialog-warning", "--", &title, self.say(text)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family(name: &str, fits: bool, is_even: bool) -> Family {
        Family { name: name.to_string(), fits, is_even }
    }

    #[test]
    fn a_font_is_chosen_by_its_place_in_its_own_list() {
        let mut shell = Shell::default();
        shell.settings.fonts =
            vec![family("A", true, false), family("B", true, true), family("C", false, true)];
        assert_eq!(shell.font_offers(Act::CodeFont).len(), 2);
        shell.choose_font(Act::CodeFont, 1);
        assert_eq!(shell.style.font_code, "C");
        // The first one for the titles is that of the interface.
        shell.choose_font(Act::TitleFont, 1);
        assert_eq!((shell.style.title_font(), shell.font_offers(Act::TitleFont).len()), ("A", 4));
        shell.choose_font(Act::TitleFont, 0);
        assert_eq!(shell.style.title_font(), shell.style.font);
        shell.choose_font(Act::Font, 99);
        assert_eq!(shell.style.font, Style::default().font);
    }

    #[test]
    fn ours_is_always_there_to_go_back() {
        let mut shell = Shell::default();
        let theme = Theme { name: "Fir".to_string(), look: themes::Look::Unknown };
        shell.settings.themes = vec![(Kind::Icons, vec![theme])];
        shell.choose_theme(Act::IconTheme, Kind::Icons, 1);
        assert_eq!(shell.style.icon_theme, "Fir");
        shell.choose_theme(Act::IconTheme, Kind::Icons, 0);
        assert_eq!(shell.style.icon_theme, "");
        assert_eq!(shell.theme_offers(Kind::Programs).len(), 1);
    }
}
