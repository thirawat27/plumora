//! What comes of a click on a notice, and the answer that somebody writes to it.

use alovira::Ui;
use alovira::input::Key;
use plumora_base::complain;
use plumora_look::link::{Act, NoticeAct, Sender};
use plumora_look::programs::{StartError, open};
use plumora_look::surface::Wish;
use plumora_look::{Desktop, Field, open_folder};

use crate::card::{Does, LONGEST};

/// What somebody writes to one of them.
pub struct Reply {
    pub number: u32,
    pub field: Field,
    had_keys: bool,
}

impl Reply {
    pub fn new(number: u32) -> Self {
        Self { number, field: Field::new(None, LONGEST), had_keys: false }
    }
}

/// Enter sends the answer, and Escape leaves it. So does a click elsewhere as long as nothing is written.
pub fn follow_keys(ui: &mut Ui, reply: &mut Option<Reply>) -> Option<(u32, Does)> {
    let reply = reply.as_mut()?;
    let is_focused = ui.ctx.input.focused;
    reply.had_keys |= is_focused;
    let is_left = reply.had_keys && !is_focused && reply.field.text().is_empty();
    if ui.ctx.input.take_key(Key::Escape) || is_left {
        return Some((reply.number, Does::Leave));
    }
    ui.ctx.input.take_key(Key::Enter).then_some((reply.number, Does::Send))
}

/// Says whether a program comes to the front after it.
pub fn act(
    ui: &mut Ui,
    reply: &mut Option<Reply>,
    (number, from): (u32, Option<&Sender>),
    does: Does,
    desktop: &mut Desktop,
) -> bool {
    match does {
        Does::Close => {
            desktop.act(Act::Notice(NoticeAct::Close(number)));
        }
        Does::Choose(button) => {
            desktop.act_with_pass(move |token| Act::Notice(NoticeAct::Choose { number, button, token }));
            return true;
        }
        Does::Open(file) => {
            tell(open(&file));
            desktop.act(Act::Notice(NoticeAct::Close(number)));
            return true;
        }
        Does::Folder(file) => {
            tell(open_folder(file.parent().unwrap_or(&file), &desktop.programs));
            desktop.act(Act::Notice(NoticeAct::Close(number)));
            return true;
        }
        Does::Raise => {
            let is_raised = raise(from.map_or("", |from| &from.program), desktop);
            desktop.act(Act::Notice(NoticeAct::Close(number)));
            return is_raised;
        }
        Does::Reply => {
            reply.insert(Reply::new(number)).field.begin(ui.ctx.time());
            // The keys belong to the field now.
            ui.ctx.set_focus(None);
            ui.ctx.request_repaint();
        }
        Does::Send => {
            let Some(reply) = reply.take_if(|reply| !reply.field.text().trim().is_empty()) else { return false };
            let text = reply.field.text().trim().to_string();
            desktop.act(Act::Notice(NoticeAct::Reply { number, text }));
        }
        Does::Leave => {
            *reply = None;
            ui.ctx.request_repaint();
        }
    }
    false
}

fn tell(opened: Result<(), StartError>) {
    if let Err(error) = opened {
        complain!("plumora-bar: {error}");
    }
}

/// Brings the window of a program to the front, if it has one. Says whether it has.
pub fn raise(wanted: &str, desktop: &mut Desktop) -> bool {
    let is_its = |window: &str| {
        let program = desktop.programs.of_window(window).map_or(window, |program| program.id.as_str());
        !wanted.is_empty() && program.eq_ignore_ascii_case(wanted)
    };
    let window = desktop.windows.iter().find(|window| is_its(&window.program)).map(|window| window.id);
    if let Some(window) = window {
        desktop.wish(window, Wish::Use);
    }
    window.is_some()
}
