//! What somebody does with the keys and the pointer, in the words of Alovira.

use alovira::input::{self, Event as Input, Modifiers};
use alovira::{Cursor, vec2};
use plumora_surface::{Button, Held, Key, KeyEvent, PointerEvent, Shape};

pub(crate) fn pressed(told: KeyEvent) -> impl Iterator<Item = Input> {
    let (first, second) = match told {
        KeyEvent::Came => (Some(Input::Focus(true)), None),
        KeyEvent::Left => (Some(Input::Focus(false)), None),
        KeyEvent::Held(Held { shift, ctrl, alt, .. }) => {
            (Some(Input::Modifiers(Modifiers { shift, ctrl, alt, command: ctrl })), None)
        }
        KeyEvent::Pressed { key, text } => {
            (key.map(|key| Input::Key(key_of(key))), text.map(|text| Input::Text(text.into())))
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
        PointerEvent::Button { .. } => return None,
        // Wayland tells how far the finger or the wheel goes, and Alovira wants to know where the page goes.
        PointerEvent::Scrolled(right, down) => Input::Scroll(vec2(-right, -down)),
    })
}

/// The same key for Alovira. It has none for those that write nothing.
fn key_of(key: Key) -> input::Key {
    match key {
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
    }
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
        _ => Shape::Arrow,
    }
}
