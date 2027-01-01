//! Shows what somebody has drawn, on the screen and in the finished picture alike.

use alovira::{Color, Corners, Rect, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_base::Area;
use plumora_look::{Canvas, layout};

use crate::marks::{Mark, Shape};
use crate::picture::Picture;

/// A text is so much larger than a line is thick.
pub const LETTERS: f32 = 6.0;
const TEXT: TextStyle = TextStyle::new(24.0).weight(Weight::Semibold);
/// A marker is that much thicker than a line, and lets so much of its color through.
const MARKER: f32 = 5.0;
const THIN: f32 = 0.42;

/// Where the pixels of the picture are.
#[derive(Clone, Copy, Debug)]
pub struct Onto {
    /// Where the first one is.
    pub start: Vec2,
    /// How large one is.
    pub scale: f32,
}

impl Onto {
    pub fn point(self, pixel: Vec2) -> Vec2 {
        self.start + pixel * self.scale
    }

    pub fn pixel(self, point: Vec2) -> Vec2 {
        (point - self.start) * (1.0 / self.scale)
    }

    pub fn area(self, area: Area) -> Rect {
        let min = self.point(vec2(area.x as f32, area.y as f32));
        rect(min.x, min.y, area.width as f32 * self.scale, area.height as f32 * self.scale)
    }
}

pub fn color(color: [u8; 3]) -> Color {
    let [red, green, blue] = color.map(u32::from);
    Color::hex(red << 16 | green << 8 | blue)
}

pub fn draw(ui: &mut Ui, mark: &Mark, onto: Onto) {
    let ink = color(mark.color);
    let thick = mark.thick * onto.scale;
    match &mark.shape {
        Shape::Pen(points) => {
            let points: Vec<Vec2> = points.iter().map(|point| onto.point(*point)).collect();
            // One alone is a dot.
            for (from, to) in points.iter().zip(points.iter().skip(1).chain(points.last())) {
                ui.painter().line(*from, *to, thick, ink);
            }
        }
        Shape::Line(from, to) => ui.painter().line(onto.point(*from), onto.point(*to), thick, ink),
        Shape::Arrow(from, to) => {
            let (from, to) = (onto.point(*from), onto.point(*to));
            ui.painter().line(from, to, thick, ink);
            let long = from.distance(to).max(0.01);
            let back = (from - to) * ((4.5 * thick).min(0.7 * long) / long);
            for (sine, cosine) in [(0.5, 0.866), (-0.5, 0.866)] {
                let side = vec2(back.x * cosine - back.y * sine, back.x * sine + back.y * cosine);
                ui.painter().line(to, to + side, thick, ink);
            }
        }
        Shape::Box(one, other) => {
            let (one, other) = (onto.point(*one), onto.point(*other));
            let place = Rect::from_min_max(one.min(other), one.max(other)).expand(0.5 * thick);
            ui.painter().stroke(place, Corners::Round(1.6 * thick), thick, ink);
        }
        Shape::Marker(from, to) => {
            ui.painter().line(onto.point(*from), onto.point(*to), MARKER * thick, ink.fade(THIN));
        }
        Shape::Text(start, text) => {
            let text = layout(ui, text, &TEXT, None);
            ui.painter().text_scaled(onto.point(*start), &text, ink, thick * LETTERS / TEXT.size);
        }
        Shape::Hidden(hidden) => {
            let scale = ui.ctx.pixels_per_point();
            for (square, is) in hidden.squares() {
                // Without a seam between two of them.
                let place = onto.area(square).snap(scale);
                ui.painter().fill(place, Corners::Sharp, color(is));
            }
        }
    }
}

/// The part of a picture with all that was drawn on it. What is hidden is gone from its pixels.
pub fn finished(picture: &Picture, area: Area, marks: &[Mark], theme: alovira::Theme) -> Result<Picture, String> {
    let mut part = picture.cut(area);
    for mark in marks {
        if let Shape::Hidden(hidden) = &mark.shape {
            part.hide(hidden, area);
        }
    }
    let is_drawn = |mark: &&Mark| !matches!(mark.shape, Shape::Hidden(_));
    if marks.iter().any(|mark| is_drawn(&mark)) {
        let onto = Onto { start: vec2(-area.x as f32, -area.y as f32), scale: 1.0 };
        let over = Canvas::new(theme)?.draw(part.size, 1.0, |ui| {
            marks.iter().filter(is_drawn).for_each(|mark| draw(ui, mark, onto));
        });
        part.cover(&over.ok_or("the graphics card has failed")?);
    }
    Ok(part)
}
