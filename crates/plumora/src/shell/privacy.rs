//! Whoever uses the microphone, the camera or this computer from another one cannot do it unseen: a sign on
//! the bar, and the name of the program in the panel.

use super::*;

const LINE: f32 = 34.0;
const SIGN: f32 = 24.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Way {
    Hears,
    Sees,
    /// From another computer, with its keys and its pointer.
    Uses,
}

impl Way {
    const ALL: [Self; 3] = [Self::Hears, Self::Sees, Self::Uses];

    fn icon(self) -> Icon {
        match self {
            Self::Hears => icons::MICROPHONE,
            Self::Sees => icons::WEBCAM,
            Self::Uses => icons::DISPLAY,
        }
    }

    fn drawing(self) -> &'static str {
        match self {
            Self::Hears => "microphone",
            Self::Sees => "camera",
            Self::Uses => "display",
        }
    }
}

/// What a line in the panel says: the program, and what it does.
type Watcher = (String, Option<PathBuf>, Way);

impl Shell {
    /// What somebody does now.
    fn ways_of_watchers(&self) -> Vec<Way> {
        let is_there = |way: &Way| match way {
            Way::Uses => self.afar.guests > 0,
            _ => self.sound.ears().iter().any(|ear| ear.camera == (*way == Way::Sees)),
        };
        Way::ALL.into_iter().filter(is_there).collect()
    }

    /// The room for the sign on the bar.
    pub(super) fn width_of_watchers(&self) -> f32 {
        let signs = self.ways_of_watchers().len();
        if signs == 0 { 0.0 } else { signs as f32 * SIGN + 20.0 }
    }

    /// The sign on the bar. A click shows in the panel who it is.
    pub(super) fn show_watchers(&mut self, ui: &mut Ui, place: Rect) {
        let r = spot(ui, "watchers", place, false);
        if ui.ctx.accessibility() {
            let all: Vec<String> =
                self.watchers().iter().map(|(name, _, way)| self.words_of_watcher(name, *way)).collect();
            named(ui, &r, &all.join(", "));
        }
        let ground = Color::hex(0xC4500C);
        let pill = Rect::from_center_size(place.center(), vec2(place.width() - 4.0, 28.0));
        ui.painter().fill(pill, Corners::Capsule, ground);
        let ways = self.ways_of_watchers();
        let count = ways.len() as f32;
        // A bar at the side has less room for them.
        let wide = SIGN.min((pill.width() - 4.0) / count.max(1.0));
        let mut left = pill.center().x - wide * count / 2.0;
        for way in ways {
            let sign = self.turn(pill, rect(left, pill.min.y, wide, pill.height()));
            ui.painter().icon(sign.center(), 17.0, way.icon(), ground.contrasting());
            left += wide;
        }
        if r.clicked {
            self.toggle(View::Quick);
        }
    }

    /// Each program once for the microphone and once for the camera.
    fn watchers(&self) -> Vec<Watcher> {
        let mut found: Vec<Watcher> = Vec::new();
        for ear in self.sound.ears() {
            let app = self.app_with_sound(&ear.name, &ear.file);
            let name = app.map_or(&ear.name, |app| &app.name).clone();
            let name = if name.is_empty() { self.say(Word::Missing).to_string() } else { name };
            let way = if ear.camera { Way::Sees } else { Way::Hears };
            let watcher = (name, app.and_then(|app| app.icon.clone()), way);
            if !found.contains(&watcher) {
                found.push(watcher);
            }
        }
        // Nobody has more than a few at once, and the panel has no room for more.
        found.truncate(3);
        if self.afar.guests > 0 {
            found.insert(0, (String::new(), None, Way::Uses));
        }
        found
    }

    fn words_of_watcher(&self, name: &str, way: Way) -> String {
        let word = match way {
            Way::Hears => Word::UsesMicrophone,
            Way::Sees => Word::UsesCamera,
            Way::Uses => Word::UsedFromAfar,
        };
        self.say(word).replace("{}", name)
    }

    /// How much higher the panel is for them.
    pub(super) fn height_of_watchers(&self) -> f32 {
        match self.watchers().len() {
            0 => 0.0,
            count => count as f32 * LINE + 10.0,
        }
    }

    /// A line in the panel for each, below `top`.
    pub(super) fn show_who_watches(&mut self, ui: &mut Ui, area: Rect, top: f32) {
        let color = ui.surface.text();
        for (index, (name, icon, way)) in self.watchers().into_iter().enumerate() {
            let line = rect(area.min.x, top + 10.0 + LINE * index as f32, area.width(), LINE - 4.0);
            if line.max.y > area.max.y {
                break;
            }
            let r = spot(ui, ("watcher", index), line, true);
            let sign = self.turn(line, rect(line.min.x + 10.0, line.min.y + 5.0, 20.0, 20.0));
            match icon.as_deref().and_then(|icon| picture(ui, icon)) {
                Some(icon) => ui.painter().image(sign, 0.0, icon),
                None => show_drawing(ui, sign, way.drawing()),
            }
            let text = self.words_of_watcher(&name, way);
            let place = self.turn(line, rect(line.min.x + 40.0, line.min.y, line.width() - 76.0, LINE - 4.0));
            self.label(ui, place, &text, TextStyle::new(12.5).max_lines(1), color);
            let end = self.turn(line, rect(line.max.x - 30.0, line.min.y, 20.0, LINE - 4.0));
            ui.painter().icon(end.center(), 16.0, way.icon(), Color::hex(0xE0662B));
            if r.clicked {
                // Where a program can be made silent, or somebody sent away.
                let is_afar = way == Way::Uses;
                self.show_settings(if is_afar { settings::Page::Remote } else { settings::Page::Sound });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::pipes::{Ear, Sounds};

    #[test]
    fn everybody_who_hears_or_sees_is_named_once() {
        let mut shell = Shell { language: Language::new(0), ..Default::default() };
        assert_eq!((shell.width_of_watchers(), shell.height_of_watchers()), (0.0, 0.0));
        let ear = |name: &str, file: &str, camera| Ear { name: name.into(), file: file.into(), camera };
        let ears =
            vec![ear("Call", "a", false), ear("Call", "b", false), ear("Call", "a", true), ear("", "", true)];
        shell.sound.now = Sounds { there: true, ears, ..Default::default() };
        let names: Vec<_> = shell.watchers().into_iter().map(|(name, _, way)| (name, way)).collect();
        assert_eq!(
            names,
            [("Call".into(), Way::Hears), ("Call".into(), Way::Sees), ("Not available".into(), Way::Sees)]
        );
        assert_eq!(shell.width_of_watchers(), 68.0);
        // Somebody from another computer stands first, whoever else there is.
        shell.set_guests(2);
        assert_eq!((shell.watchers().len(), shell.watchers()[0].2), (4, Way::Uses));
        assert_eq!(shell.width_of_watchers(), 92.0);
    }
}
