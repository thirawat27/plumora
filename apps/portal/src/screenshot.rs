//! Pictures of the screen and colors for programs. `plumora-shot` says who asks, and gives nothing without a yes.

use plumora_base::{address_of, clean, complain};
use plumora_link::{ShotDone, ShotTo, ShotWanted, ShotWhat};
use zbus::message::Header;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant, fdo};

use crate::common::{Answer, FAILED, GIVEN, LEFT, Values, is_from_portal, option};
use crate::request::{Place, ask};

pub struct Screenshot(pub Place);

#[zbus::interface(name = "org.freedesktop.impl.portal.Screenshot")]
impl Screenshot {
    async fn screenshot(
        &self,
        handle: OwnedObjectPath,
        program: &str,
        _window: &str,
        options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        let chooses = option(&options, "interactive").unwrap_or(false);
        let what = if chooses { ShotWhat::Choose } else { ShotWhat::Screen };
        Ok(answer(ask(connection, &handle, &self.0, wanted(program, what)).await))
    }

    async fn pick_color(
        &self,
        handle: OwnedObjectPath,
        program: &str,
        _window: &str,
        _options: Values,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] connection: &Connection,
    ) -> fdo::Result<Answer> {
        is_from_portal(&header, connection).await?;
        Ok(answer(ask(connection, &handle, &self.0, wanted(program, ShotWhat::Color)).await))
    }

    /// From 2 on the portal would ask by itself, and only once for each program.
    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        1
    }
}

/// The portal does not know the names of all programs that are not in a container. Then the name is empty.
fn wanted(program: &str, what: ShotWhat) -> ShotWanted {
    ShotWanted { what, to: ShotTo::Asker, who: Some(clean(program)), ..ShotWanted::default() }
}

fn answer(done: Result<ShotDone, String>) -> Answer {
    let given = |name: &str, value: OwnedVariant| (GIVEN, Values::from([(name.to_string(), value)]));
    match done {
        Ok(ShotDone::Saved(file)) => given("uri", zbus::Str::from(address_of(&file)).into()),
        Ok(ShotDone::Color([red, green, blue])) => {
            let part = |part: u8| f64::from(part) / 255.0;
            let color = Variant::from((part(red), part(green), part(blue)));
            // Numbers have nothing that could go wrong.
            color.try_into().map_or_else(|_| (FAILED, Values::new()), |color| given("color", color))
        }
        Ok(ShotDone::Left | ShotDone::Copied | ShotDone::Film(_)) => (LEFT, Values::new()),
        Err(error) => {
            complain!("plumora-portal: no picture for a program: {error}");
            (FAILED, Values::new())
        }
    }
}

#[cfg(test)]
#[path = "screenshot_tests.rs"]
mod tests;
