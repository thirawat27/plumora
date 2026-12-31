//! Finds what somebody means by a few letters, and answers sums and questions about units.

mod answer;
mod fold;
mod number;
mod query;
mod sum;
mod units;

pub use answer::{Answer, answer};
pub use fold::fold;
pub use query::{Field, Query};
