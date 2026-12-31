//! What logind and elogind can do, in their words.

use std::time::Duration;

use plumora_base::clean;
use plumora_link::{Block, Leave, WayOut};
use zbus::proxy::{CacheProperties, MethodFlags};
use zbus::wire::DynamicDeserialize;
use zbus::{Connection, Proxy, connection};

pub(crate) const NAME: &str = "org.freedesktop.login1";
pub(crate) const PLACE: &str = "/org/freedesktop/login1";
pub(crate) const MANAGER: &str = "org.freedesktop.login1.Manager";
/// `SD_LOGIND_SKIP_INHIBITORS`: also against those who block it.
const SKIP: u64 = 1 << 4;

/// What it is called there. Each has a question `Can…` as well.
const ALL: [(Leave, &str); 4] =
    [(Leave::Sleep, "Suspend"), (Leave::Hibernate, "Hibernate"), (Leave::Restart, "Reboot"), (Leave::Off, "PowerOff")];

pub struct Login {
    connection: Connection,
    manager: Proxy<'static>,
}

/// Sleep, out of which it hibernates when the battery is nearly empty.
const DEEP: &str = "SuspendThenHibernate";

/// What, who, why, how, and the numbers of the person and of the process.
type Inhibitor = (String, String, String, String, u32, u32);

impl Login {
    pub fn new(address: Option<&str>, patience: Duration) -> zbus::Result<Self> {
        zbus::block_on(async {
            let builder = address.map_or_else(connection::Builder::system, connection::Builder::address);
            let connection = builder.method_timeout(patience).build().await?;
            let manager = zbus::proxy::Builder::new(&connection).destination(NAME).path(PLACE).interface(MANAGER);
            let manager = manager.cache_properties(CacheProperties::No).build().await?;
            Ok(Self { connection, manager })
        })
    }

    pub fn end(self) {
        plumora_bus::end(self.connection);
    }

    /// What the computer can do, who does not want it, and whether it can hibernate out of its sleep.
    pub fn look(&self) -> zbus::Result<(Vec<WayOut>, Vec<Block>, bool)> {
        let mut ways = Vec::new();
        for (leave, name) in ALL {
            let can: Option<String> = self.ask(&format!("Can{name}"))?;
            ways.extend(can.and_then(|can| asks(&can)).map(|asks| WayOut { leave, asks }));
        }
        let all: Vec<Inhibitor> = self.ask("ListInhibitors")?.unwrap_or_default();
        let mut blocks: Vec<Block> = Vec::new();
        for block in all.into_iter().filter_map(block) {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
        }
        let deep: Option<String> = self.ask(&format!("Can{DEEP}"))?;
        Ok((ways, blocks, deep.is_some_and(|can| asks(&can).is_some())))
    }

    /// Nothing if it does not know the question.
    fn ask<T: for<'d> DynamicDeserialize<'d>>(&self, what: &str) -> zbus::Result<Option<T>> {
        match zbus::block_on(self.manager.call(what, &())) {
            Err(error) if is_unknown(&error) => Ok(None),
            answer => answer.map(Some),
        }
    }

    pub fn go(&self, leave: Leave, anyway: bool, is_deep: bool) -> zbus::Result<()> {
        let Some((_, name)) = ALL.iter().find(|(known, _)| *known == leave) else {
            return Err(zbus::Error::Unsupported);
        };
        let name = if leave == Leave::Sleep && is_deep { &DEEP } else { name };
        // Somebody may be asked for a password.
        let flags = MethodFlags::ALLOW_INTERACTIVE_AUTH;
        zbus::block_on(async {
            if anyway {
                let done = self.manager.call_with_flags(format!("{name}WithFlags"), flags, &SKIP).await;
                // An older one and elogind do not know this, and ask for a password instead.
                if !done.as_ref().is_err_and(is_unknown) {
                    return done.map(|_: Option<()>| ());
                }
            }
            self.manager.call_with_flags(*name, flags, &true).await.map(|_: Option<()>| ())
        })
    }
}

fn is_unknown(error: &zbus::Error) -> bool {
    plumora_bus::refusal(error).is_some_and(|(name, _)| {
        ["UnknownMethod", "InvalidArgs"].contains(&name.rsplit('.').next().unwrap_or_default())
    })
}

/// Whether somebody is asked for a password first. Nothing if it cannot be done at all.
fn asks(can: &str) -> Option<bool> {
    match can {
        "yes" | "inhibitor-blocked" => Some(false),
        "challenge" | "inhibited" | "challenge-inhibitor-blocked" => Some(true),
        // `no` is for others, and `na` for no computer like this.
        _ => None,
    }
}

/// Only those that really hold it up: the others are waited for.
fn block((what, who, why, how, _, _): Inhibitor) -> Option<Block> {
    let has = |word| what.split(':').any(|part| part == word);
    let (sleep, off) = (has("sleep"), has("shutdown"));
    (how == "block" && (sleep || off)).then(|| Block { who: clean(&who), why: clean(&why), sleep, off })
}

#[cfg(test)]
mod tests {
    use super::{asks, block};

    #[test]
    fn only_what_can_be_done_is_offered() {
        assert_eq!(["yes", "challenge", "no", "na", ""].map(asks), [Some(false), Some(true), None, None, None]);
        assert_eq!(["inhibitor-blocked", "challenge-inhibitor-blocked"].map(asks), [Some(false), Some(true)]);
    }

    #[test]
    fn who_only_wants_a_moment_does_not_block() {
        let one =
            |what: &str, how: &str| block((what.into(), "Disc\nwriter".into(), "Writes".into(), how.into(), 0, 1));
        assert_eq!(one("sleep", "delay"), None);
        assert_eq!(one("handle-lid-switch:idle", "block"), None);
        let both = one("shutdown:sleep", "block").unwrap();
        assert_eq!((both.who.as_str(), both.sleep, both.off), ("Disc writer", true, true));
        let off = one("shutdown", "block").unwrap();
        assert_eq!((off.sleep, off.off), (false, true));
    }
}
