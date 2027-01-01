//! What somebody does with the keys and the pointer, in the words of Alovira.

use alovira::input::{self, Event as Input, Modifiers, Touch};
use alovira::{Cursor, Vec2, vec2};
use plumora_settings::{Does, SWIPES, Settings};
use plumora_surface::{Button, Held, Key, KeyEvent, PointerEvent, Shape, TouchEvent, Way, Written};

pub(crate) fn pressed(told: KeyEvent) -> impl Iterator<Item = Input> {
    let (first, second) = match told {
        KeyEvent::Came => (Some(Input::Focus(true)), None),
        KeyEvent::Left => (Some(Input::Focus(false)), None),
        KeyEvent::Held(Held { shift, ctrl, alt, .. }) => {
            (Some(Input::Modifiers(Modifiers { shift, ctrl, alt, command: ctrl })), None)
        }
        KeyEvent::Pressed { key, text } => {
            (key.and_then(key_of).map(Input::Key), text.map(|text| Input::Text(text.into())))
        }
    };
    first.into_iter().chain(second)
}

pub(crate) fn pointed(told: PointerEvent, zoom: f32) -> Option<Input> {
    Some(match told {
        PointerEvent::Moved(x, y) => Input::PointerMoved(vec2(x, y) / zoom),
        PointerEvent::Left => Input::PointerLeft,
        PointerEvent::Button { button: Button::Left, down: true } => Input::PointerDown,
        PointerEvent::Button { button: Button::Left, down: false } => Input::PointerUp,
        PointerEvent::Button { button: Button::Right, down: true } => Input::SecondaryClick,
        PointerEvent::Button { .. } | PointerEvent::Swiped { .. } => return None,
        // Wayland tells how far the finger or the wheel goes, and Alovira wants to know where the page goes.
        PointerEvent::Scrolled(right, down) => Input::Scroll(vec2(-right, -down)),
    })
}

pub(crate) fn touched(told: TouchEvent, zoom: f32) -> Input {
    // Where it was last is where it is lifted.
    const NOWHERE: Vec2 = Vec2 { x: f32::NAN, y: f32::NAN };
    match told {
        TouchEvent::Down(x, y) => Input::Touch(Touch::Down, vec2(x, y) / zoom),
        TouchEvent::Moved(x, y) => Input::Touch(Touch::Moved, vec2(x, y) / zoom),
        TouchEvent::Up => Input::Touch(Touch::Up, NOWHERE),
        TouchEvent::Canceled => Input::Touch(Touch::Canceled, NOWHERE),
    }
}

/// First what is finished, and then what is not.
pub(crate) fn written(told: Written) -> impl Iterator<Item = Input> {
    let Written { text, composing, caret } = told;
    let text = (!text.is_empty()).then_some(Input::Text(text));
    text.into_iter().chain([Input::Compose(composing, caret)])
}

/// What fingers ask for that swipe over a layer, in the words of the window manager. It leaves them to a layer that has the
/// keyboard, such as the overview.
pub(crate) fn asked(told: PointerEvent, settings: &Settings) -> Option<&'static str> {
    let PointerEvent::Swiped { fingers, way } = told else { return None };
    let all = SWIPES.get(usize::try_from(fingers).ok()?.checked_sub(3)?)?;
    let setting = match way {
        Way::Left => &all[0],
        Way::Right => &all[1],
        Way::Up => &all[2],
        Way::Down => &all[3],
    };
    match settings.get(setting) {
        Does::Overview => Some("overview open"),
        Does::Leave => Some("overview close"),
        _ => None,
    }
}

/// The same key for Alovira. It has none for those that write nothing.
fn key_of(key: Key) -> Option<input::Key> {
    Some(match key {
        Key::Char(' ') => input::Key::Space,
        Key::Char(sign) => input::Key::Char(sign),
        Key::Enter => input::Key::Enter,
        Key::Escape => input::Key::Escape,
        Key::Tab => input::Key::Tab,
        Key::Backspace => input::Key::Backspace,
        Key::Delete => input::Key::Delete,
        Key::Left => input::Key::Left,
        Key::Right => input::Key::Right,
        Key::Up => input::Key::Up,
        Key::Down => input::Key::Down,
        Key::Home => input::Key::Home,
        Key::End => input::Key::End,
        Key::PageUp => input::Key::PageUp,
        Key::PageDown => input::Key::PageDown,
        Key::Function(_) => return None,
    })
}

pub(crate) fn shape_of(cursor: Cursor) -> Shape {
    match cursor {
        Cursor::Hand => Shape::Hand,
        Cursor::Text => Shape::Text,
        Cursor::Grab => Shape::Grab,
        Cursor::ResizeHorizontal => Shape::Wider,
        Cursor::ResizeVertical => Shape::Higher,
        Cursor::ResizeDiagonal => Shape::Falling,
        Cursor::ResizeAntiDiagonal => Shape::Rising,
        Cursor::Crosshair => Shape::Cross,
        _ => Shape::Arrow,
    }
}

#[cfg(test)]
mod tests {
    use alovira::input::{Event, Input, Touch};
    use alovira::vec2;
    use plumora_settings::Settings;
    use plumora_surface::{PointerEvent, TouchEvent, Way, Written};

    use super::{asked, touched, written};

    #[test]
    fn a_finger_is_lifted_where_it_was() {
        let mut input = Input::new();
        for told in [TouchEvent::Down(20.0, 40.0), TouchEvent::Moved(40.0, 40.0), TouchEvent::Up] {
            input.apply(&touched(told, 2.0), 0.0);
        }
        assert_eq!((input.pointer, input.released, input.canceled), (Some(vec2(20.0, 20.0)), true, false));
        assert_eq!(touched(TouchEvent::Down(2.0, 4.0), 2.0), Event::Touch(Touch::Down, vec2(1.0, 2.0)));
    }

    #[test]
    fn what_is_finished_comes_before_what_is_not() {
        let told = Written { text: "日本".into(), composing: "ご".into(), caret: Some(3) };
        let wanted = [Event::Text("日本".into()), Event::Compose("ご".into(), Some(3))];
        assert_eq!(written(told).collect::<Vec<_>>(), wanted);
        assert_eq!(written(Written::default()).collect::<Vec<_>>(), [Event::Compose(String::new(), None)]);
    }

    #[test]
    fn fingers_ask_for_what_somebody_has_chosen() {
        let mut settings = Settings::default();
        let down = |fingers| PointerEvent::Swiped { fingers, way: Way::Down };
        assert_eq!(asked(down(3), &settings), Some("overview close"));
        assert_eq!([2, 4, 5].map(|fingers| asked(down(fingers), &settings)), [None; 3]);
        settings.set_typed("touchpad.three_down", "desktop").unwrap();
        settings.set_typed("touchpad.four_down", "leave").unwrap();
        assert_eq!([3, 4].map(|fingers| asked(down(fingers), &settings)), [None, Some("overview close")]);
    }
}
