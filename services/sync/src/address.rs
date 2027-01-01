//! Addresses on the web, as far as CalDAV needs them.

use plumora_base::{escaped, unescaped};

/// What others can join or take apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// Such as `https://example.org:8443`.
    pub host: String,
    /// It begins with a slash, and stays as the server writes it.
    pub path: String,
}

impl Address {
    /// What somebody has typed. A password goes only over a line that nobody can listen to, or stays on this computer.
    pub fn typed(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let whole = if text.contains("://") { text.to_string() } else { format!("https://{text}") };
        Self::read(&whole).ok_or_else(|| format!("{text} is no address that begins with https"))
    }

    fn read(whole: &str) -> Option<Self> {
        let (kind, rest) = whole.split_once("://")?;
        let (host, path) = rest.find('/').map_or((rest, "/"), |at| rest.split_at(at));
        let is_host = |sign: char| sign.is_ascii_alphanumeric() || ".-:[]".contains(sign);
        let path = path.split(['?', '#']).next().unwrap_or("/");
        if host.is_empty() || !host.chars().all(is_host) || path.chars().any(|sign| sign.is_control() || sign == ' ') {
            return None;
        }
        let is_safe = match kind.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => is_here(host),
            _ => false,
        };
        // The usual one, which not every link names.
        let host = if kind.eq_ignore_ascii_case("https") { host.strip_suffix(":443").unwrap_or(host) } else { host };
        let host = format!("{}://{}", kind.to_ascii_lowercase(), host.to_ascii_lowercase());
        is_safe.then(|| Self { host, path: path.into() })
    }

    /// Where a link of the server goes. The password does not follow one to somebody else.
    pub fn join(&self, link: &str) -> Option<Self> {
        let link = link.trim();
        let there = if let Some(rest) = link.strip_prefix("//") {
            Self::read(&format!("{}://{rest}", self.host.split("://").next()?))?
        } else if link.contains("://") {
            Self::read(link)?
        } else if link.starts_with('/') {
            Self::read(&format!("{}{link}", self.host))?
        } else {
            let folder = &self.path[..=self.path.rfind('/')?];
            Self::read(&format!("{}{folder}{link}", self.host))?
        };
        (there.host == self.host || owner(&there.host) == owner(&self.host)).then_some(there)
    }

    pub fn whole(&self) -> String {
        format!("{}{}", self.host, self.path)
    }

    /// One with this name in this folder.
    pub fn file(&self, name: &str) -> Self {
        let slash = if self.path.ends_with('/') { "" } else { "/" };
        Self { host: self.host.clone(), path: format!("{}{slash}{}", self.path, escaped(name.as_ref())) }
    }

    /// The last part of it, as it is called.
    pub fn name(&self) -> String {
        unescaped(self.path.trim_end_matches('/').rsplit('/').next().unwrap_or_default()).to_string_lossy().into_owned()
    }
}

fn is_here(host: &str) -> bool {
    let name = host.rsplit_once(':').filter(|(_, port)| port.bytes().all(|sign| sign.is_ascii_digit()));
    matches!(name.map_or(host, |(name, _)| name), "localhost" | "127.0.0.1" | "[::1]")
}

/// Whoever has `p1.example.org` also has `example.org`. Numbers and names such as `co.uk` belong only to themselves.
fn owner(host: &str) -> &str {
    let name = host.split("://").nth(1).unwrap_or(host);
    let parts: Vec<&str> = name.split('.').collect();
    let last = parts.last().copied().unwrap_or_default();
    if host.starts_with("http://") || name.contains(':') || last.bytes().all(|sign| sign.is_ascii_digit()) {
        return host;
    }
    let kept = if parts.len() > 2 && parts[parts.len() - 2].len() <= 3 { 3 } else { 2 };
    let skipped: usize = parts.iter().take(parts.len().saturating_sub(kept)).map(|part| part.len() + 1).sum();
    &name[skipped..]
}

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn a_password_stays_with_its_server() {
        let of = |text: &str| Address::typed(text).map(|address| address.whole());
        assert_eq!(of(" Cloud.example.org ").unwrap(), "https://cloud.example.org/");
        assert_eq!(of("http://localhost:5232/a b").ok(), None);
        assert_eq!(of("http://127.0.0.1:5232/a").unwrap(), "http://127.0.0.1:5232/a");
        for wrong in ["http://example.org", "http://localhost.example.org", "ftp://a", "https://a@b", "", "https://"] {
            assert!(of(wrong).is_err(), "{wrong}");
        }
        let at = Address::typed("https://caldav.icloud.com/a/b").unwrap();
        let to = |link: &str| at.join(link).map(|address| address.whole());
        assert_eq!(to("/x/").unwrap(), "https://caldav.icloud.com/x/");
        assert_eq!(to("c.ics").unwrap(), "https://caldav.icloud.com/a/c.ics");
        assert_eq!(to("https://p42-caldav.icloud.com:443/x").unwrap(), "https://p42-caldav.icloud.com/x");
        assert_eq!(to("https://p42-caldav.icloud.com/x").unwrap(), "https://p42-caldav.icloud.com/x");
        assert_eq!(to("https://icloud.com.example.org/x"), None);
        assert_eq!(to("http://caldav.icloud.com/x"), None);
        let british = Address::typed("a.co.uk").unwrap();
        assert!(british.join("https://b.co.uk/").is_none() && british.join("https://x.a.co.uk/").is_some());
    }

    #[test]
    fn files_have_plain_names() {
        let folder = Address::typed("https://a.org/home").unwrap();
        assert_eq!(folder.file("วัน 1.ics").path, "/home/%E0%B8%A7%E0%B8%B1%E0%B8%99%201.ics");
        assert_eq!(folder.file("วัน 1.ics").name(), "วัน 1.ics");
    }
}
