//! What programs show on the bar beside their windows: icons, their menus, and numbers on their buttons.

use serde::{Deserialize, Serialize};

/// The icon of a program that goes on without a window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sign {
    /// It has this one as long as it is there, and no other gets it later.
    pub number: u32,
    /// Its name for settings, which is the same at every start of the program.
    pub id: String,
    /// Its name for people.
    pub name: String,
    /// What stands beside the pointer.
    pub tip: String,
    /// A few words beside the icon.
    pub label: String,
    pub icon: Drawn,
    /// A small one in the corner of the other.
    pub corner: Option<Drawn>,
    /// Somebody should look at it.
    pub calls: bool,
}

/// How a program gives a picture: one that everybody has, or its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawn {
    /// In a theme or in the folder, or the place of a file.
    pub name: String,
    /// Where the program keeps its own pictures.
    pub folder: String,
    pub pixels: Option<Pixels>,
}

impl Drawn {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.pixels.is_none()
    }
}

/// Four bytes for each: red, green, blue and opacity.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Pixels {
    pub size: (u32, u32),
    #[serde(with = "hex")]
    pub bytes: Vec<u8>,
}

impl Pixels {
    /// The same picture with no side longer than this. Every pixel becomes the middle of those that it stands for.
    pub fn within(self, side: u32) -> Self {
        let Self { size: (wide, high), bytes } = self;
        let longest = wide.max(high);
        if longest <= side || bytes.len() != wide as usize * high as usize * 4 {
            return Self { size: (wide, high), bytes };
        }
        let part = |long: u32| (long * side / longest).max(1);
        let (new_wide, new_high) = (part(wide), part(high));
        let ends = |place: u32, new: u32, old: u32| {
            let start = u64::from(place) * u64::from(old) / u64::from(new);
            let end = (u64::from(place + 1) * u64::from(old)).div_ceil(u64::from(new));
            start as usize..end as usize
        };
        let mut small = Vec::with_capacity(new_wide as usize * new_high as usize * 4);
        for y in 0..new_high {
            for x in 0..new_wide {
                let (mut all, mut count) = ([0_u64; 4], 0);
                for row in ends(y, new_high, high) {
                    for column in ends(x, new_wide, wide) {
                        let at = (row * wide as usize + column) * 4;
                        let clear = u64::from(bytes[at + 3]);
                        for (sum, byte) in all.iter_mut().zip(&bytes[at..at + 3]) {
                            *sum += u64::from(*byte) * clear;
                        }
                        all[3] += clear;
                        count += 1;
                    }
                }
                // What is not seen has no part in the color.
                small.extend([0, 1, 2].map(|color| (all[color] / all[3].max(1)) as u8));
                small.push((all[3] / count.max(1)) as u8);
            }
        }
        Self { size: (new_wide, new_high), bytes: small }
    }
}

/// The menu of a sign, which its program describes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignMenu {
    pub sign: u32,
    /// Another one each time that it opens.
    pub turn: u32,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub number: i32,
    /// Without one it only stands between two groups.
    pub text: String,
    pub is_off: bool,
    pub mark: Option<Mark>,
    pub icon: Option<Drawn>,
    /// Another menu is behind it.
    pub opens: bool,
    /// What is in that one, as far as the program has said it.
    pub lines: Vec<Line>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    Check(bool),
    /// One of several, of which one is on.
    Radio(bool),
}

/// What somebody does with a sign.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignAct {
    /// What a click means. That can be its menu.
    Use,
    Menu,
    /// What the middle button means. Many programs have nothing for it.
    Second,
    /// The menu behind a line opens.
    Open(i32),
    Choose(i32),
    /// The menu has closed.
    Leave,
    /// How far the wheel has gone, upright and across. A step is 120, and up is more than nothing.
    Scroll(i32, i32),
}

/// What a program puts on its button.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Badge {
    /// The name of its desktop file without the end.
    pub program: String,
    /// How many of something are new.
    pub count: Option<u32>,
    /// How far something is, in percent.
    pub done: Option<u8>,
    pub calls: bool,
}

/// Bytes as text, which is half as long as a list of numbers.
mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        const SIGNS: &[u8; 16] = b"0123456789abcdef";
        let sign = |half: u8| char::from(SIGNS[usize::from(half)]);
        let text: String = bytes.iter().flat_map(|byte| [sign(byte >> 4), sign(byte & 15)]).collect();
        serializer.serialize_str(&text)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        let half = |sign: u8| char::from(sign).to_digit(16).map(|half| half as u8);
        let (pairs, rest) = text.as_bytes().as_chunks::<2>();
        let bytes: Option<Vec<u8>> = pairs.iter().map(|[one, two]| Some(half(*one)? << 4 | half(*two)?)).collect();
        bytes.filter(|_| rest.is_empty()).ok_or_else(|| D::Error::custom("these are no bytes"))
    }
}

#[cfg(test)]
mod tests {
    use super::Pixels;

    #[test]
    fn pixels_stay_what_they_are() {
        let pixels = Pixels { size: (1, 2), bytes: vec![0, 15, 16, 255, 1, 2, 3, 171] };
        let text = serde_json::to_string(&pixels).unwrap();
        assert_eq!(text, r#"{"size":[1,2],"bytes":"000f10ff010203ab"}"#);
        assert_eq!(serde_json::from_str::<Pixels>(&text).unwrap(), pixels);
        for wrong in ["0", "0g", "é"] {
            assert!(serde_json::from_str::<Pixels>(&format!(r#"{{"size":[1,1],"bytes":"{wrong}"}}"#)).is_err());
        }
    }
}
