//! Looks for what is old, and takes it away when somebody wants that. Both can take a while, so somebody else does it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use plumora_files::{Old, Places, Rules, clean, old};

#[derive(Clone, Default)]
pub struct Cleaning(Rules, Arc<Mutex<Found>>);

#[derive(Clone, Default)]
pub struct Found {
    pub all: Vec<Old>,
    pub is_done: bool,
    /// How many of them could not go.
    pub failed: usize,
}

impl Cleaning {
    pub fn look(rules: Rules) -> Self {
        Self::begin(rules, false)
    }

    /// What is old by now, which can be less than what was found.
    pub fn clean(&self) -> Self {
        Self::begin(self.0, true)
    }

    fn begin(rules: Rules, cleans: bool) -> Self {
        let cleaning = Self(rules, Arc::default());
        let found = Arc::clone(&cleaning.1);
        thread::spawn(move || {
            let places = Places::own();
            let mut all = old(rules, &places);
            let mut failed = 0;
            if cleans {
                failed = clean(&all, &places).len();
                all = old(rules, &places);
            }
            *lock(&found) = Found { all, is_done: true, failed };
        });
        cleaning
    }

    pub fn is_for(&self, rules: Rules) -> bool {
        self.0 == rules
    }

    pub fn now(&self) -> Found {
        lock(&self.1).clone()
    }
}

fn lock(found: &Mutex<Found>) -> MutexGuard<'_, Found> {
    found.lock().unwrap_or_else(PoisonError::into_inner)
}
