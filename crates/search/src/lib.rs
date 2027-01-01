//! Finds what somebody means by a few letters, answers sums and questions about units, and understands a few sentences.

mod alarm;
mod answer;
mod clock;
mod day;
mod fold;
mod number;
mod order;
mod plan;
mod query;
mod scan;
mod sum;
mod timer;
mod units;
mod when;

pub use alarm::{Wake, wake};
pub use answer::{Answer, answer};
pub use fold::fold;
pub use order::{Order, Thing, order};
pub use plan::{Plan, plan};
pub use query::{Field, Query};
pub use timer::{timer, while_of};
