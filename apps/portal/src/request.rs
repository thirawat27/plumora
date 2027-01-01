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
struct Request(Arc<ShotAsked>);

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    fn close(&self) {
        self.0.leave();
    }
}

/// Waits until somebody has answered on the screen, however long that takes.
pub async fn ask(connection: &Connection, handle: &OwnedObjectPath, place: &Place, wanted: ShotWanted) -> Told {
    let asked = place().and_then(|place| ShotAsked::new(&place, wanted).map_err(|error| error.to_string()))?;
    let asked = Arc::new(asked);
    // Without it nobody can take the question back, but it can still be answered.
    let is_there =
        connection.object_server().at(handle, Request(Arc::clone(&asked))).await.is_ok_and(|taken| taken.is_none());
    let done = Later::default();
    let says = done.clone();
    thread::spawn(move || says.give(asked.wait().map_err(|error| error.to_string())));
    let done = done.wait().await;
    if is_there {
        let _ = connection.object_server().remove::<Request, _>(handle).await;
    }
    done
}
