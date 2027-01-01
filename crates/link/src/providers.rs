//! Whose calendar server belongs to an email address, so that nobody has to know where it is.

/// What is known of an address by its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    /// What it is called, and where its calendars are.
    Known(&'static str, &'static str),
    /// What it is called. It lets nobody in with a password.
    Closed(&'static str),
    /// The server has to be looked for.
    Own,
}

const KNOWN: [(&str, &str, &[&str]); 8] = [
    ("iCloud", "https://caldav.icloud.com", &["icloud.com", "me.com", "mac.com"]),
    ("Fastmail", "https://caldav.fastmail.com", &["fastmail.com", "fastmail.fm", "fastmail.net", "fastmail.org"]),
    ("mailbox.org", "https://dav.mailbox.org", &["mailbox.org"]),
    ("Posteo", "https://posteo.de:8443", &["posteo.de", "posteo.net", "posteo.org", "posteo.eu", "posteo.at"]),
    ("GMX", "https://caldav.gmx.net", &["gmx.net", "gmx.de", "gmx.at", "gmx.ch"]),
    ("WEB.DE", "https://caldav.web.de", &["web.de"]),
    ("AOL", "https://caldav.aol.com", &["aol.com"]),
    ("Mail.ru", "https://calendar.mail.ru", &["mail.ru", "inbox.ru", "list.ru", "bk.ru"]),
];
const YAHOO: Provider = Provider::Known("Yahoo", "https://caldav.calendar.yahoo.com");
const GOOGLE: [&str; 2] = ["gmail.com", "googlemail.com"];
const MICROSOFT: [&str; 4] = ["outlook", "hotmail", "live", "msn"];

impl Provider {
    /// Nothing for what is no email address, or not a whole one yet.
    pub fn of(email: &str) -> Option<Self> {
        let domain = domain(email)?;
        if GOOGLE.contains(&domain.as_str()) {
            return Some(Self::Closed("Google"));
        }
        let known = KNOWN.iter().find(|(.., domains)| domains.contains(&domain.as_str()));
        if let Some((name, address, _)) = known {
            return Some(Self::Known(name, address));
        }
        // They have one for nearly every country.
        let is_country = |rest: &str| matches!(rest, "com" | "co" | "net") || rest.len() == 2;
        let (first, rest) = domain.split_once('.')?;
        let is_all = rest.split('.').count() <= 2 && rest.split('.').all(is_country);
        Some(match first {
            "yahoo" | "ymail" | "rocketmail" if is_all => YAHOO,
            first if is_all && MICROSOFT.contains(&first) => Self::Closed("Microsoft"),
            _ => Self::Own,
        })
    }
}

/// What stands behind the `@`.
pub fn domain(email: &str) -> Option<String> {
    let (name, domain) = email.trim().rsplit_once('@')?;
    let is_part = |part: &str| {
        !part.is_empty()
            && !part.starts_with('-')
            && part.bytes().all(|sign| sign.is_ascii_alphanumeric() || sign == b'-')
    };
    let is_whole = !name.is_empty() && domain.contains('.') && domain.split('.').all(is_part);
    is_whole.then(|| domain.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::Provider;

    #[test]
    fn an_email_address_says_where_the_calendars_are() {
        let of = |email| match Provider::of(email) {
            Some(Provider::Known(name, _) | Provider::Closed(name)) => name,
            Some(Provider::Own) => "own",
            None => "",
        };
        assert_eq!(of(" Emma@iCloud.com "), "iCloud");
        assert_eq!(of("emma@yahoo.co.uk"), "Yahoo");
        assert_eq!(of("emma@yahoo.example.org"), "own");
        assert_eq!(of("emma@gmail.com"), "Google");
        assert_eq!(of("emma@hotmail.co.th"), "Microsoft");
        assert_eq!(of("emma@live.example.com"), "own");
        assert_eq!(of("emma@example.org"), "own");
        for no in ["emma", "emma@", "@icloud.com", "emma@icloud", "emma@a..b", "emma@a b.org", "emma@x/y.org"] {
            assert_eq!(of(no), "", "{no}");
        }
    }
}
