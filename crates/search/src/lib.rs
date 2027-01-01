//! Finds what somebody means by a few letters, and answers sums and questions about units.

mod alarm;
mod answer;
mod fold;
mod number;
mod query;
mod sum;
mod timer;
mod units;

pub use alarm::alarm;
pub use answer::{Answer, answer};
pub use fold::fold;
pub use query::{Field, Query};
pub use timer::{timer, while_of};
