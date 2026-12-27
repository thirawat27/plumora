//! A frame with a picture, or with those of a folder one after the other.

use super::*;

/// How long each picture of a folder stays.
const EACH: Duration = Duration::from_secs(300);
/// More pictures than this are not drawn at once by anybody.
const SCALE: u32 = 2;

#[derive(Default)]
pub(super) struct Photo {
    path: PathBuf,
    size: (u32, u32),
    /// Which of the folder it is.
    index: usize,
    count: usize,
    picture: Option<Rc<(u32, u32, Vec<u8>)>>,
    is_asked: bool,
    pub(super) next: Option<Instant>,
    /// Changes with every picture.
    pub(super) turn: u32,
}

impl Shell {
    pub(super) fn draw_photo(&mut self, ui: &mut Ui, area: Rect, id: u32, path: &Path) {
        let is_ghost = id & GHOST != 0;
        let id = id & !GHOST;
        let size = (area.width() as u32 * SCALE, area.height() as u32 * SCALE);
        let photo = self.things.photos.entry(id).or_default();
        let is_due = photo.next.is_some_and(|due| due <= Instant::now());
        if photo.path != path || photo.size != size || is_due {
            if is_due {
                photo.index += 1;
            }
            (photo.path, photo.size, photo.next) = (path.to_path_buf(), size, None);
            self.ask_photo(id);
        }
        let Some(photo) = self.things.photos.get(&id) else { return };
        if let Some(picture) = photo.picture.clone() {
            if let Some(image) = image_of(ui, &format!("photo {id}"), &picture) {
                ui.painter().image(area, CORNERS, image);
            }
        } else if photo.is_asked {
            // Nothing for the moment in which it is read.
        } else {
            let sign = Rect::from_center_size(area.center() - vec2(0.0, 14.0), Vec2::splat(56.0));
            show_drawing(ui, sign, "pictures");
            let line = rect(area.min.x + 12.0, sign.max.y + 6.0, area.width() - 24.0, 22.0);
            let quiet = ui.surface.secondary();
            label(ui, line, self.say(Word::OwnPicture), TextStyle::new(13.0).max_lines(1), quiet, 0.5);
        }
        told(ui, Id::new("photo"), Role::Image, area, self.say(Word::PhotoFrame));
        if is_ghost {
            return;
        }
        // The next one, for whoever does not want to wait.
        if photo.count > 1 && ui.ctx.input.pointer.is_some_and(|at| area.contains(at)) {
            let button = self.turn(area, rect(area.max.x - 42.0, area.max.y - 42.0, 32.0, 32.0));
            ui.painter().fill(button, 10.0, Color::BLACK.fade(0.45));
            let r = spot(ui, "next", button, false);
            let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
            ui.painter().icon(button.center(), 17.0, way, Color::WHITE);
            if r.clicked {
                self.things.photos.entry(id).or_default().index += 1;
                self.ask_photo(id);
            }
        }
    }

    fn ask_photo(&mut self, id: u32) {
        let Some(photo) = self.things.photos.get_mut(&id) else { return };
        photo.is_asked = true;
        let (path, size, index) = (photo.path.clone(), photo.size, photo.index);
        let read = move || {
            let all = things::photos(&path);
            // One that cannot be read does not hold up the others.
            let tries = (0..all.len().min(5)).map(|more| (index + more) % all.len());
            let found = tries.into_iter().find_map(|at| Some((at, paper::photo(&all[at], size)?)));
            (path, all.len(), found)
        };
        self.worker.ask(&format!("photo {id}"), read, move |shell, (path, count, found)| {
            let Some(photo) = shell.things.photos.get_mut(&id).filter(|photo| photo.path == path) else {
                return;
            };
            (photo.is_asked, photo.count) = (false, count);
            photo.next = (count > 1).then(|| Instant::now() + EACH);
            photo.picture = found.map(|(index, picture)| {
                photo.index = index;
                Rc::new(picture)
            });
            photo.turn += 1;
        });
    }
}
