//! What is asked of a server, and how.

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use ureq::Agent;
use ureq::http::Request;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::address::Address;

/// So long for one answer. A line in a train is slow.
const LONGEST: Duration = Duration::from_secs(60);
const LONGEST_GREETING: Duration = Duration::from_secs(15);
/// More than any calendar has.
const BIGGEST: u64 = 64 << 20;
/// More often nobody is sent on.
const MOST_MOVES: usize = 5;

pub struct Ask<'a> {
    pub what: &'static str,
    pub at: &'a Address,
    pub heads: &'a [(&'static str, &'a str)],
    pub body: &'a [u8],
}

#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub code: u16,
    /// What the server calls this version of a file.
    pub tag: String,
    pub body: Vec<u8>,
    /// Who has answered at last.
    pub at: Option<Address>,
}

/// Why something did not work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The name or the password is wrong.
    Password,
    /// Nobody answers.
    Away,
    /// Nobody knows of a calendar there.
    NoCalendars,
    Other(String),
}

pub trait Web {
    fn ask(&self, ask: &Ask) -> Result<Answer, Trouble>;
}

/// The real one, as one person.
pub struct Client {
    agent: Agent,
    /// Nothing for somebody who does not say who they are.
    who: Option<String>,
}

impl Client {
    pub fn new(name: &str, password: &str) -> Self {
        let who = format!("Basic {}", BASE64_STANDARD.encode(format!("{name}:{password}")));
        Self { who: Some(who), ..Self::nobody() }
    }

    pub fn nobody() -> Self {
        // The other one is much larger, and needs more to be built with. Every server still knows what this one does.
        #[expect(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            // Those that the computer trusts.
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(provider)
            .build();
        let agent = Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(LONGEST))
            .timeout_connect(Some(LONGEST_GREETING))
            .http_status_as_error(false)
            .allow_non_standard_methods(true)
            .max_redirects(0)
            .user_agent("Plumora")
            .build();
        Self { agent: agent.into(), who: None }
    }

    fn once(&self, ask: &Ask, at: &Address) -> Result<(Answer, String), Trouble> {
        let mut request = Request::builder().method(ask.what).uri(at.whole());
        if let Some(who) = &self.who {
            request = request.header("Authorization", who);
        }
        for (name, word) in ask.heads {
            request = request.header(*name, *word);
        }
        let request = request.body(ask.body).map_err(|error| Trouble::Other(error.to_string()))?;
        let mut answer = self.agent.run(request).map_err(trouble)?;
        let head = |name: &str| {
            let word = answer.headers().get(name).and_then(|word| word.to_str().ok());
            word.unwrap_or_default().to_string()
        };
        let (tag, link, code) = (head("ETag"), head("Location"), answer.status().as_u16());
        let body = answer.body_mut().with_config().limit(BIGGEST).read_to_vec().map_err(trouble)?;
        Ok((Answer { code, tag, body, at: Some(at.clone()) }, link))
    }
}

impl Web for Client {
    fn ask(&self, ask: &Ask) -> Result<Answer, Trouble> {
        let mut at = ask.at.clone();
        for _ in 0..MOST_MOVES {
            let (answer, link) = self.once(ask, &at)?;
            match answer.code {
                301 | 302 | 307 | 308 => {
                    let far = || Trouble::Other("the server sends us to somebody else".into());
                    at = at.join(&link).ok_or_else(far)?;
                }
                401 => return Err(Trouble::Password),
                _ => return Ok(answer),
            }
        }
        Err(Trouble::Other("the server sends us around in a circle".into()))
    }
}

fn trouble(error: ureq::Error) -> Trouble {
    match error {
        ureq::Error::Io(_) | ureq::Error::Timeout(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => {
            Trouble::Away
        }
        error => Trouble::Other(error.to_string()),
    }
}
