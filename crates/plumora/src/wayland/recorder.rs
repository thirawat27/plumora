//! Every key for the settings while they record a shortcut, also those that the compositor would act on.

use super::*;
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1 as Manager,
    zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1 as Inhibitor,
};

/// Asks the compositor for all keys. Without this protocol the settings have buttons for Ctrl and the like.
#[derive(Default)]
pub(super) struct Recorder {
    manager: Option<Manager>,
    now: Option<Inhibitor>,
}

impl Recorder {
    pub(super) fn new(globals: &GlobalList, handle: &QueueHandle<Desktop>) -> Self {
        Self { manager: globals.bind(handle, 1..=1, ()).ok(), now: None }
    }

    pub(super) fn is_possible(&self) -> bool {
        self.manager.is_some()
    }
}

impl Desktop {
    pub(super) fn follow_recorder(&mut self, handle: &QueueHandle<Self>) {
        let is_wanted = self.shell.is_recording();
        if is_wanted == self.recorder.now.is_some() {
            return;
        }
        if let Some(now) = self.recorder.now.take() {
            now.destroy();
        }
        let pane = self.panes.iter().find(|pane| pane.spot.view == View::Settings && !pane.leaving);
        if let (true, Some(manager), Some(pane), Some(seat)) =
            (is_wanted, &self.recorder.manager, pane, &self.seat)
        {
            self.recorder.now = Some(manager.inhibit_shortcuts(&pane.surface, seat, handle, ()));
        }
    }

    /// Gives a key to the settings if they record one. Whether they did.
    pub(super) fn record(&mut self, code: u32, down: bool) -> bool {
        if !self.shell.is_recording() {
            return false;
        }
        if let Some(name) = self.keys.as_ref().and_then(|keys| keys.name(code)) {
            self.shell.record_key(&name, down);
            self.refresh();
        }
        true
    }

    /// Shows what is held, before the last key comes.
    pub(super) fn record_held(&mut self) {
        if self.shell.is_recording()
            && let Some(keys) = &self.keys
        {
            self.shell.hold_keys(keys.held());
            self.refresh();
        }
    }
}

delegate_noop!(Desktop: Manager);
delegate_noop!(Desktop: ignore Inhibitor);
