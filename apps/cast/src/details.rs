//! How a video is made, for whoever wants to say it.

use plumora_look::settings::{
    Files, Quality, Settings, VIDEO_AFTER, VIDEO_FILES, VIDEO_QUALITY, VIDEO_RATE, VIDEO_SIZE,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Details {
    /// Pictures in a second.
    pub rate: u32,
    pub quality: Quality,
    /// The pictures are not higher than this, in pixels.
    pub size: Option<u32>,
    pub files: Files,
    /// Seconds to get ready.
    pub after: u32,
}

impl Default for Details {
    fn default() -> Self {
        Self::of(&Settings::default())
    }
}

impl Details {
    pub fn of(settings: &Settings) -> Self {
        Self {
            rate: settings.get(&VIDEO_RATE),
            quality: settings.get(&VIDEO_QUALITY),
            size: settings.get(&VIDEO_SIZE),
            files: settings.get(&VIDEO_FILES),
            after: settings.get(&VIDEO_AFTER),
        }
    }

    /// The size of the video for pictures of this size. Most formats want even numbers.
    pub fn fitting(&self, (wide, high): (u32, u32)) -> (u32, u32) {
        match self.size.filter(|most| *most < high) {
            Some(most) => {
                let wide = u64::from(wide) * u64::from(most) / u64::from(high);
                (u32::try_from(wide).unwrap_or(most).max(2) & !1, most & !1)
            }
            None => (wide, high),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Details;

    #[test]
    fn large_pictures_get_smaller_and_small_ones_stay() {
        let most = |size| Details { size, ..Details::default() };
        assert_eq!(most(Some(1080)).fitting((3840, 2160)), (1920, 1080));
        assert_eq!(most(Some(720)).fitting((1367, 768)), (1280, 720));
        assert_eq!(most(Some(1080)).fitting((1366, 768)), (1366, 768));
        assert_eq!(most(None).fitting((3840, 2160)), (3840, 2160));
    }
}
