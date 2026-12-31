//! What an input method writes, such as fcitx5 or IBus: words that no keyboard has a key for.

use plumora_base::Area;
use wayland_client::globals::GlobalList;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::ZwpTextInputManagerV3;
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
    self, ChangeCause, ContentHint, ContentPurpose, ZwpTextInputV3,
};

use crate::layer::LayerId;

/// All of it is one step: first the text is written, and then something else is there that is not finished.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    /// Somebody still chooses the words for it.
    pub composing: String,
    /// The byte in it before which the caret stands.
    pub caret: Option<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct Method {
    input: Option<ZwpTextInputV3>,
    /// The layer that has the keyboard.
    on: Option<LayerId>,
    /// Where somebody writes on which layer, and what the input method knows of it.
    wanted: Option<(LayerId, Area)>,
    told: Option<(LayerId, Area)>,
    coming: Written,
}

impl Method {
    pub(crate) fn new<S>(list: &GlobalList, seat: Option<&WlSeat>, handle: &QueueHandle<S>) -> Self
    where
        S: Dispatch<ZwpTextInputManagerV3, ()> + Dispatch<ZwpTextInputV3, ()> + 'static,
    {
        let manager: Option<ZwpTextInputManagerV3> = list.bind(handle, 1..=1, ()).ok();
        Self { input: manager.zip(seat).map(|(all, seat)| all.get_text_input(seat, handle, ())), ..Self::default() }
    }

    /// Somebody writes at this place of a layer, or no longer on it.
    pub(crate) fn write_at(&mut self, id: LayerId, caret: Option<Area>) {
        match caret {
            Some(caret) => self.wanted = Some((id, caret)),
            None if self.wanted.is_some_and(|(known, _)| known == id) => self.wanted = None,
            None => return,
        }
        self.settle();
    }

    fn settle(&mut self) {
        let wanted = self.wanted.filter(|(id, _)| self.on == Some(*id));
        let Some(input) = self.input.as_ref().filter(|_| self.on.is_some() && self.told != wanted) else { return };
        match wanted {
            Some((_, at)) => {
                if self.told.is_none() {
                    input.enable();
                    input.set_content_type(ContentHint::None, ContentPurpose::Normal);
                    input.set_text_change_cause(ChangeCause::Other);
                }
                input.set_cursor_rectangle(at.x, at.y, at.width, at.height);
            }
            None => input.disable(),
        }
        input.commit();
        self.told = wanted;
    }

    /// `layer_of` knows to which layer a surface belongs.
    pub(crate) fn told(
        &mut self,
        event: zwp_text_input_v3::Event,
        layer_of: impl Fn(&WlSurface) -> Option<LayerId>,
    ) -> Option<(LayerId, Written)> {
        match event {
            zwp_text_input_v3::Event::Enter { surface } => {
                (self.on, self.told) = (layer_of(&surface), None);
                self.settle();
            }
            zwp_text_input_v3::Event::Leave { .. } => {
                let on = self.on.take();
                if self.told.take().is_some() {
                    if let Some(input) = &self.input {
                        input.disable();
                        input.commit();
                    }
                    // What was not finished is gone.
                    return Some((on?, Written::default()));
                }
            }
            zwp_text_input_v3::Event::PreeditString { text, cursor_begin, .. } => {
                self.coming.composing = text.unwrap_or_default();
                let is_place = |at: &usize| self.coming.composing.is_char_boundary(*at);
                self.coming.caret = usize::try_from(cursor_begin).ok().filter(is_place);
            }
            zwp_text_input_v3::Event::CommitString { text } => self.coming.text = text.unwrap_or_default(),
            // What was not said again since the last time is no longer so.
            zwp_text_input_v3::Event::Done { .. } => {
                let written = std::mem::take(&mut self.coming);
                return self.told.map(|(id, _)| (id, written));
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use plumora_base::Area;
    use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::Event;

    use super::{Method, Written};
    use crate::layer::LayerId;

    #[test]
    fn words_come_in_steps() {
        let on = LayerId::default();
        let mut method = Method { told: Some((on, Area::new(0, 0, 1, 1))), ..Method::default() };
        let mut told = |event| method.told(event, |_| None);
        let composing =
            |text: &str, at| Event::PreeditString { text: Some(text.into()), cursor_begin: at, cursor_end: at };
        assert_eq!(told(composing("にほ", 3)), None);
        let one = Written { composing: "にほ".into(), caret: Some(3), ..Written::default() };
        assert_eq!(told(Event::Done { serial: 1 }), Some((on, one)));
        // In the middle of a sign is no place, and neither is one before it.
        for at in [1, -1, 90] {
            told(composing("に", at));
            assert_eq!(told(Event::Done { serial: 1 }).unwrap().1.caret, None);
        }
        told(Event::CommitString { text: Some("日本".into()) });
        assert_eq!(told(Event::Done { serial: 1 }), Some((on, Written { text: "日本".into(), ..Written::default() })));
        assert_eq!(told(Event::Done { serial: 1 }), Some((on, Written::default())));
    }
}
