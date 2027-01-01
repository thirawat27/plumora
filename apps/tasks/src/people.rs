//! How the users of the computer are called.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use plumora_base::User;

/// Nothing as long as nobody has found the name.
type Known = HashMap<u32, Option<String>>;

/// It can take long to ask for a name, as in a company whose server knows it. So another thread does that.
#[derive(Clone, Default)]
pub struct People(Arc<Mutex<Known>>);

impl People {
    /// Until its name is there, it is called by its number.
    pub fn name(&self, number: u32) -> String {
        let known = self.lock().get(&number).cloned();
        if known.is_none() {
            self.lock().insert(number, None);
            let all = self.clone();
            thread::spawn(move || {
                let name = User::of(number).map_or_else(|| number.to_string(), |user| user.login);
                all.lock().insert(number, Some(name));
            });
        }
        known.flatten().unwrap_or_else(|| number.to_string())
    }

    /// Whether a name is still to come.
    pub fn is_asking(&self) -> bool {
        self.lock().values().any(Option::is_none)
    }

    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
