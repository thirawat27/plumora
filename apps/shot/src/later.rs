//! Counts the seconds until the picture is taken. The rest of the screen can be used meanwhile.

use std::time::{Duration, Instant};

use alovira::{Icon, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Desktop, Program, button, layout, panel, rise};

const NUMBER: TextStyle = TextStyle::new(22.0).weight(Weight::Bold).max_lines(1);
const SIZE: (u32, u32) = (150, 76);

pub struct Later {
    screen: ScreenId,
    until: Instant,
    all: Duration,
    is_left: bool,
}

impl Later {
    pub fn new(screen: ScreenId, seconds: u32) -> Self {
        let all = Duration::from_secs(seconds.into());
        Self { screen, until: Instant::now() + all, all, is_left: false }
    }

    /// Whether somebody does not want it any more.
    pub fn is_left(&self) -> bool {
        self.is_left
    }

    fn rest(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }
}

impl Program for Later {
    fn layers(&self, _: &Desktop) -> Vec<Layer> {
        vec![Layer {
            name: "plumora-shot-later",
            screen: self.screen,
            depth: Depth::Overlay,
            edges: Edges { top: true, ..Edges::default() },
            size: SIZE,
            keeps: -1,
            keys: Keys::Never,
        }]
    }

    fn is_done(&self) -> bool {
        self.is_left || self.rest().is_zero()
    }

    fn draw(&mut self, _: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        rise(ui, |ui| self.draw_rest(ui, desktop))
    }
}

impl Later {
    fn draw_rest(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        let place = rect(all.min.x + 14.0, all.min.y + 14.0, all.width() - 28.0, 48.0);
        panel(ui, place, 24.0);
        let rest = self.rest();
        let (middle, accent) = (place.min + vec2(28.0, 24.0), ui.ctx.theme.accent);
        let part = rest.as_secs_f32() / self.all.as_secs_f32().max(0.1);
        let ground = ui.surface.fill();
        ui.painter().arc(middle, 14.0, 4.0, 0.0, std::f32::consts::TAU, [ground; 2]);
        ui.painter().arc(middle, 14.0, 4.0, 0.0, part * std::f32::consts::TAU, [accent; 2]);
        let number = layout(ui, &rest.as_secs_f32().ceil().to_string(), &NUMBER, None);
        let ink = ui.surface.text();
        ui.painter().text(vec2(place.min.x + 52.0, place.center().y - 0.5 * number.size.y), &number, ink);
        let cross = rect(place.max.x - 38.0, place.min.y + 9.0, 30.0, 30.0);
        self.is_left |= button(ui, "leave", cross, false).clicked;
        ui.painter().icon(cross.center(), 14.0, Icon::Close, ink);
        ui.describe(|| {
            let id = alovira::Id::new("leave");
            alovira::access::AccessNode::new(id, alovira::access::Role::Button, cross, desktop.words.say("Cancel"))
        });
        ui.ctx.request_repaint_after(Duration::from_millis(100).min(rest));
        let area = Area::new(place.min.x as i32, place.min.y as i32, place.width() as i32, place.height() as i32);
        Look { input: Some(vec![area]), blurred: area.rounded(24) }
    }
}
