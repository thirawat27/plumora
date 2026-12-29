//! What a program sends with `Notify`, read by hand. A hint can have any type and any size: what is not
//! known is stepped over without a copy, and a picture stays where it is until it has become small.

/// What `Notify` takes.
pub const SIGNATURE: &str = "susssasa{sv}i";

/// As deep as D-Bus lets types lie in each other.
const DEEPEST: usize = 64;

/// How many hints and buttons are looked at.
const MOST_HINTS: usize = 64;
const MOST_ACTIONS: usize = 32;

/// A message as it came.
#[derive(Debug, Default, PartialEq)]
pub struct Note<'a> {
    pub program: &'a str,
    pub replaces: u32,
    pub icon: &'a str,
    pub title: &'a str,
    pub text: &'a str,
    /// The word for the program and that for people.
    pub actions: Vec<(&'a str, &'a str)>,
    /// How long it is shown, in milliseconds. -1 leaves that to us, and 0 is for ever.
    pub expires: i32,
    /// 0 is low and 2 is critical.
    pub urgency: Option<u8>,
    pub entry: &'a str,
    pub sound: &'a str,
    pub is_silent: bool,
    pub stays: bool,
    pub passes: bool,
    /// Whether the words of the buttons are names of icons.
    pub has_icons: bool,
    /// How far something is, in percent.
    pub level: Option<i64>,
    /// Messages of a program with the same mark take the place of each other, as those of a volume key do.
    pub mark: &'a str,
    pub picture_file: &'a str,
    pub picture: Option<Raw<'a>>,
    /// What stands in the line for the answer, and on its button.
    pub reply_hint: &'a str,
    pub reply_button: &'a str,
}

/// A picture as rows of pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raw<'a> {
    pub width: i32,
    pub height: i32,
    /// Bytes from one row to the next.
    pub stride: i32,
    pub alpha: bool,
    pub bits: i32,
    pub channels: i32,
    pub pixels: &'a [u8],
}

/// Goes through the bytes of a message. Everything returns nothing at the first thing that is wrong.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    is_little: bool,
}

impl<'a> Reader<'a> {
    /// For the body of a message, which begins at a multiple of 8.
    pub fn new(bytes: &'a [u8], is_little: bool) -> Self {
        Self { bytes, at: 0, is_little }
    }

    fn align(&mut self, to: usize) {
        self.at = self.at.next_multiple_of(to);
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    pub fn number(&mut self) -> Option<u32> {
        self.align(4);
        let bytes = self.take(4)?.try_into().ok()?;
        Some(if self.is_little { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) })
    }

    pub fn text(&mut self) -> Option<&'a str> {
        let length = self.number()? as usize;
        let text = std::str::from_utf8(self.take(length)?).ok()?;
        self.take(1)?;
        Some(text)
    }

    fn signature(&mut self) -> Option<&'a str> {
        let length = self.take(1)?[0] as usize;
        let text = std::str::from_utf8(self.take(length)?).ok()?;
        self.take(1)?;
        Some(text)
    }

    /// Goes to the first element of an array, and says where the array ends.
    pub fn array(&mut self, of: u8) -> Option<usize> {
        let length = self.number()? as usize;
        self.align(alignment(of)?);
        let end = self.at.checked_add(length)?;
        (end <= self.bytes.len()).then_some(end)
    }

    pub fn is_before(&self, end: usize) -> bool {
        self.at < end
    }

    /// Steps over a value of this type.
    fn skip(&mut self, signature: &str, depth: usize) -> Option<()> {
        if depth > DEEPEST {
            return None;
        }
        let mut rest = signature;
        while !rest.is_empty() {
            let (one, more) = first_type(rest)?;
            rest = more;
            let kind = one.as_bytes()[0];
            match kind {
                b's' | b'o' => _ = self.text()?,
                b'g' => _ = self.signature()?,
                b'v' => {
                    let inner = self.signature()?;
                    self.skip(inner, depth + 1)?;
                }
                b'a' => {
                    let end = self.array(*one.as_bytes().get(1)?)?;
                    self.at = end;
                }
                b'(' | b'{' => {
                    self.align(8);
                    self.skip(&one[1..one.len() - 1], depth + 1)?;
                }
                _ => {
                    let size = alignment(kind)?;
                    self.align(size);
                    self.take(size)?;
                }
            }
        }
        Some(())
    }

    fn fraction(&mut self) -> Option<f64> {
        self.align(8);
        let bytes = self.take(8)?.try_into().ok()?;
        Some(if self.is_little { f64::from_le_bytes(bytes) } else { f64::from_be_bytes(bytes) })
    }

    /// A whole number of any kind, or a yes or no.
    fn whole(&mut self, kind: &str) -> Option<i64> {
        let size = alignment(kind.bytes().next()?)?;
        self.align(size);
        let bytes = self.take(size)?;
        let mut all = [0; 8];
        for (index, byte) in bytes.iter().enumerate() {
            all[if self.is_little { index } else { size - 1 - index }] = *byte;
        }
        let value = u64::from_le_bytes(all);
        Some(match kind {
            "n" => i64::from(value as u16 as i16),
            "i" => i64::from(value as u32 as i32),
            "x" => value as i64,
            _ => i64::try_from(value).unwrap_or(i64::MAX),
        })
    }

    fn picture(&mut self) -> Option<Raw<'a>> {
        self.align(8);
        let mut number = || self.number().map(|number| number as i32);
        let (width, height, stride) = (number()?, number()?, number()?);
        let (alpha, bits, channels) = (number()? != 0, number()?, number()?);
        let end = self.array(b'y')?;
        let pixels = self.take(end - self.at)?;
        Some(Raw { width, height, stride, alpha, bits, channels, pixels })
    }
}

/// The size of a simple type, or how the first byte of another one lies.
fn alignment(kind: u8) -> Option<usize> {
    Some(match kind {
        b'y' | b'g' | b'v' => 1,
        b'n' | b'q' => 2,
        b'b' | b'i' | b'u' | b'h' | b's' | b'o' | b'a' => 4,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => return None,
    })
}

/// Divides types into the first whole one and the rest.
fn first_type(signature: &str) -> Option<(&str, &str)> {
    let bytes = signature.as_bytes();
    let mut at = 0;
    while bytes.get(at) == Some(&b'a') {
        at += 1;
    }
    let mut open = 0_usize;
    loop {
        match bytes.get(at)? {
            b'(' | b'{' => open += 1,
            b')' | b'}' => open = open.checked_sub(1)?,
            _ => {}
        }
        at += 1;
        if open == 0 {
            return signature.split_at_checked(at);
        }
    }
}

/// Reads the body of `Notify`.
pub fn read(body: &[u8], is_little: bool) -> Option<Note<'_>> {
    let mut reader = Reader::new(body, is_little);
    let mut note = Note {
        program: reader.text()?,
        replaces: reader.number()?,
        icon: reader.text()?,
        title: reader.text()?,
        text: reader.text()?,
        ..Default::default()
    };
    let end = reader.array(b's')?;
    while reader.is_before(end) {
        let key = reader.text()?;
        // A word without a second one is left out.
        if !reader.is_before(end) {
            break;
        }
        let name = reader.text()?;
        if note.actions.len() < MOST_ACTIONS {
            note.actions.push((key, name));
        }
    }
    reader.at = end;
    let end = reader.array(b'{')?;
    let mut count = 0;
    // The newest name of a picture counts most.
    let mut rank = 0;
    while reader.is_before(end) && count < MOST_HINTS {
        count += 1;
        reader.align(8);
        let (key, kind) = (reader.text()?, reader.signature()?);
        match (key, kind) {
            ("image-data" | "image_data" | "icon_data", "(iiibiiay)") => {
                let place = ["icon_data", "image_data", "image-data"].iter().position(|name| *name == key);
                let place = place.map_or(0, |place| place + 1);
                let picture = reader.picture()?;
                if place > rank {
                    (note.picture, rank) = (Some(picture), place);
                }
            }
            (_, "s") => {
                let text = reader.text()?;
                match key {
                    "desktop-entry" => note.entry = text,
                    "sound-name" => note.sound = text,
                    "image-path" => note.picture_file = text,
                    "image_path" if note.picture_file.is_empty() => note.picture_file = text,
                    "x-canonical-private-synchronous" | "x-dunst-stack-tag" => note.mark = text,
                    "x-kde-reply-placeholder-text" => note.reply_hint = text,
                    "x-kde-reply-submit-button-text" => note.reply_button = text,
                    _ => {}
                }
            }
            (_, "y" | "n" | "q" | "i" | "u" | "x" | "t" | "b") => {
                let value = reader.whole(kind)?;
                match key {
                    "urgency" => note.urgency = Some(value.clamp(0, 2) as u8),
                    "value" => note.level = Some(value),
                    "transient" => note.passes = value != 0,
                    "resident" => note.stays = value != 0,
                    "action-icons" => note.has_icons = value != 0,
                    "suppress-sound" => note.is_silent = value != 0,
                    _ => {}
                }
            }
            _ => reader.skip(kind, 0)?,
        }
    }
    reader.at = end;
    note.expires = reader.number()? as i32;
    Some(note)
}

/// What a program wants to stand beside its icon. What it does not say stays as it was.
#[derive(Debug, Default, PartialEq)]
pub struct Sign<'a> {
    pub program: &'a str,
    pub count: Option<i64>,
    pub has_count: Option<bool>,
    pub part: Option<f64>,
    pub has_part: Option<bool>,
    pub is_urgent: Option<bool>,
}

/// Reads the body of `Update`, which has the types `sa{sv}`.
pub fn read_sign(body: &[u8], is_little: bool) -> Option<Sign<'_>> {
    let mut reader = Reader::new(body, is_little);
    let mut sign = Sign { program: reader.text()?, ..Default::default() };
    let end = reader.array(b'{')?;
    let mut count = 0;
    while reader.is_before(end) && count < MOST_HINTS {
        count += 1;
        reader.align(8);
        match (reader.text()?, reader.signature()?) {
            ("progress", "d") => sign.part = Some(reader.fraction()?),
            (key, kind @ ("n" | "q" | "i" | "u" | "x" | "t" | "b")) => {
                let value = reader.whole(kind)?;
                match key {
                    "count" => sign.count = Some(value),
                    "count-visible" => sign.has_count = Some(value != 0),
                    "progress-visible" => sign.has_part = Some(value != 0),
                    "urgent" => sign.is_urgent = Some(value != 0),
                    _ => {}
                }
            }
            (_, kind) => reader.skip(kind, 0)?,
        }
    }
    Some(sign)
}

/// Reads texts that stand one after the other.
pub fn read_texts<const N: usize>(body: &[u8], is_little: bool) -> Option<[&str; N]> {
    let mut reader = Reader::new(body, is_little);
    let mut texts = [""; N];
    for text in &mut texts {
        *text = reader.text()?;
    }
    Some(texts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes the body of a message, to read it again.
    #[derive(Default)]
    pub struct Body(pub Vec<u8>);

    impl Body {
        pub fn align(&mut self, to: usize) -> &mut Self {
            self.0.resize(self.0.len().next_multiple_of(to), 0);
            self
        }

        pub fn number(&mut self, number: u32) -> &mut Self {
            self.align(4).0.extend(number.to_le_bytes());
            self
        }

        pub fn text(&mut self, text: &str) -> &mut Self {
            self.number(text.len() as u32).0.extend(text.bytes().chain([0]));
            self
        }

        pub fn signature(&mut self, text: &str) -> &mut Self {
            self.0.push(text.len() as u8);
            self.0.extend(text.bytes().chain([0]));
            self
        }

        /// An array, whose length stands before it.
        pub fn array(&mut self, align: usize, fill: impl FnOnce(&mut Self)) -> &mut Self {
            self.number(0);
            let length = self.0.len() - 4;
            self.align(align);
            let start = self.0.len();
            fill(self);
            let count = (self.0.len() - start) as u32;
            self.0[length..length + 4].copy_from_slice(&count.to_le_bytes());
            self
        }

        fn hint(&mut self, key: &str, kind: &str) -> &mut Self {
            self.align(8).text(key).signature(kind)
        }
    }

    fn message(actions: &[&str], hints: impl FnOnce(&mut Body)) -> Vec<u8> {
        let mut body = Body::default();
        body.text("Mail").number(7).text("mail").text("Hello").text("<b>a</b>");
        body.array(4, |body| actions.iter().for_each(|word| _ = body.text(word)));
        body.array(8, hints).number(u32::MAX);
        body.0
    }

    #[test]
    fn a_message_is_read_with_its_hints() {
        let body = message(&["default", "Open", "later", "Later", "alone"], |body| {
            body.hint("urgency", "y").0.push(2);
            body.hint("value", "i").number(40);
            body.hint("transient", "b").number(1);
            body.hint("desktop-entry", "s").text("org.a.Mail");
            // What nobody knows is stepped over, whatever its type is.
            body.hint("x-own", "a{sv}").array(8, |body| _ = body.hint("a", "d").align(8).number(0).number(0));
            body.hint("x-more", "(yv)").align(8).0.push(1);
            body.signature("ai").array(4, |body| _ = body.number(1).number(2));
            body.hint("image-data", "(iiibiiay)").align(8);
            for number in [1, 1, 4, 1, 8, 4] {
                body.number(number);
            }
            body.array(1, |body| body.0.extend([1, 2, 3, 4]));
            body.hint("sound-name", "s").text("bell");
        });
        let note = read(&body, true).unwrap();
        assert_eq!((note.program, note.replaces, note.icon), ("Mail", 7, "mail"));
        assert_eq!((note.title, note.text, note.expires), ("Hello", "<b>a</b>", -1));
        assert_eq!(note.actions, [("default", "Open"), ("later", "Later")]);
        assert_eq!((note.urgency, note.level, note.passes, note.stays), (Some(2), Some(40), true, false));
        assert_eq!((note.entry, note.sound), ("org.a.Mail", "bell"));
        let picture = note.picture.unwrap();
        assert_eq!((picture.width, picture.stride, picture.alpha, picture.channels), (1, 4, true, 4));
        assert_eq!(picture.pixels, [1, 2, 3, 4]);
    }

    #[test]
    fn a_sign_for_the_bar_is_read() {
        let mut body = Body::default();
        body.text("application://a.desktop").array(8, |body| {
            body.hint("count", "x").align(8).0.extend(7_i64.to_le_bytes());
            body.hint("count-visible", "b").number(1);
            body.hint("quicklist", "s").text("/a");
            body.hint("progress", "d").align(8).0.extend(0.5_f64.to_le_bytes());
        });
        let sign = read_sign(&body.0, true).unwrap();
        assert_eq!(
            (sign.program, sign.count, sign.has_count),
            ("application://a.desktop", Some(7), Some(true))
        );
        assert_eq!((sign.part, sign.has_part, sign.is_urgent), (Some(0.5), None, None));
        (0..body.0.len()).for_each(|end| assert!(read_sign(&body.0[..end], true).is_none()));
        assert_eq!(read_texts(&Body::default().text("a").text("b").0, true), Some(["a", "b"]));
        assert_eq!(read_texts::<2>(&Body::default().text("a").0, true), None);
    }

    #[test]
    fn hints_of_another_type_count_as_none() {
        let body = message(&[], |body| {
            body.hint("urgency", "s").text("high");
            body.hint("image-data", "s").text("no picture");
            body.hint("desktop-entry", "i").number(3);
        });
        let note = read(&body, true).unwrap();
        assert_eq!((note.urgency, note.picture, note.entry), (None, None, ""));
    }

    #[test]
    fn what_is_broken_is_no_message() {
        let body = message(&["a", "b"], |body| _ = body.hint("value", "i").number(1));
        for end in 0..body.len() {
            assert!(read(&body[..end], true).is_none(), "{end}");
        }
        // Each byte can be anything: it must only not end the desktop.
        for at in 0..body.len() {
            for value in [0, 1, 0x7F, 0xFF] {
                let mut broken = body.clone();
                broken[at] = value;
                _ = read(&broken, true);
                _ = read(&broken, false);
            }
        }
    }

    #[test]
    fn types_that_lie_in_each_other_have_an_end() {
        assert_eq!(first_type("a{sv}i"), Some(("a{sv}", "i")));
        assert_eq!(first_type("(i(ii))s"), Some(("(i(ii))", "s")));
        assert_eq!([first_type(""), first_type("a"), first_type("(i"), first_type(")")], [None; 4]);
        let mut bytes: Vec<u8> = [1, b'v', 0].repeat(200);
        bytes.extend([1, b'y', 0, 5]);
        assert!(Reader::new(&bytes, true).skip("v", 0).is_none());
        assert!(Reader::new(&[1, b'y', 0, 5], true).skip("v", 0).is_some());
        assert!(Reader::new(&[0; 64], true).skip("z", 0).is_none());
    }

    #[test]
    fn a_number_below_nothing_stays_below_nothing() {
        let bytes = (-1_i64).to_le_bytes();
        let whole = |kind: &str| Reader { bytes: &bytes, at: 0, is_little: true }.whole(kind);
        assert_eq!([whole("x"), whole("t")], [Some(-1), Some(i64::MAX)]);
    }
}
