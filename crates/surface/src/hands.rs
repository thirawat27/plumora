//! Passes on the events of Wayland about fingers, input methods, and what is copied or carried.

use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_touch::{self, WlTouch};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{self, ZwpTextInputV3};

use crate::carrying::CarryEvent;
use crate::state::{Event, State};

impl Dispatch<WlTouch, ()> for State {
    fn event(state: &mut Self, _: &WlTouch, event: wl_touch::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_touch::Event::Down { serial, .. } = event {
            // As a click it opens popups, and moves windows.
            (state.last, state.pointer.click) = (Some(serial), Some(serial));
        }
        if let Some((id, told)) = state.touch.told(event, |surface| state.layers.of(surface)) {
            state.events.push(Event::Touch(id, told));
        }
    }
}

impl Dispatch<ZwpTextInputV3, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some((id, written)) = state.method.told(event, |surface| state.layers.of(surface)) {
            state.events.push(Event::Written(id, written));
        }
    }
}

impl Dispatch<WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Some((id, told)) = state.carrying.device_told(&event, |surface| state.layers.of(surface)) {
            state.events.push(Event::Carried(id, told));
        }
        match event {
            wl_data_device::Event::Enter { id: Some(offer), .. } if state.carrying.holds(&offer) => {
                state.clipboard.forget(&offer);
            }
            event => state.clipboard.device_told(event),
        }
    }

    event_created_child!(State, WlDataDevice, [wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ())]);
}

impl Dispatch<WlDataOffer, ()> for State {
    fn event(
        state: &mut Self,
        object: &WlDataOffer,
        event: wl_data_offer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.clipboard.offer_told(object, event);
    }
}

impl Dispatch<WlDataSource, ()> for State {
    fn event(
        state: &mut Self,
        object: &WlDataSource,
        event: wl_data_source::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.clipboard.has(object) {
            state.clipboard.source_told(object, event);
        } else if let Some(from) = state.carrying.source_told(object, event) {
            state.events.push(Event::Carried(from, CarryEvent::Ended));
        }
    }
}

delegate_noop!(State: WlDataDeviceManager);
delegate_noop!(State: ZwpTextInputManagerV3);
