//! Passes on the events of Wayland about fingers, input methods, and what is copied or carried.

use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::WlDataDeviceManager;
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_data_source::{self, WlDataSource};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::protocol::wl_touch::{self, WlTouch};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{self, ZwpTextInputV3};

use crate::carrying::CarryEvent;
use crate::protocol::typing::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use crate::protocol::typing::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;
use crate::protocol::writing::zwp_input_method_manager_v2::ZwpInputMethodManagerV2;
use crate::protocol::writing::zwp_input_method_v2::{self, ZwpInputMethodV2};
use crate::state::{Event, State};

impl Dispatch<WlTouch, ()> for State {
    fn event(state: &mut Self, _: &WlTouch, event: wl_touch::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_touch::Event::Down { serial, .. } = event {
            // As a click it opens popups, and moves windows.
            (state.last, state.pointer.click) = (Some(serial), Some(serial));
        }
        let layer_of = |surface: &WlSurface| state.layers.of(surface);
        let rolled = state.touch.rolled(&event, layer_of);
        let told = state.touch.told(event, layer_of);
        state.events.extend(rolled.into_iter().chain(told).map(|(id, told)| Event::Touch(id, told)));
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
        let has_files = |offer: &WlDataOffer| state.clipboard.brings_files(offer);
        let told = state.carrying.device_told(&event, has_files, |surface| state.layers.of(surface));
        if let Some((id, told)) = told {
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
        state.carrying.offer_told(object, &event);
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
delegate_noop!(State: ZwpVirtualKeyboardManagerV1);
delegate_noop!(State: ZwpVirtualKeyboardV1);
delegate_noop!(State: ZwpInputMethodManagerV2);

impl Dispatch<ZwpInputMethodV2, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpInputMethodV2,
        event: zwp_input_method_v2::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        state.events.extend(state.writer.told(&event).map(Event::Writes));
    }
}
