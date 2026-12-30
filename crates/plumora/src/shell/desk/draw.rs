//! How the icons on the desktop look.

use super::*;
use alovira::access::AccessRequest;

/// The memory of the interface for their pictures.
const PICTURES: &str = "icons";

/// How large the sign of a link is, or of what cannot be read.
const SIGN: f32 = 18.0;

/// How dark the shadow of a name is close to its letters, and further away.
pub(super) const SHADOWS: [(f32, f32); 2] = [(2.2, 0.16), (1.1, 0.55)];
pub(super) const SHADOW: Color = Color::hex(0x120F22);

/// The picture of a file, with the time of that file, and with its size if it could be read.
#[derive(Clone)]
struct Picture {
    path: PathBuf,
    since: Option<SystemTime>,
    /// How large it had to be.
    wanted: u32,
    image: Option<(ImageId, Vec2)>,
}

impl Shell {
    pub(in crate::shell) fn show_icons(&mut self, ui: &mut Ui) {
        self.use_icon_keys(ui);
        let screen = ui.ctx.screen();
        // The view is only as wide as it has to be, and stands at the right where the language starts there.
        let shift = -self.in_room(Vec2::ZERO, screen.width() as u32).x;
        let in_room = |at: Vec2| vec2(at.x - shift, at.y);
        // A finger that rests on the free desktop asks what can be done there.
        let id = ui.name("desktop");
        let ground = ui.interact(id, screen, Sense::Click);
        let pointer = ui.ctx.input.pointer.map(in_room);
        self.follow_ground(ui, pointer, ground.secondary_clicked);

        let mut pictures: Vec<Picture> = ui.ctx.get(Id::new(PICTURES));
        let mut used = Vec::new();
        for index in 0..self.desk.items.len() {
            let Some(cell) = self.desk.places.get(index).copied().flatten() else { continue };
            let item = self.desk.items[index].clone();
            let place = moved_by(self.cell_place(cell).shrink(2.0), shift);
            let id = ui.name(&item.key);
            let is_wanted = ui.ctx.take_access(id, |asked| matches!(asked, AccessRequest::Click)).is_some();
            let r = ui.interact(id, place, Sense::Drag);
            let at = in_room(r.pointer.unwrap_or(r.rect.center()));
            let is_moved = self.follow_hand(ui, &item, &r, at) || self.is_carried(&item.key);
            let is_chosen = self.is_chosen(&item.key);
            let strength = match is_chosen {
                _ if self.is_target(&item, cell) => 1.0,
                true => 0.8,
                false if r.hovered && !is_moved => 0.35,
                false => 0.0,
            };
            let strength = ui.ctx.animate(id.with("light"), strength, Motion::SMOOTH);
            if strength > 0.0 {
                let color = if r.hovered && strength < 0.36 { Color::WHITE } else { ui.ctx.theme.accent };
                ui.painter().fill(place, 10.0, color.fade(strength * 0.5));
            }
            // Which one the keys are for can only be seen if it is not the only one.
            let is_at = self.desk.selected.as_ref() == Some(&item.key);
            if is_at && self.desk.has_keyboard && self.desk.chosen.len() != 1 {
                let accent = ui.ctx.theme.accent;
                ui.painter().stroke(place, 10.0, 2.0, accent);
            }
            let name = self.name_of_item(&item);
            told::tell(ui, (id, place), Role::ListItem, &name, |node| node.selected(is_chosen));
            if is_at {
                told::is_at(ui, id);
            }
            if is_wanted {
                self.choose_only(&item.key);
                self.open_item(&item, at);
            }
            let picture = self.image_of(ui, &mut pictures, &item);
            used.extend(picture.map(|(image, _)| image));
            let is_cut = self.desk.clip.is_cut && self.desk.clip.paths.contains(&item.path);
            let strength = if is_moved {
                0.35
            } else if is_cut {
                0.5
            } else {
                1.0
            };
            ui.faded(strength, |ui| self.draw_icon(ui, &item, picture, place));
        }
        self.draw_moved(ui, &mut pictures, shift);
        if let Some(band) = self.desk.band.as_ref().filter(|band| band.moves) {
            let (place, accent) = (moved_by(band.place(), shift), ui.ctx.theme.accent);
            ui.painter().fill(place, 6.0, accent.fade(0.18));
            ui.painter().stroke(place, 6.0, 1.5, accent.fade(0.8));
        }
        pictures.retain(|picture| match picture.image {
            Some((image, _)) if !used.contains(&image) => {
                ui.ctx.remove_image(image);
                false
            }
            Some(_) => true,
            // One that cannot be shown is not read again as long as its icon is there.
            None => self.desk.items.iter().any(|item| item.picture.as_ref() == Some(&picture.path)),
        });
        ui.ctx.set(Id::new(PICTURES), pictures);
    }

    /// What is in the hand is above all others. Those that go with it stand around it as they did before.
    fn draw_moved(&self, ui: &mut Ui, pictures: &mut Vec<Picture>, shift: f32) {
        let Some(held) = self.desk.held.as_ref().filter(|held| held.moves) else { return };
        let is_moved = |key: &str| key == held.key || self.is_chosen(&held.key) && self.is_chosen(key);
        let cell_of = |key: &str| {
            let index = self.desk.items.iter().position(|item| item.key == key)?;
            self.desk.places.get(index).copied().flatten()
        };
        let Some(from) = cell_of(&held.key).map(|cell| self.cell_place(cell).center()) else { return };
        for item in self.desk.items.iter().filter(|item| is_moved(&item.key)) {
            let Some(cell) = cell_of(&item.key) else { continue };
            let middle = held.at + self.cell_place(cell).center() - from + vec2(shift, 0.0);
            let place = Rect::from_center_size(middle, self.cell_size() - Vec2::splat(4.0));
            let picture = self.image_of(ui, pictures, item);
            ui.faded(0.85, |ui| self.draw_icon(ui, item, picture, place));
        }
    }

    fn draw_icon(&self, ui: &mut Ui, item: &Item, picture: Option<(ImageId, Vec2)>, place: Rect) {
        let size = self.picture_size();
        let frame = rect(place.center().x - size / 2.0, place.min.y + 6.0, size, size);
        if let Some((image, shape)) = picture {
            // A small picture of a file is not always a square.
            let fitting = shape * (size / shape.x.max(shape.y).max(1.0));
            ui.painter().image(Rect::from_center_size(frame.center(), fitting), 0.0, image);
        }
        let link = if item.is_lost { icons::LINK_OFF } else { icons::ARROW_UP_RIGHT };
        let signs = [(item.is_link, link), (item.is_closed, icons::LOCK)];
        let signs = signs.into_iter().filter(|(is_there, _)| *is_there);
        for (index, (_, icon)) in signs.enumerate() {
            let left = frame.min.x - 3.0 + index as f32 * (SIGN + 2.0);
            let sign = self.turn(frame, rect(left, frame.max.y - SIGN + 3.0, SIGN, SIGN));
            ui.painter().fill(sign, Corners::Capsule, clock::DARK_INK);
            ui.painter().fill(sign.shrink(1.0), Corners::Capsule, Color::WHITE);
            ui.painter().icon(sign.center(), SIGN - 6.0, icon, clock::DARK_INK);
        }
        let name = self.name_of_item(item);
        let text = rect(place.min.x + 2.0, frame.max.y + 4.0, place.width() - 4.0, 16.0);
        for (index, line) in two_lines(ui, &name, text.width()).iter().enumerate() {
            let place = rect(text.min.x, text.min.y + 16.0 * index as f32, text.width(), text.height());
            write_name(ui, place, line);
        }
    }

    /// The picture of an item, which is read again when its file has become another one.
    fn image_of(&self, ui: &mut Ui, pictures: &mut Vec<Picture>, item: &Item) -> Option<(ImageId, Vec2)> {
        let path = item.picture.as_ref()?;
        // Also on a fine screen.
        let wanted = self.picture_size() as u32 * 2;
        let is_same =
            |known: &&Picture| known.path == *path && known.since == item.since && known.wanted == wanted;
        if let Some(known) = pictures.iter().find(is_same) {
            return known.image;
        }
        let image = match read_png(path) {
            Ok(picture) => {
                let (width, height, pixels) = smaller(picture, wanted);
                let shape = vec2(width as f32, height as f32);
                ui.ctx.add_image(width, height, pixels).map(|image| (image, shape))
            }
            Err(error) => {
                eprintln!("{}: {error}", path.display());
                None
            }
        };
        pictures.push(Picture { path: path.clone(), since: item.since, wanted, image });
        image
    }
}

impl Shell {
    /// The picture that the hand carries to other programs: that of the first icon, with those of two more
    /// behind it if there are more. Its colors are as the compositor wants them, blue first.
    pub fn picture_to_carry(&self, files: &[PathBuf], scale: u32) -> Option<Pixels> {
        const STEP: u32 = 7;
        let item = |file: &PathBuf| self.desk.items.iter().find(|item| item.is_file() && item.path == *file);
        let size = self.picture_size() as u32 * scale;
        let files = files.iter().filter_map(item).filter_map(|item| item.picture.as_ref());
        let pictures: Vec<Pixels> = files.take(3).filter_map(|file| read_png(file).ok()).collect();
        let step = STEP * scale;
        let side = size + step * pictures.len().saturating_sub(1) as u32;
        let mut all = vec![0; (side * side * 4) as usize];
        for (index, picture) in pictures.into_iter().enumerate().rev() {
            let (width, height, pixels) = smaller(picture, size);
            let largest = width.max(height).max(1);
            // In the middle of its square.
            let (left, top) = ((largest - width) / 2, (largest - height) / 2);
            for (x, y) in (0..size).flat_map(|y| (0..size).map(move |x| (x, y))) {
                let (from_x, from_y) = (x * largest / size, y * largest / size);
                let (Some(from_x), Some(from_y)) = (from_x.checked_sub(left), from_y.checked_sub(top)) else {
                    continue;
                };
                if from_x >= width || from_y >= height {
                    continue;
                }
                let from = ((from_y * width + from_x) * 4) as usize;
                let by = index as u32 * step;
                let to = (((y + by) * side + x + by) * 4) as usize;
                let solid = u32::from(pixels[from + 3]) * 220 / 255;
                for (color, place) in [(2, 0), (1, 1), (0, 2), (3, 3)] {
                    let own = if color == 3 { 255 } else { u32::from(pixels[from + color]) };
                    let below = u32::from(all[to + place]);
                    all[to + place] = ((own * solid + below * (255 - solid)) / 255) as u8;
                }
            }
        }
        (side > 0).then_some((side, side, all))
    }
}

fn moved_by(place: Rect, by: f32) -> Rect {
    rect(place.min.x + by, place.min.y, place.width(), place.height())
}

/// White letters with a dark shadow around them: they can be read at a glance on every wallpaper, also on one
/// with many colors.
fn write_name(ui: &mut Ui, place: Rect, text: &str) {
    let mut line = |by: Vec2, color: Color| {
        let place = rect(place.min.x + by.x, place.min.y + by.y, place.width(), place.height());
        draw_text(ui, place, text, name_style(), color, 0.5);
    };
    for (far, strength) in SHADOWS {
        for step in 0..8 {
            let (down, right) = (step as f32 * std::f32::consts::TAU / 8.0).sin_cos();
            // The light comes from above.
            line(vec2(right * far, down * far + 0.4), SHADOW.fade(strength));
        }
    }
    line(Vec2::ZERO, Color::WHITE);
}

fn name_style() -> TextStyle {
    TextStyle::new(12.5).max_lines(1)
}

/// A long name goes on in a second line, and ends there with dots.
pub(super) fn two_lines(ui: &mut Ui, name: &str, width: f32) -> Vec<String> {
    let layout = ui.ctx.text.layout(name, &name_style().max_lines(0), Some(width));
    if layout.lines.len() < 2 {
        return vec![name.to_string()];
    }
    let mut letters = name.char_indices().map(|(index, _)| index);
    let second = letters.find(|index| layout.line_of(*index) > 0).unwrap_or(name.len());
    let (first, rest) = name.split_at(second);
    [first, rest].iter().map(|line| line.trim().to_string()).filter(|line| !line.is_empty()).collect()
}

pub type Pixels = (u32, u32, Vec<u8>);

/// Halves a picture as long as it stays larger than it has to be: hundreds of them need much memory.
pub(super) fn smaller((mut width, mut height, mut pixels): Pixels, wanted: u32) -> Pixels {
    while width.max(height) >= 2 * wanted && width.min(height) >= 2 {
        let (wide, high) = (width / 2, height / 2);
        let mut half = Vec::with_capacity((wide * high * 4) as usize);
        for (x, y) in (0..high).flat_map(|y| (0..wide).map(move |x| (x * 2, y * 2))) {
            let four = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
            let four = four.map(|(x, y)| ((y * width + x) * 4) as usize);
            let solid: u32 = four.iter().map(|at| u32::from(pixels[at + 3])).sum();
            for color in 0..3 {
                // What cannot be seen has no part in the color.
                let sum: u32 =
                    four.iter().map(|at| u32::from(pixels[at + color]) * u32::from(pixels[at + 3])).sum();
                half.push(sum.checked_div(solid).unwrap_or(0) as u8);
            }
            half.push((solid / 4) as u8);
        }
        (width, height, pixels) = (wide, high, half);
    }
    (width, height, pixels)
}

/// Takes the pictures out of the interface, which draws something else next.
pub fn forget_pictures(ctx: &mut Context) {
    let pictures: Vec<Picture> = ctx.get(Id::new(PICTURES));
    pictures.iter().filter_map(|picture| picture.image).for_each(|(image, _)| ctx.remove_image(image));
    ctx.set(Id::new(PICTURES), Vec::<Picture>::new());
}
