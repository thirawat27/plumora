//! Counts the seconds until a video begins. The computer can be used meanwhile, to get ready for it.

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use alovira::{Color, Corners, Rect, TextStyle, Ui, Vec2, Weight, vec2};
use plumora_look::link::{CastWish, Follower};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Desktop, Program, layout};

use crate::live::wishes;

const SIZE: f32 = 180.0;
const NUMBER: TextStyle = TextStyle::new(84.0).weight(Weight::Bold).max_lines(1);

pub struct Count<'a> {
    screen: ScreenId,
    until: Instant,
    follower: Option<&'a mut Follower>,
    is_left: bool,
}

impl<'a> Count<'a> {
    pub fn new(screen: ScreenId, seconds: i64, follower: Option<&'a mut Follower>) -> Self {
        let until = Instant::now() + Duration::from_secs(seconds.max(0).cast_unsigned());
        Self { screen, until, follower, is_left: false }
    }

    /// Somebody has ended it on the bar before it has begun.
    pub fn is_left(&self) -> bool {
        self.is_left
    }

    fn rest(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }
}

impl Program for Count<'_> {
    fn layers(&self, _: &Desktop) -> Vec<Layer> {
        vec![Layer {
            name: "plumora-cast-count",
            screen: self.screen,
            depth: Depth::Overlay,
            edges: Edges::default(),
            size: (SIZE as u32, SIZE as u32),
            keeps: -1,
            keys: Keys::Never,
        }]
    }

    fn is_done(&self) -> bool {
        self.is_left || self.rest().is_zero()
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.follower.as_ref().and_then(|follower| follower.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        self.is_left |= wishes(self.follower.as_deref_mut()).contains(&CastWish::End);
        false
    }

    fn draw(&mut self, _: &Layer, ui: &mut Ui, _: &mut Desktop) -> Look {
        let (all, rest) = (ui.area(), self.rest().as_secs_f32());
        let round = Rect::from_center_size(all.center(), Vec2::splat(150.0));
        ui.painter().fill(round, Corners::Capsule, Color::rgba(0.0, 0.0, 0.0, 0.62));
        // The ring goes around once in each second.
        let part = rest.fract() * std::f32::consts::TAU;
        ui.painter().arc(all.center(), 66.0, 5.0, 0.0, part, [Color::WHITE; 2]);
        let number = layout(ui, &rest.ceil().to_string(), &NUMBER, None);
        let at = all.center() - number.size * 0.5;
        ui.painter().text(vec2(at.x.round(), at.y.round()), &number, Color::WHITE);
        ui.ctx.request_repaint();
        // Clicks go to what lies below.
        Look { input: Some(Vec::new()), blurred: Vec::new() }
    }
}
