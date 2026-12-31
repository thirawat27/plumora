//! A word that another thread says, and for which somebody on the bus waits.

use std::future::poll_fn;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

/// All clones are the same one.
pub struct Later<T>(Arc<Mutex<Waiting<T>>>);

struct Waiting<T> {
    said: Option<T>,
    waker: Option<Waker>,
}

impl<T> Later<T> {
    pub fn give(&self, word: T) {
        let mut waiting = self.lock();
        waiting.said = Some(word);
        if let Some(waker) = waiting.waker.take() {
            waker.wake();
        }
    }

    /// What was said until now does not count.
    pub fn forget(&self) {
        self.lock().said = None;
    }

    pub async fn wait(&self) -> T {
        poll_fn(|context| {
            let mut waiting = self.lock();
            if let Some(said) = waiting.said.take() {
                return Poll::Ready(said);
            }
            waiting.waker = Some(context.waker().clone());
            Poll::Pending
        })
        .await
    }

    fn lock(&self) -> MutexGuard<'_, Waiting<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Clone for Later<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Default for Later<T> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(Waiting { said: None, waker: None })))
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use super::Later;

    #[test]
    fn the_word_comes_from_another_thread() {
        let word = Later::default();
        word.give(1);
        word.forget();
        let other = word.clone();
        let says = thread::spawn(move || {
            thread::sleep(Duration::from_millis(20));
            other.give(2);
        });
        assert_eq!(zbus::block_on(word.wait()), 2);
        says.join().unwrap();
    }
}
