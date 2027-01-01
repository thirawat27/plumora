//! How a video is made, for whoever wants to say it.

use plumora_look::settings::{Files, Settings, VIDEO_AFTER, VIDEO_FILES, VIDEO_QUALITY, VIDEO_RATE, VIDEO_SIZE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Details {
    /// Pictures in a second.
    pub rate: i64,
    /// In percent, as the size.
    pub quality: i64,
    pub size: i64,
    pub files: Files,
    /// Seconds to get ready.
    pub after: i64,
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

    /// What is different from the settings, by the names and as somebody types it.
    pub fn new_ones(&self, settings: &Settings) -> Vec<(&'static str, String)> {
        let old = Self::of(settings);
        let numbers = [
            (VIDEO_RATE.name, old.rate, self.rate),
            (VIDEO_QUALITY.name, old.quality, self.quality),
            (VIDEO_SIZE.name, old.size, self.size),
            (VIDEO_AFTER.name, old.after, self.after),
        ];
        let numbers = numbers.into_iter().filter(|(_, old, new)| old != new);
        let files = VIDEO_FILES.kind.0.iter().find(|(_, files)| *files == self.files && *files != old.files);
        let files = files.map(|(word, _)| (VIDEO_FILES.name, (*word).to_string()));
        numbers.map(|(name, _, new)| (name, new.to_string())).chain(files).collect()
    }

    /// The size of the video for pictures of this size. Most formats want even numbers.
    pub fn fitting(&self, (wide, high): (u32, u32)) -> (u32, u32) {
        if self.size >= 100 {
            return (wide, high);
        }
        let part = |long: u32| (u64::from(long) * self.size.max(1).cast_unsigned() / 100) as u32;
        (part(wide).max(2) & !1, part(high).max(2) & !1)
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::{Files, Settings};

    use super::Details;

    #[test]
    fn pictures_get_smaller_as_somebody_wants_it() {
        let of = |size| Details { size, ..Details::default() };
        assert_eq!(of(50).fitting((3840, 2160)), (1920, 1080));
        assert_eq!(of(70).fitting((1367, 768)), (956, 536));
        assert_eq!(of(100).fitting((1367, 768)), (1367, 768));
        assert_eq!(of(10).fitting((8, 8)), (2, 2));
    }

    #[test]
    fn only_what_is_new_is_kept_for_the_next_time() {
        let mut settings = Settings::default();
        let wanted = Details { rate: 48, files: Files::Webm, ..Details::default() };
        let new = wanted.new_ones(&settings);
        assert_eq!(new, [("video.rate", "48".to_string()), ("video.files", "webm".to_string())]);
        for (name, word) in &new {
            settings.set_typed(name, word).unwrap();
        }
        assert_eq!(Details::of(&settings), wanted);
        assert!(wanted.new_ones(&settings).is_empty());
    }
}
