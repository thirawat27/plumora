//! The small parts from which the views are drawn.

use super::*;
use alovira::input::Key;
use std::borrow::Cow;

/// So much smaller a line may become before it is cut.
const SMALLEST: f32 = 0.8;

/// A place that can be clicked, and shows when the pointer is over it.
pub fn spot(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> Response {
    let mut r = pointer_spot(ui, name, place, on);
    ui.focusable(&r);
    ui.focus_ring(r.id, place, 12.0);
    told::tell_spot(ui, &mut r);
    r
}

/// The same for what the keyboard and a screen reader have in another way.
pub(super) fn pointer_spot(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> Response {
    let id = ui.name(name);
    let r = ui.interact(id, place, Sense::Click);
    if r.hovered {
        ui.ctx.set_cursor(Cursor::Hand);
    }
    let strength = if on || r.held {
        1.0
    } else if r.hovered {
        0.7
    } else {
        0.0
    };
    let strength = ui.ctx.animate(id.with("light"), strength, Motion::SMOOTH);
    let color = ui.surface.fill().fade(strength);
    ui.painter().fill(place, 12.0, color);
    r
}

/// A thin light line around what floats in the dark look, where the ground behind it can be as dark as itself.
/// In the light look the shadow is enough.
pub(super) fn rim(ui: &mut Ui, place: Rect, corners: impl Into<Corners>, dark: bool) {
    if dark {
        ui.painter().stroke(place.shrink(0.5), corners, 1.0, Color::WHITE.fade(0.2));
    }
}

/// A button of the panel, and the color of what stands on it. It has the accent when it is on.
pub(super) fn tile(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> (Response, Color) {
    let r = spot(ui, name, place, true);
    if !on {
        return (r, ui.surface.text());
    }
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, 12.0, accent);
    (r, accent.contrasting())
}

pub(super) fn show_icon(ui: &mut Ui, place: Rect, app: &App) {
    if let Some(icon) = app.icon.as_deref().and_then(|path| picture(ui, path)) {
        ui.painter().image(place, 0.0, icon);
    }
}

/// A picture of the system, which the package has drawn.
pub(super) fn show_drawing(ui: &mut Ui, place: Rect, name: &str) {
    if let Some(drawing) = picture(ui, &Path::new("/usr/share/plumora/pictures").join(format!("{name}.png")))
    {
        ui.painter().image(place, 0.0, drawing);
    }
}

/// A few letters in a circle, for what has no picture.
pub(super) fn show_letters(ui: &mut Ui, place: Rect, letters: &str, ground: Color) {
    ui.painter().fill(place, Corners::Capsule, ground);
    let size = if letters.chars().count() > 2 { 9.5 } else { 11.5 };
    let color = ui.surface.text();
    draw_text(ui, place, letters, TextStyle::new(size).weight(Weight::Bold).max_lines(1), color, 0.5);
}

/// Letters come back to a field from everywhere. It has the keyboard before it is there for the first time, because
/// somebody may have typed already.
pub(super) fn keep_typing(ui: &mut Ui, field: Option<Id>, id: Id) {
    // Space presses the button that the Tab key has reached.
    let is_press = ui.ctx.input.text == " " && is_at_button(ui, id);
    if field.is_none() || !ui.ctx.input.text.is_empty() && !is_press {
        ui.ctx.set_focus(Some(id));
    }
}

/// Whether Enter is for the field and its list. It also presses the button that the Tab key has reached.
pub(super) fn take_enter(ui: &mut Ui, field: Option<Id>) -> bool {
    !field.is_some_and(|field| is_at_button(ui, field)) && ui.ctx.input.take_key(Key::Enter)
}

/// Whether the Tab key has gone on from a field to something else.
fn is_at_button(ui: &Ui, field: Id) -> bool {
    ui.ctx.focus().is_some_and(|focus| focus != field && ui.ctx.shows_focus(focus))
}

/// So many pictures from files a view keeps: more than any shows at once.
const PICTURES: usize = 200;

/// The pictures of a view by their files, with when each was needed last.
type Pictures = Rc<RefCell<HashMap<PathBuf, (Option<ImageId>, u64)>>>;

/// The list of the pictures of a view. It is asked for with every frame: what nobody asks for is forgotten after some
/// minutes, and the pictures would stay in the memory of the graphics card without it.
pub(super) fn hold_pictures(ui: &mut Ui) -> Pictures {
    let id = Id::new("pictures");
    ui.ctx.try_get(id).unwrap_or_else(|| {
        let new = Pictures::default();
        ui.ctx.set(id, new.clone());
        new
    })
}

/// A picture from a file. It is read once for each view, because each has its own memory. The covers of music and the
/// pictures of messages are always others, so that the one goes that was not needed for the longest time.
pub fn picture(ui: &mut Ui, path: &Path) -> Option<ImageId> {
    let (all, now) = (hold_pictures(ui), ui.ctx.frame());
    let mut all = all.borrow_mut();
    if let Some((known, used)) = all.get_mut(path) {
        *used = now;
        return *known;
    }
    let oldest = all.iter().min_by_key(|(_, (_, used))| *used).map(|(path, _)| path.clone());
    // Never one of this frame.
    if let Some(oldest) = oldest.filter(|oldest| all.len() >= PICTURES && all[oldest].1 < now) {
        all.remove(&oldest)
            .and_then(|(image, _)| image)
            .into_iter()
            .for_each(|image| ui.ctx.remove_image(image));
    }
    let picture = match read_png(path) {
        Ok((width, height, pixels)) => ui.ctx.add_image(width, height, pixels),
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            None
        }
    };
    all.insert(path.to_path_buf(), (picture, now));
    picture
}

/// Text in the middle of a place: `side` is 0 at the left, 0.5 in the middle and 1 at the right.
pub fn write(ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color, side: f32) {
    told::tell_text(ui, place, text, &style);
    draw_text(ui, place, text, style, color, side);
}

/// The same for letters that are only a picture, of which a screen reader says nothing.
pub fn draw_text(ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color, side: f32) {
    // Without a width first: a line that is read from the right would stand at its end.
    let text = &with_its_number(text);
    let mut layout = ui.ctx.text.layout(text, &style, None);
    if layout.size.x > place.width() {
        layout = ui.ctx.text.layout(text, &style, Some(place.width()));
    }
    let free = place.size() - layout.size;
    ui.painter().text(place.min + vec2(free.x * side, free.y * 0.5), &layout, color);
}

/// The name of a button or a page, in the middle of a place or at one side of it. The words of some
/// languages are long: a little smaller, most of them are there to the end.
pub fn label(ui: &mut Ui, place: Rect, text: &str, mut style: TextStyle, color: Color, side: f32) {
    let width = ui.ctx.text.layout(text, &style, None).size.x;
    if width > place.width() {
        style.size = smaller(style.size, width, place.width()).unwrap_or(style.size);
    }
    write(ui, place, text, style, color, side);
}

/// The size at which a line that is this wide fits, unless it would be too small to read.
fn smaller(size: f32, width: f32, room: f32) -> Option<f32> {
    let fits = size * room / width * 0.99;
    (fits >= size * SMALLEST).then_some(fits)
}

/// How wide a line is, up to the most it may have. With a width, a line that is read from the right
/// would always be as wide as that.
pub fn width_of(ui: &mut Ui, text: &str, style: &TextStyle, most: f32) -> f32 {
    ui.ctx.text.layout(&with_its_number(text), style, None).size.x.min(most).ceil()
}

/// How wide each of some neighbours is that have so much room on average. All are alike where that is enough
/// for the longest; else a long one takes from the room that a short one does not need.
pub fn share_width(needs: &[f32], part: f32) -> Vec<f32> {
    if needs.iter().all(|need| *need <= part) {
        return vec![part; needs.len()];
    }
    let all: f32 = needs.iter().sum();
    let rest = part * needs.len() as f32 - all;
    let share =
        |need: &f32| if rest > 0.0 { need + rest / needs.len() as f32 } else { need + rest * need / all };
    needs.iter().map(share).collect()
}

/// Alovira leaves out a number at the start of a line that is read from the right, unless a mark for
/// the direction stands before it.
pub(super) fn with_its_number(text: &str) -> Cow<'_, str> {
    let is_right = |letter: char| ('\u{590}'..='\u{8FF}').contains(&letter) && !letter.is_numeric();
    if text.starts_with(|first: char| first.is_ascii_digit()) && text.contains(is_right) {
        Cow::Owned(format!("\u{200F}{text}"))
    } else {
        Cow::Borrowed(text)
    }
}

pub fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    decode_png(std::io::BufReader::new(std::fs::File::open(path)?), MOST)
}

/// How many bytes a picture from a file may need. Such a file can say that it is as large as it likes,
/// also that of a person at the login.
const MOST: usize = 64 << 20;

pub fn decode_png(
    source: impl std::io::BufRead + std::io::Seek,
    most: usize,
) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    let mut decoder = png::Decoder::new(source);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let mut pixels =
        vec![0; reader.output_buffer_size().filter(|size| *size <= most).ok_or("the picture is too large")?];
    let info = reader.next_frame(&mut pixels)?;
    pixels.truncate(info.buffer_size());
    match info.color_type {
        png::ColorType::Rgba => {}
        png::ColorType::GrayscaleAlpha => {
            pixels =
                pixels.as_chunks().0.iter().flat_map(|&[gray, alpha]| [gray, gray, gray, alpha]).collect();
        }
        other => return Err(format!("the picture has the colors {other:?}").into()),
    }
    Ok((info.width, info.height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_cannot_take_all_memory() {
        let picture = |side: u32| {
            let mut file = Vec::new();
            let mut writer = png::Encoder::new(&mut file, side, side).write_header().unwrap();
            writer.write_chunk(png::chunk::IDAT, &[]).unwrap();
            drop(writer);
            decode_png(std::io::Cursor::new(file), MOST).unwrap_err().to_string()
        };
        assert_eq!(picture(100_000), "the picture is too large");
        assert_ne!(picture(100), "the picture is too large");
    }

    #[test]
    fn a_line_becomes_smaller_before_it_is_cut() {
        assert!(smaller(12.0, 110.0, 100.0).is_some_and(|size| size < 12.0 * 100.0 / 110.0 && size > 10.0));
        assert_eq!(smaller(12.0, 200.0, 100.0), None);
        assert_eq!(smaller(12.0, 100.0, 0.0), None);
    }

    #[test]
    fn a_long_neighbour_takes_from_a_short_one() {
        assert_eq!(share_width(&[20.0, 50.0], 50.0), [50.0, 50.0]);
        assert_eq!(share_width(&[20.0, 70.0], 50.0), [25.0, 75.0]);
        assert_eq!(share_width(&[50.0, 150.0], 50.0), [25.0, 75.0]);
    }

    #[test]
    fn a_number_stays_at_the_start_of_a_line_read_from_the_right() {
        assert_eq!(with_its_number("26 ديسمبر 2026"), "\u{200F}26 ديسمبر 2026");
        for text in ["26 December 2026", "26 ธันวาคม 2569", "السبت، 26 ديسمبر", "19:49", "٢٦ ديسمبر", ""]
        {
            assert_eq!(with_its_number(text), text);
        }
    }

    #[test]
    fn a_view_keeps_only_the_pictures_that_were_needed_last() {
        let folder = std::env::temp_dir().join(format!("undora-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 1, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&[255; 4]).unwrap();
        let paths: Vec<PathBuf> =
            (0..PICTURES + 20).map(|number| folder.join(format!("{number}.png"))).collect();
        paths.iter().for_each(|path| std::fs::write(path, &file).unwrap());
        let mut ctx = Context::default();
        let size = alovira::context::Viewport::new(vec2(100.0, 100.0), 1.0);
        for path in &paths {
            ctx.run(size, 0.0, Vec::new(), |ctx| {
                Ui::root(ctx, |ui| {
                    // One is always there, and stays.
                    assert!(picture(ui, &paths[0]).is_some() && picture(ui, path).is_some());
                });
            });
        }
        ctx.run(size, 0.0, Vec::new(), |ctx| {
            Ui::root(ctx, |ui| {
                let all = hold_pictures(ui);
                let all = all.borrow();
                assert!(all.len() == PICTURES && all.contains_key(&paths[0]) && !all.contains_key(&paths[1]));
            });
        });
        std::fs::remove_dir_all(folder).unwrap();
    }
}
