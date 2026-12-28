//! Reads what other programs have written on the bus. Our library for it makes a value of its own out of every
//! byte of a picture, and of everything that somebody sends. Here nothing is copied, and what has another type
//! than it should have is passed over.

use zbus::Message;

/// How deep values can lie in each other; the bus allows no more either.
const DEEPEST: usize = 64;

/// A place in the body of a message. Everything returns nothing where the message ends too early.
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Whether the large end of a number comes first.
    big: bool,
}

/// Does something with the body of a message, if it has this type.
pub fn read<T>(message: &Message, kind: &str, read: impl FnOnce(&mut Reader) -> Option<T>) -> Option<T> {
    let body = message.body();
    if body.signature().to_string_no_parens() != kind {
        return None;
    }
    let big = message.data().bytes().first() == Some(&b'B');
    read(&mut Reader { bytes: body.data().bytes(), at: 0, big })
}

impl<'a> Reader<'a> {
    #[cfg(test)]
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0, big: false }
    }

    pub fn align(&mut self, size: usize) -> Option<()> {
        self.at = self.at.checked_next_multiple_of(size)?;
        (self.at <= self.bytes.len()).then_some(())
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let part = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(part)
    }

    pub fn number(&mut self) -> Option<u32> {
        self.align(4)?;
        let bytes = self.take(4)?.try_into().ok()?;
        Some(if self.big { u32::from_be_bytes(bytes) } else { u32::from_le_bytes(bytes) })
    }

    pub fn whole(&mut self) -> Option<i32> {
        Some(self.number()?.cast_signed())
    }

    pub fn text(&mut self) -> Option<&'a str> {
        let length = self.number()? as usize;
        let text = self.take(length)?;
        self.take(1)?;
        std::str::from_utf8(text).ok()
    }

    /// The type of what follows.
    pub fn kind(&mut self) -> Option<&'a str> {
        let length = usize::from(*self.take(1)?.first()?);
        let text = self.take(length)?;
        self.take(1)?;
        std::str::from_utf8(text).ok()
    }

    pub fn bytes(&mut self) -> Option<&'a [u8]> {
        let length = self.number()? as usize;
        self.take(length)
    }

    /// Goes through a list whose items begin at multiples of `size`, as long as `each` wants more. After
    /// that the place is behind the list.
    pub fn list(&mut self, size: usize, mut each: impl FnMut(&mut Self) -> Option<bool>) -> Option<()> {
        let length = self.number()? as usize;
        self.align(size)?;
        let end = self.at.checked_add(length).filter(|end| *end <= self.bytes.len())?;
        while self.at < end {
            let before = self.at;
            self.align(size)?;
            // One that takes no room would be there for ever.
            if !each(self)? || self.at == before {
                break;
            }
        }
        self.at = end;
        Some(())
    }

    /// Goes through names with a value of any type each, which `each` reads or leaves.
    pub fn names(&mut self, mut each: impl FnMut(&'a str, &'a str, &mut Self)) -> Option<()> {
        self.list(8, |reader| {
            let name = reader.text()?;
            let kind = reader.kind()?;
            each(name, kind, &mut reader.clone());
            reader.pass(kind, 0)?;
            Some(true)
        })
    }

    /// Reads a value of any type, or leaves it.
    pub fn any<T>(&mut self, read: impl FnOnce(&'a str, &mut Self) -> Option<T>) -> Option<Option<T>> {
        let kind = self.kind()?;
        let value = read(kind, &mut self.clone());
        self.pass(kind, 0)?;
        Some(value)
    }

    /// Goes past values of these types.
    fn pass(&mut self, mut kinds: &str, depth: usize) -> Option<()> {
        if depth > DEEPEST {
            return None;
        }
        while let Some(first) = kinds.bytes().next() {
            let length = length_of(kinds)?;
            match first {
                b'y' => _ = self.take(1)?,
                b'n' | b'q' => {
                    self.align(2)?;
                    self.take(2)?;
                }
                b'b' | b'i' | b'u' | b'h' => _ = self.number()?,
                b'x' | b't' | b'd' => {
                    self.align(8)?;
                    self.take(8)?;
                }
                b's' | b'o' => {
                    let length = self.number()? as usize;
                    self.take(length.checked_add(1)?)?;
                }
                b'g' => _ = self.kind()?,
                b'v' => {
                    let kind = self.kind()?;
                    if length_of(kind)? != kind.len() {
                        return None;
                    }
                    self.pass(kind, depth + 1)?;
                }
                b'a' => {
                    let length = self.number()? as usize;
                    self.align(match kinds.as_bytes().get(1)? {
                        b'x' | b't' | b'd' | b'(' | b'{' => 8,
                        b'n' | b'q' => 2,
                        b'y' | b'g' | b'v' => 1,
                        _ => 4,
                    })?;
                    self.take(length)?;
                }
                _ => {
                    self.align(8)?;
                    self.pass(kinds.get(1..length - 1)?, depth + 1)?;
                }
            }
            kinds = kinds.get(length..)?;
        }
        Some(())
    }
}

/// How many letters the first type has.
fn length_of(kinds: &str) -> Option<usize> {
    let bytes = kinds.as_bytes();
    let lists = bytes.iter().take_while(|byte| **byte == b'a').count();
    match bytes.get(lists)? {
        b'(' | b'{' => {
            let mut open = 0_usize;
            for (index, byte) in bytes.iter().enumerate().skip(lists) {
                match byte {
                    b'(' | b'{' => open += 1,
                    b')' | b'}' => open -= 1,
                    _ => {}
                }
                if open == 0 {
                    return Some(index + 1);
                }
            }
            None
        }
        b'y' | b'n' | b'q' | b'b' | b'i' | b'u' | b'h' | b'x' | b't' | b'd' | b's' | b'o' | b'g' | b'v' => {
            Some(lists + 1)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_have_a_length() {
        for (kinds, length) in [("s", 1), ("a{sv}i", 5), ("(ia{sv}av)", 10), ("aa(iiay)s", 8), ("vv", 1)] {
            assert_eq!(length_of(kinds), Some(length), "{kinds}");
        }
        for wrong in ["", "a", "(ii", "aa", "z", ")", "a}"] {
            assert_eq!(length_of(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_ends_too_early_is_nothing() {
        // It says that much more follows than there is.
        for bytes in [&[][..], &[1], &[255, 255, 255, 255], &[5, 0, 0, 0, b'a'], &[1, 0, 0, 0, 0xFF, 0]] {
            assert_eq!(Reader::new(bytes).text(), None, "{bytes:?}");
        }
        for bytes in [&[255, 255, 255, 127][..], &[8, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]] {
            assert_eq!(Reader::new(bytes).names(|_, _, _| {}), None, "{bytes:?}");
        }
    }

    #[test]
    fn a_list_that_never_goes_on_ends() {
        let mut reader = Reader::new(&[2, 0, 0, 0, 1, 1, 7]);
        let mut count = 0;
        let done = reader.list(1, |_| {
            count += 1;
            Some(true)
        });
        assert_eq!((done, count, reader.at), (Some(()), 1, 6));
    }

    #[test]
    fn values_of_every_type_are_passed_over() {
        use std::collections::HashMap;
        use zbus::Variant;
        let mut names: HashMap<&str, Variant> = HashMap::new();
        names.insert("a", Variant::from(7_u8));
        names.insert("b", Variant::from((1_i64, "x", vec![(1_u16, true)])));
        names.insert("c", Variant::from(vec![1.5_f64, 2.5]));
        names.insert("d", Variant::Variant(Box::new(Variant::Variant(Box::new(Variant::from("deep"))))));
        names.insert("e", Variant::from("last"));
        let message = zbus::Message::method_call("/", "A").build(&(names, 42_i32)).unwrap();
        let mut found = Vec::new();
        let last = read(&message, "a{sv}i", |reader| {
            reader.names(|name, kind, value| {
                if kind == "s" {
                    found.push((name.to_string(), value.text().unwrap().to_string()));
                }
            })?;
            reader.whole()
        });
        assert_eq!(last, Some(42));
        assert_eq!(found, [("e".to_string(), "last".to_string())]);
        assert_eq!(read(&message, "a{sv}", |_| Some(())), None);
    }
}
