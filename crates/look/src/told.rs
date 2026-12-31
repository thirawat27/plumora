//! What a screen reader says of the parts that are drawn by hand. Nothing of it is made while nobody listens.

use std::hash::Hash;

use alovira::access::{AccessNode, Role};
use alovira::{Rect, Response, Ui};

/// A button with this name.
pub fn told(ui: &mut Ui, response: &Response, place: Rect, name: &str) {
    ui.describe(|| AccessNode::new(response.id, Role::Button, place, name));
}

/// One of several that the arrow keys go through. The reader says the marked one, although a field may have the keyboard.
pub fn told_choice(ui: &mut Ui, response: &Response, place: Rect, name: &str, is_marked: bool) {
    ui.describe(|| AccessNode::new(response.id, Role::ListItem, place, name).selected(is_marked));
}

/// Words that nobody can click.
pub fn told_text(ui: &mut Ui, id: impl Hash, place: Rect, text: &str) {
    let id = ui.name(id);
    ui.describe(|| AccessNode::new(id, Role::Label, place, text));
}

/// Words above a part.
pub fn told_heading(ui: &mut Ui, id: impl Hash, place: Rect, text: &str) {
    let id = ui.name(id);
    ui.describe(|| AccessNode::new(id, Role::Heading, place, text));
}
