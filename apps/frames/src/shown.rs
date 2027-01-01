//! What is shown of a window now, and when it has to be drawn again.

use std::time::Instant;

use plumora_look::settings::Accent;
use plumora_look::surface::{FrameId, FrameTab, Frames, TitlePicture};
use plumora_look::{Buttons, Canvas, Programs};

use crate::title::{self, BUTTONS, Ends, ICON, Size, TAB_ICON, Tab, Title};

pub struct Shown {
    pub id: FrameId,
    /// In the last picture. Nothing before the first one.
    title: Option<Title>,
    lights: [f32; BUTTONS.len()],
    lit_at: Instant,
}

impl Shown {
    pub fn new(id: FrameId) -> Self {
        Self { id, title: None, lights: [0.0; BUTTONS.len()], lit_at: Instant::now() }
    }

    /// Whether a button is still on its way to be lit or dark.
    pub fn is_moving(&self) -> bool {
        self.title.as_ref().is_some_and(|title| title.lights != title::lights(title.pointed))
    }

    /// Draws it when it does not look like that any more, and says whether it did.
    pub fn draw(
        &mut self,
        frames: &mut Frames,
        canvas: &mut Canvas,
        programs: &Programs,
        (dark, accent, buttons, size): (bool, Accent, Buttons, Size),
        now: Instant,
    ) -> Result<bool, String> {
        let Some(frame) = frames.frame(self.id) else { return Ok(false) };
        let since = now.duration_since(self.lit_at).as_secs_f32();
        self.lit_at = now;
        // After a rest it begins to move now, and not when it stopped.
        let since = if self.is_moving() { since } else { 0.016 };
        for (light, wanted) in self.lights.iter_mut().zip(title::lights(frame.pointed)) {
            *light = nearer(*light, wanted, since);
        }
        let Ends { left, right } = Ends::of(buttons, !frame.tabs.is_empty(), size);
        let name_width = if frame.tabs.is_empty() {
            frame.width.saturating_sub(left + right).min(canvas.width_of(&frame.title, &title::NAME).ceil() as u32)
        } else {
            title::tabs_width(frame.tabs.len(), frame.width, left + right)
        };
        let icon = |program: &str, size: f32| programs.icon_of_window(program, (size * frame.scale).round() as u32);
        let tab =
            |tab: &FrameTab| Tab { name: tab.title.clone(), icon: icon(&tab.program, TAB_ICON), calls: tab.calls };
        let title = Title {
            name: frame.title.clone(),
            name_width,
            tabs: frame.tabs.iter().map(tab).collect(),
            own_tab: frame.own_tab,
            pointed_tab: frame.pointed_tab,
            icon: icon(&frame.program, ICON),
            dark,
            accent,
            buttons,
            size,
            active: frame.active,
            filled: frame.filled,
            calls: frame.calls,
            scale: frame.scale,
            pointed: frame.pointed,
            lights: self.lights,
        };
        if self.title.as_ref() == Some(&title) {
            return Ok(false);
        }
        let size = (left + title.name_width + right, title.size.height);
        let image = canvas.draw(size, title.scale, |ui| title.show(ui)).ok_or("the graphics card has failed")?;
        let picture = TitlePicture {
            pixels: &image.pixels,
            size: image.size,
            left,
            name: title.name_width,
            right,
            buttons: &title.button_places(),
            tabs: &title.tab_places(),
        };
        frames.show(self.id, &picture).map_err(|error| error.to_string())?;
        self.title = Some(title);
        Ok(true)
    }
}

/// Fast at first, and there after about a sixth of a second.
fn nearer(light: f32, wanted: f32, seconds: f32) -> f32 {
    let light = wanted + (light - wanted) * (-seconds / 0.04).exp();
    if (light - wanted).abs() < 0.02 { wanted } else { light }
}

#[cfg(test)]
mod tests {
    use super::nearer;

    #[test]
    fn a_light_arrives() {
        let mut light = 0.0;
        let steps = (1..100).find(|_| {
            light = nearer(light, 1.0, 0.016);
            light == 1.0
        });
        assert!(steps.is_some_and(|steps| (5..12).contains(&steps)), "{steps:?}");
        assert_eq!(nearer(0.3, 0.3, 0.016), 0.3);
        assert_eq!(nearer(1.0, 0.0, 10.0), 0.0);
    }
}
