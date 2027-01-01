//! Where everything of the panel is.

use alovira::{Rect, Vec2, rect};

pub const WIDE: f32 = 300.0;
/// Between the panel and the edges of the screen.
pub const AROUND: f32 = 12.0;
pub const PAD: f32 = 14.0;
pub const HEAD: f32 = 60.0;
pub const ROW: f32 = 56.0;
pub const FOOT: f32 = 54.0;
/// Of the panel while nothing lies on it.
const EMPTY: f32 = 130.0;

#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub panel: Rect,
    pub is_mirrored: bool,
}

impl Sheet {
    /// In the middle of the edge, and as high as it has to be or as there is room.
    pub fn new(all: Rect, rows: usize, is_mirrored: bool) -> Self {
        let inner = if rows == 0 { EMPTY } else { rows as f32 * ROW + FOOT };
        let high = (HEAD + inner + PAD * 0.5).min(all.height() - 2.0 * AROUND).max(1.0).round();
        let wide = (all.width() - 2.0 * AROUND).clamp(1.0, WIDE);
        let top = (all.center().y - high / 2.0).round();
        Self { panel: rect(all.min.x + AROUND, top, wide, high), is_mirrored }
    }

    /// So far from where one begins to read.
    pub fn along(&self, within: Rect, start: f32, top: f32, size: Vec2) -> Rect {
        let left = if self.is_mirrored { within.max.x - start - size.x } else { within.min.x + start };
        rect(left, within.min.y + top, size.x, size.y)
    }

    pub fn list(&self) -> Rect {
        let panel = self.panel;
        let high = (panel.height() - HEAD - FOOT).max(1.0);
        rect(panel.min.x + PAD, panel.min.y + HEAD, panel.width() - 2.0 * PAD, high)
    }
}
