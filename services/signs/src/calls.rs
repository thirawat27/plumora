//! What all questions to programs on the bus have in common.

/// The longest message that is looked at. No sign needs more.
pub const LONGEST: usize = 48 << 20;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// There is no such sign.
    Gone,
    Busy,
}
