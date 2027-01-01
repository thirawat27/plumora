//! What has to happen with one file that is here, on the server, or on both sides. Nothing that somebody has written is ever
//! lost: where both sides have changed, both stay.

/// How it was when both sides were the same last.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Base {
    /// What the server calls this version. Empty if it has not said so.
    pub tag: String,
    /// Of what stands in the file.
    pub print: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The server has something new.
    Bring,
    /// There is something new here. It only replaces this version on the server, or none at all.
    Send(Option<String>),
    /// Somebody has deleted it on the other side.
    DropHere,
    DropThere(String),
    /// Both have something new. That of the server takes its place, and ours goes beside it.
    Both,
    /// Nobody has it any more.
    Forget,
}

/// Nothing if both sides are as before.
pub fn step(base: Option<&Base>, there: Option<&str>, here: Option<u64>) -> Option<Step> {
    let Some(base) = base else {
        return match (there, here) {
            (Some(_), Some(_)) => Some(Step::Both),
            (Some(_), None) => Some(Step::Bring),
            (None, Some(_)) => Some(Step::Send(None)),
            (None, None) => None,
        };
    };
    let is_same_here = here == Some(base.print);
    match (there, here) {
        (Some(there), Some(_)) => match (there == base.tag, is_same_here) {
            (true, true) => None,
            (true, false) => Some(Step::Send(Some(there.into()))),
            (false, true) => Some(Step::Bring),
            (false, false) => Some(Step::Both),
        },
        // What is newer on the server is not what somebody wanted to delete here.
        (Some(there), None) if there == base.tag => Some(Step::DropThere(there.into())),
        (Some(_), None) => Some(Step::Bring),
        (None, Some(_)) if is_same_here => Some(Step::DropHere),
        (None, Some(_)) => Some(Step::Send(None)),
        (None, None) => Some(Step::Forget),
    }
}

/// The same for the same bytes, in every version of Plumora: it is kept.
pub fn print(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::{Base, Step, print, step};

    #[test]
    fn nothing_is_lost_whoever_changes_it() {
        let base = Base { tag: "1".into(), print: 7 };
        let after = |there, here| step(Some(&base), there, here);
        assert_eq!(after(Some("1"), Some(7)), None);
        assert_eq!(after(Some("2"), Some(7)), Some(Step::Bring));
        assert_eq!(after(Some("1"), Some(8)), Some(Step::Send(Some("1".into()))));
        assert_eq!(after(Some("2"), Some(8)), Some(Step::Both));
        assert_eq!(after(None, Some(7)), Some(Step::DropHere));
        assert_eq!(after(None, Some(8)), Some(Step::Send(None)));
        assert_eq!(after(Some("1"), None), Some(Step::DropThere("1".into())));
        assert_eq!(after(Some("2"), None), Some(Step::Bring));
        assert_eq!(after(None, None), Some(Step::Forget));
        assert_eq!(step(None, Some("1"), None), Some(Step::Bring));
        assert_eq!(step(None, None, Some(7)), Some(Step::Send(None)));
        assert_eq!(step(None, Some("1"), Some(7)), Some(Step::Both));
        assert_eq!(print(b"a"), 0xaf63_dc4c_8601_ec8c);
    }
}
