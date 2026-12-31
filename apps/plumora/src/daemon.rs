//! Going to the daemon, for all that only a desktop that runs can do.

use plumora_link::{Act, Talk};

use crate::failure::Failure;

pub fn talk() -> Result<Talk, Failure> {
    let place = plumora_link::socket().map_err(Failure::Failed)?;
    Talk::begin(&place).map_err(|error| Failure::Failed(format!("no desktop answers: {error}")))
}

pub fn act(act: Act) -> Result<(), Failure> {
    Ok(talk()?.act(act)?)
}
