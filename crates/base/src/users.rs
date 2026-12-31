//! The people who can log in.

use std::fs;
use std::process::Command;

use crate::text::clean;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub number: u32,
    /// For PAM and for commands.
    pub login: String,
    /// For people.
    pub name: String,
}

impl User {
    /// `getent` also knows those of a company, which are in no file here.
    pub fn of(number: u32) -> Option<Self> {
        let told = Command::new("getent").args(["passwd", &number.to_string()]).output().ok();
        let told = told.filter(|told| told.status.success()).map(|told| told.stdout);
        let text = told.or_else(|| fs::read("/etc/passwd").ok())?;
        read(&String::from_utf8_lossy(&text), number)
    }

    /// The one to whom this program belongs.
    pub fn own_number() -> u32 {
        rustix::process::getuid().as_raw()
    }
}

/// `login:x:number:group:name,office,phone:home:shell`
fn read(text: &str, number: u32) -> Option<User> {
    text.lines().find_map(|line| {
        let mut parts = line.split(':');
        let (login, own) = (parts.next()?, parts.nth(1)?);
        if own.parse() != Ok(number) || login.is_empty() {
            return None;
        }
        let name = clean(parts.nth(1).unwrap_or_default().split(',').next().unwrap_or_default());
        let name = if name.is_empty() { clean(login) } else { name };
        Some(User { number, login: login.to_string(), name })
    })
}

#[cfg(test)]
mod tests {
    use super::{User, read};

    #[test]
    fn a_line_of_the_file_is_a_user() {
        let text = "root:x:0:0:root:/root:/bin/bash\nemma:x:1000:1000:Emma Example,Room 2,,:/home/emma:/bin/bash\n\
                    bob:x:1001:1001::/home/bob:/bin/sh\nbroken:x\n:x:7:7:Nobody:/:/bin/sh\n";
        let user = |number, login: &str, name: &str| Some(User { number, login: login.into(), name: name.into() });
        assert_eq!(read(text, 1000), user(1000, "emma", "Emma Example"));
        assert_eq!(read(text, 1001), user(1001, "bob", "bob"));
        assert_eq!(read(text, 0), user(0, "root", "root"));
        assert_eq!((read(text, 7), read(text, 100)), (None, None));
    }
}
