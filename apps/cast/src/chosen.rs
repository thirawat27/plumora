//! What somebody has chosen in the question.

use plumora_look::link::Uses;
use plumora_look::surface::CastOf;

use crate::details::Details;

/// What somebody has allowed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub all: Vec<CastOf>,
    pub uses: Uses,
    /// Also for the next time.
    pub remembers: bool,
    pub sound: bool,
    pub microphone: bool,
    pub pointer: bool,
    /// The next videos are like this one.
    pub keeps: bool,
    /// Of a video.
    pub details: Details,
}
