//! Pictures of screens and windows over this connection, one or many.

use std::time::Duration;

use wayland_client::globals::BindError;
use wayland_protocols::ext::image_capture_source::v1::client::ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1 as OfWindows;
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1;
use wayland_protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1 as OfScreens;

use super::Client;
use crate::captures::WindowPicture;
use crate::cast::{Cast, CastOf, CastSaid, CastTo};
use crate::distant::Distant;
use crate::error::Error;
use crate::screens::ScreenId;
use crate::shots::{self, ScreenPicture};

/// Nobody notices a picture that takes longer as the one of now.
const GLANCE: Duration = Duration::from_millis(300);

impl Client {
    /// How all screens look now, with every pixel, and with the pointer if somebody wants that. It waits for them. Before
    /// it, everything is known that the window manager has told.
    pub fn shoot(&mut self, with_pointer: bool) -> Result<Vec<ScreenPicture>, Error> {
        // What this program has just closed must not be in it.
        self.state.going.end();
        self.queue.roundtrip(&mut self.state)?;
        let screens = &self.state.screens;
        let outputs: Vec<_> = screens.known().filter_map(|it| Some((it.id, screens.output(it.id)?))).collect();
        let wanted = ((u32::MAX, u32::MAX), shots::PATIENCE);
        shots::shoot(&self.connection, &self.offered, &outputs, with_pointer, wanted)
    }

    /// The same of one screen, for somebody who waits for it: only so many times smaller, and nothing if that takes long.
    pub fn glance(&mut self, screen: ScreenId, smaller: u32) -> Option<WindowPicture> {
        self.state.going.end();
        let (width, height) = self.state.screens.known().find(|it| it.id == screen)?.size?;
        let outputs = [(screen, self.state.screens.output(screen)?)];
        let wanted = ((width / smaller, height / smaller), GLANCE);
        let shots = shots::shoot(&self.connection, &self.offered, &outputs, false, wanted);
        shots.ok()?.pop().map(|shot| shot.picture)
    }

    /// Moving pictures of one screen or window. Nothing if it has gone.
    pub fn cast(
        &self,
        of: CastOf,
        with_pointer: bool,
        to: CastTo,
        tell: impl Fn(CastSaid) + Send + 'static,
    ) -> Result<Cast, Error> {
        Cast::begin(&self.connection, &self.offered, self.cast_source(of)?, with_pointer, to, tell)
    }

    /// Whoever looks at it sees this from now on.
    pub fn recast(&self, cast: &Cast, of: CastOf) -> Result<(), Error> {
        cast.show(self.cast_source(of)?);
        Ok(())
    }

    /// Somebody far away uses the pointer and the keyboard from now on, until this is dropped. The places that they point at
    /// are on one of these screens. `layouts` and `variants` are as in [`Board::new`](crate::Board::new).
    pub fn lend(&self, screens: &[ScreenId], layouts: &str, variants: &str) -> Result<Distant, Error> {
        let seat = self.seat.as_ref().ok_or_else(|| Error::Unable("wl_seat".into()))?;
        let outputs = screens.iter().filter_map(|id| Some((*id, self.state.screens.output(*id)?))).collect::<Vec<_>>();
        let handle = self.queue.handle();
        Distant::new(&self.connection, (&self.offered, seat), &outputs, (layouts, variants), &handle)
    }

    fn cast_source(&self, of: CastOf) -> Result<ExtImageCaptureSourceV1, Error> {
        let (handle, gone) = (self.queue.handle(), || Error::Unable("it is not there any more".into()));
        let unable = |error: BindError| Error::Unable(format!("no pictures: {error}"));
        match of {
            CastOf::Screen(screen) => {
                let all: OfScreens = self.offered.bind(&handle, 1..=1, ()).map_err(unable)?;
                let source = all.create_source(self.state.screens.output(screen).ok_or_else(gone)?, &handle, ());
                all.destroy();
                Ok(source)
            }
            CastOf::Window(window) => {
                let all: OfWindows = self.offered.bind(&handle, 1..=1, ()).map_err(unable)?;
                let source = all.create_source(self.state.windows.listed(window).ok_or_else(gone)?, &handle, ());
                all.destroy();
                Ok(source)
            }
        }
    }
}
