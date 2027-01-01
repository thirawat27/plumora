//! The keys of the start menu.

use alovira::Ui;
use alovira::input::Key;

use crate::grid::Way;

/// The keys that belong to the menu, and not to the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Go(Way),
    Choose,
    /// What else can be done with it.
    More,
    Leave,
}

/// Takes the keys of the menu before the field sees them. While there is a text, the arrows go through that.
pub fn take_keys(ui: &mut Ui, has_text: bool, is_mirrored: bool) -> Vec<Wanted> {
    let has_text = has_text || !ui.ctx.input.text.is_empty();
    let (on, back) = if is_mirrored { (Way::Back, Way::On) } else { (Way::On, Way::Back) };
    let mut wanted = Vec::new();
    for key in ui.ctx.input.take_keys() {
        wanted.push(match key {
            Key::Up => Wanted::Go(Way::Up),
            Key::Down => Wanted::Go(Way::Down),
            Key::PageUp => Wanted::Go(Way::PageUp),
            Key::PageDown => Wanted::Go(Way::PageDown),
            Key::Right if !has_text => Wanted::Go(on),
            Key::Left if !has_text => Wanted::Go(back),
            Key::Home if !has_text => Wanted::Go(Way::First),
            Key::End if !has_text => Wanted::Go(Way::Last),
            Key::Enter => Wanted::Choose,
            Key::Escape => Wanted::Leave,
            Key::Tab => Wanted::More,
            other => {
                ui.ctx.input.apply(&alovira::input::Event::Key(other), 0.0);
                continue;
            }
        });
    }
    wanted
}
