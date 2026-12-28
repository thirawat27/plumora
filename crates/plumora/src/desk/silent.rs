//! Finds out what of the desktop does not answer. A link can lead to a server that is gone, and the kernel waits for
//! that without an end: only this link shall have no icon of its own then, and all the others appear.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

/// What is called when something answers after all.
pub type Again = Arc<dyn Fn() + Send + Sync>;

/// So long the first one may take, and so long each one after that did not answer: often it is the same server.
const PATIENCE: [Duration; 2] = [Duration::from_millis(1000), Duration::from_millis(100)];

/// Those for which a thread still waits, so that there is never more than one for each.
fn waiting() -> MutexGuard<'static, HashSet<PathBuf>> {
    static WAITING: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);
    WAITING.lock().unwrap_or_else(|error| error.into_inner())
}

/// Those that answer, and those that do not.
pub fn part(paths: Vec<PathBuf>, again: &Again) -> (Vec<PathBuf>, Vec<PathBuf>) {
    part_by(paths, again, |path| _ = path.metadata())
}

fn part_by(
    paths: Vec<PathBuf>,
    again: &Again,
    ask: impl Fn(&Path) + Clone + Send + 'static,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut silent, mut rest): (Vec<_>, Vec<_>) = {
        let waiting = waiting();
        paths.into_iter().partition(|path| waiting.contains(path))
    };
    let mut good = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let (sender, answers) = channel();
        let (asked, ask, again) = (rest.clone(), ask.clone(), again.clone());
        std::thread::spawn(move || {
            for path in asked {
                ask(&path);
                let mut waiting = waiting();
                // Whoever has asked has gone on without this one.
                if waiting.remove(&path) {
                    drop(waiting);
                    return again();
                }
                if sender.send(()).is_err() {
                    return;
                }
            }
        });
        let patience = PATIENCE[usize::from(!silent.is_empty())];
        let mut count = 0;
        while count < rest.len() {
            if answers.recv_timeout(patience).is_err() {
                // It can answer in this moment.
                let mut waiting = waiting();
                if answers.try_recv().is_err() {
                    waiting.insert(rest[count].clone());
                    break;
                }
            }
            count += 1;
        }
        let mut after = rest.split_off(count);
        good.append(&mut rest);
        silent.extend((!after.is_empty()).then(|| after.remove(0)));
        rest = after;
    }
    (good, silent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    #[test]
    fn a_silent_one_holds_up_nothing_else() {
        let paths = |names: &[&str]| -> Vec<PathBuf> { names.iter().map(|name| name.into()).collect() };
        let (count, asked) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let again: Again = Arc::new({
            let count = count.clone();
            move || _ = count.fetch_add(1, SeqCst)
        });
        let gate = Arc::new(Mutex::new(()));
        let closed = gate.lock().unwrap();
        let ask = {
            let (gate, asked) = (gate.clone(), asked.clone());
            move |path: &Path| {
                if path.to_string_lossy().starts_with("silent") {
                    asked.fetch_add(1, SeqCst);
                    drop(gate.lock());
                }
            }
        };
        let all = ["a", "silent-1", "b", "silent-2", "c"];
        let parts = (paths(&["a", "b", "c"]), paths(&["silent-1", "silent-2"]));
        assert_eq!(part_by(paths(&all), &again, ask.clone()), parts);
        // The next time nobody waits for them, and no second thread does.
        let since = std::time::Instant::now();
        assert_eq!(part_by(paths(&all), &again, ask.clone()), parts);
        assert!(since.elapsed() < PATIENCE[0] && asked.load(SeqCst) == 2 && count.load(SeqCst) == 0);
        drop(closed);
        while count.load(SeqCst) < 2 {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(part_by(paths(&all), &again, ask).1, paths(&[]));
    }
}
