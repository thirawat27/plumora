//! One question of a program. The portal can take it back as long as nobody has answered.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use plumora_bus::Later;
use plumora_link::{ShotAsked, ShotDone, ShotWanted};
use zbus::{Connection, OwnedObjectPath};

/// Where the session hears.
pub type Place = Arc<dyn Fn() -> Result<PathBuf, String> + Send + Sync>;
type Told = Result<ShotDone, String>;

/// At the place that the portal has named for the question.
struct Request(Box<dyn Fn() + Send + Sync>);

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self) {
        (self.0)();
    }
}

/// Waits for the answer. `leaves` is what happens if the portal takes the question back before.
pub async fn until<T>(
    connection: &Connection,
    handle: &OwnedObjectPath,
    answer: &Later<T>,
    leaves: impl Fn() + Send + Sync + 'static,
) -> T {
    // Without it nobody can take the question back, but it can still be answered.
    let request = Request(Box::new(leaves));
    let is_there = connection.object_server().at(handle, request).await.is_ok_and(|taken| taken.is_none());
    let done = answer.wait().await;
    if is_there {
        let _ = connection.object_server().remove::<Request, _>(handle).await;
    }
    done
}

/// Waits until somebody has answered on the screen, however long that takes.
pub async fn ask(connection: &Connection, handle: &OwnedObjectPath, place: &Place, wanted: ShotWanted) -> Told {
    let asked = place().and_then(|place| ShotAsked::new(&place, wanted).map_err(|error| error.to_string()))?;
    let asked = Arc::new(asked);
    let done = Later::default();
    let (says, waits) = (done.clone(), Arc::clone(&asked));
    thread::spawn(move || says.give(waits.wait().map_err(|error| error.to_string())));
    until(connection, handle, &done, move || asked.leave()).await
}
