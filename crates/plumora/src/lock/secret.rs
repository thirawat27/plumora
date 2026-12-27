//! A password while it is typed. It lies in memory that is never written to the disk, that a child does not
//! get, and that is empty again as soon as nobody needs it. It never becomes a `String`.

use rustix::mm::{Advice, MapFlags, ProtFlags, madvise, mlock, mmap_anonymous, munmap};
use std::ffi::c_void;
use std::sync::atomic::{Ordering, compiler_fence};

/// As much as PAM takes. It wants a zero at the end.
pub const MOST: usize = 511;
const PAGE: usize = 4096;

pub struct Secret {
    page: *mut u8,
    length: usize,
}

impl Secret {
    /// Fails only if there is no memory at all. A small limit for locked memory is no reason to keep
    /// somebody out.
    pub fn new() -> std::io::Result<Self> {
        let (rights, kind) = (ProtFlags::READ | ProtFlags::WRITE, MapFlags::PRIVATE);
        // SAFETY: the kernel chooses the place, so that nothing else is there. The page stays until `drop`.
        let page = unsafe { mmap_anonymous(std::ptr::null_mut(), PAGE, rights, kind)? };
        // SAFETY: it is the page from above. None of the three changes what is in it now.
        unsafe {
            if let Err(error) = mlock(page, PAGE) {
                eprintln!("the password can reach the swap space: {error}");
            }
            _ = madvise(page, PAGE, Advice::LinuxDontDump);
            _ = madvise(page, PAGE, Advice::LinuxWipeOnFork);
        }
        Ok(Self { page: page.cast(), length: 0 })
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: `length` is never more than `MOST`, which fits into the page, and that was empty at first.
        unsafe { std::slice::from_raw_parts(self.page, self.length) }
    }

    /// All of the room, for somebody who fills it.
    pub fn room(&mut self) -> &mut [u8] {
        // SAFETY: as above, and nobody else has it.
        unsafe { std::slice::from_raw_parts_mut(self.page, MOST) }
    }

    /// Adds letters. Those that have no room are left out as a whole.
    pub fn push(&mut self, letters: &[u8]) -> bool {
        let end = self.length + letters.len();
        if end > MOST {
            return false;
        }
        let start = self.length;
        self.room()[start..end].copy_from_slice(letters);
        self.length = end;
        true
    }

    /// Takes the last letter away.
    pub fn pop(&mut self) {
        let is_start = |byte: &u8| byte & 0xC0 != 0x80;
        let length = self.bytes().iter().rposition(is_start).unwrap_or(0);
        let end = self.length;
        wipe(&mut self.room()[length..end]);
        self.length = length;
    }

    pub fn clear(&mut self) {
        wipe(self.room());
        self.length = 0;
    }

    /// How many dots there are.
    pub fn letters(&self) -> usize {
        self.bytes().iter().filter(|byte| *byte & 0xC0 != 0x80).count()
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Moves everything into an empty one.
    pub fn move_to(&mut self, other: &mut Self) {
        other.clear();
        other.push(self.bytes());
        self.clear();
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.clear();
        // SAFETY: the page is ours, and nobody can have a part of it any more.
        _ = unsafe { munmap(self.page.cast::<c_void>(), PAGE) };
    }
}

/// Writes zeros that the compiler cannot leave out, although nobody reads them.
pub fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: it is a place that can be written.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    compiler_fence(Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_come_and_go_as_a_whole() {
        let mut secret = Secret::new().unwrap();
        for letter in ["a", "ก", "👩", "ß"] {
            assert!(secret.push(letter.as_bytes()));
        }
        assert_eq!((secret.bytes(), secret.letters()), ("aก👩ß".as_bytes(), 4));
        secret.pop();
        secret.pop();
        assert_eq!((secret.bytes(), secret.letters()), ("aก".as_bytes(), 2));
        (0..5).for_each(|_| secret.pop());
        assert!(secret.is_empty());
    }

    #[test]
    fn nothing_stays_in_the_memory() {
        let mut secret = Secret::new().unwrap();
        secret.push(b"secret");
        secret.pop();
        assert_eq!(secret.room()[..6], *b"secre\0");
        let mut other = Secret::new().unwrap();
        other.push(b"something longer");
        secret.move_to(&mut other);
        assert_eq!((other.bytes(), secret.is_empty()), (&b"secre"[..], true));
        assert!(secret.room().iter().all(|byte| *byte == 0));
        assert!(other.room()[5..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn what_pam_would_not_take_is_not_kept() {
        let mut secret = Secret::new().unwrap();
        let taken = (0..10_000).filter(|_| secret.push("ก".as_bytes())).count();
        assert_eq!((taken, secret.bytes().len()), (MOST / 3, MOST / 3 * 3));
        assert!(std::str::from_utf8(secret.bytes()).is_ok());
    }
}
