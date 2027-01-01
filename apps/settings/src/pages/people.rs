//! The people who use the computer, and who of them may change it.

use alovira::{ResponseExt, TextField, Ui, Widgets, vec2};
use plumora_base::forget;
use plumora_look::words::to_say;
use plumora_look::{Icon, show_face};

use super::{fingers, tokens};
use crate::face;
use crate::here::Here;
use crate::people::{Form, Person, Twice, add, is_login, login_of, read, remove, set_admin, set_name, set_password};
use crate::rows::{card, failed, file as file_row, missing, press, row, toggle};
use crate::service::{Service, Why, change_on_bus, read_on_bus};

const NAME: &str = to_say("Name");
const PASSWORD: &str = to_say("Password");
const OTHERS: &str = to_say("Other people");
const ADD: &str = to_say("Add a person");
const ADMIN: &str = to_say("Administrator");
const PICTURE: &str = to_say("Picture of the account");
const FIELD: f32 = 220.0;
const FACE: f32 = 40.0;

pub const FINDS: &[&str] =
    &[NAME, PASSWORD, OTHERS, ADD, ADMIN, PICTURE, fingers::HEADING, tokens::HEADING, to_say("User account")];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.people.get_or_insert_with(|| Service::new(|| read_on_bus(read))).look(ui);
    failed(ui, here, told.why.as_ref());
    let Some(people) = &told.is else {
        let text = here.say("The accounts cannot be changed here. It needs the accounts service, accountsservice.");
        missing(ui, here, &text);
        // These two need nothing of it.
        fingers::draw(ui, here);
        return tokens::draw(ui, here);
    };
    for person in people.iter().filter(|person| person.is_own) {
        one(ui, here, person);
    }
    fingers::draw(ui, here);
    tokens::draw(ui, here);
    if people.iter().any(|person| !person.is_own) {
        let heading = here.say(OTHERS);
        here.heading(ui, &heading);
    }
    for person in people.iter().filter(|person| !person.is_own) {
        ui.keyed(person.number, |ui| one(ui, here, person));
    }
    if let Some(Form::Add { .. }) = here.computer.form {
        new_one(ui, here);
    } else {
        let name = here.say(ADD);
        if press(ui, here, &name) {
            let (name, login) = (String::new(), String::new());
            here.computer.form = Some(Form::Add { name, login, new: Twice::default(), is_admin: false });
        }
    }
}

fn change(here: &Here, job: impl FnOnce(&zbus::Connection) -> zbus::Result<()> + Send + 'static) {
    if let Some(service) = &here.computer.people {
        service.change(|| change_on_bus(job));
    }
}

fn one(ui: &mut Ui, here: &mut Here, person: &Person) {
    let mut form = here.computer.form.take();
    card(ui, here, |ui, here| {
        let kind = here.say(if person.is_admin { ADMIN } else { "Not an administrator" });
        row(ui, here, &person.name, &format!("{} · {kind}", person.login), |ui, here| {
            if !person.is_own && ui.icon_button(alovira::Icon::Trash).tooltip(ui, &here.say("Remove")).clicked {
                form = Some(Form::Remove(person.number));
            }
        });
        if matches!(&form, Some(Form::Remove(number)) if *number == person.number) {
            removing(ui, here, person, &mut form);
        }
        if person.is_own {
            picture(ui, here, person);
            naming(ui, here, person, &mut form);
        } else {
            let name = here.say(ADMIN);
            let note = here.say("May change the computer for everybody");
            row(ui, here, &name, &note, |ui, here| {
                if let Some(is) = toggle(ui, &name, person.is_admin) {
                    let place = person.place.clone();
                    change(here, move |connection| set_admin(connection, &place, is));
                }
            });
        }
        password(ui, here, person, &mut form);
    });
    here.computer.form = form;
}

fn removing(ui: &mut Ui, here: &mut Here, person: &Person, form: &mut Option<Form>) {
    let name = here.fill("Remove {name}?", &[("name", &person.name)]);
    let note = here.say("Files that are removed cannot be brought back");
    row(ui, here, &name, &note, |ui, here| {
        let mut with_files = None;
        if ui.button(&*here.say("Remove the files, too")).clicked {
            with_files = Some(true);
        }
        if ui.button(&*here.say("Keep the files")).clicked {
            with_files = Some(false);
        }
        if ui.prominent_button(&*here.say("Cancel")).clicked {
            *form = None;
        }
        if let Some(with_files) = with_files {
            let number = person.number;
            change(here, move |connection| remove(connection, number, with_files));
            *form = None;
        }
    });
}

fn picture(ui: &mut Ui, here: &mut Here, person: &Person) {
    let (name, open) = (here.say(PICTURE), ui.name("is a picture chosen"));
    let mut is_open: bool = ui.ctx.get(open);
    // The one of before stays with its number in the memory of the window.
    let file = face::place();
    let changed = file.metadata().and_then(|it| it.modified()).ok();
    let changed = changed.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
    row(ui, here, &name, "", |ui, here| {
        if let Some(changed) = changed {
            let place = ui.allocate(vec2(FACE, FACE));
            show_face(ui, place, 0.5 * FACE, &Icon::File(file.into(), changed.as_millis() as u32));
            if ui.icon_button(alovira::Icon::Trash).tooltip(ui, &here.say("Remove")).clicked {
                let place = person.place.clone();
                change(here, move |connection| face::remove(connection, &place));
            }
        }
        if ui.button(&*here.say("Change")).clicked {
            is_open = !is_open;
        }
    });
    if is_open && let Some(path) = file_row(ui, here, &here.say("Own picture"), "") {
        let (place, refused) = (person.place.clone(), here.say("This file is no picture."));
        if let Some(service) = &here.computer.people {
            service.change(move || {
                let png = face::cut(&path).ok_or(Why::Other(refused))?;
                change_on_bus(|connection| face::keep(connection, &place, &png))
            });
        }
        is_open = false;
    }
    ui.ctx.set(open, is_open);
}

fn naming(ui: &mut Ui, here: &mut Here, person: &Person, form: &mut Option<Form>) {
    let name = here.say(NAME);
    let mut typed = match form {
        Some(Form::Name(typed)) => std::mem::take(typed),
        _ => person.name.clone(),
    };
    row(ui, here, &name, "", |ui, here| {
        let field = ui.add(TextField::new(name.as_str(), &mut typed).width(FIELD).max_length(80));
        let is_new = !typed.trim().is_empty() && typed.trim() != person.name;
        if is_new && (field.submitted(ui) || ui.button(&*here.say("Save")).clicked) {
            let (place, name) = (person.place.clone(), typed.trim().to_string());
            change(here, move |connection| set_name(connection, &place, &name));
        }
        if is_new {
            *form = Some(Form::Name(std::mem::take(&mut typed)));
        } else if matches!(form, Some(Form::Name(_))) {
            *form = None;
        }
    });
}

fn password(ui: &mut Ui, here: &mut Here, person: &Person, form: &mut Option<Form>) {
    let is_open = matches!(form, Some(Form::Password { place, .. }) if *place == person.place);
    if !is_open {
        let name = here.say(PASSWORD);
        return row(ui, here, &name, "", |ui, here| {
            if ui.button(&*here.say("Change")).clicked {
                *form = Some(Form::Password { place: person.place.clone(), new: Twice::default() });
            }
        });
    }
    let Some(Form::Password { new, .. }) = form else { return };
    let is_entered = twice(ui, here, new);
    if let Some(is_wanted) = finish(ui, here, "Change", new.is_good(), is_entered) {
        if is_wanted {
            let (place, new) = (person.place.clone(), new.take());
            change(here, move |connection| {
                let done = set_password(connection, &place, &new);
                forget(new);
                done
            });
        }
        *form = None;
    }
}

/// Says whether Enter was pressed.
fn twice(ui: &mut Ui, here: &mut Here, new: &mut Twice) -> bool {
    let is_other = !new.0[1].is_empty() && !new.0[0].starts_with(&new.0[1]);
    let notes = ["", if is_other { "Both are not the same" } else { "" }];
    let mut is_entered = false;
    for (number, name) in [to_say("New password"), to_say("Once more")].into_iter().enumerate() {
        let (name, note) =
            (here.say(name), if notes[number].is_empty() { String::new() } else { here.say(notes[number]) });
        row(ui, here, &name, &note, |ui, _| {
            let field = TextField::new(name.as_str(), &mut new.0[number]).password().width(FIELD).max_length(500);
            is_entered |= ui.add(field).submitted(ui);
        });
    }
    is_entered
}

/// The buttons at the end. Says whether it is wanted, or no longer.
fn finish(ui: &mut Ui, here: &mut Here, does: &'static str, is_good: bool, is_entered: bool) -> Option<bool> {
    let mut wanted = (is_good && is_entered).then_some(true);
    row(ui, here, "", "", |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            wanted = Some(false);
        }
        if ui.prominent_button(&*here.say(does)).clicked && is_good {
            wanted = Some(true);
        }
    });
    wanted
}

fn new_one(ui: &mut Ui, here: &mut Here) {
    let Some(Form::Add { mut name, mut login, mut new, mut is_admin }) = here.computer.form.take() else { return };
    let heading = here.say(ADD);
    here.heading(ui, &heading);
    let mut wanted = None;
    card(ui, here, |ui, here| {
        let title = here.say(NAME);
        row(ui, here, &title, "", |ui, _| {
            let proposed = login_of(&name);
            ui.add(TextField::new(title.as_str(), &mut name).width(FIELD).max_length(80));
            if login == proposed {
                login = login_of(&name);
            }
        });
        let title = here.say("Name for the login");
        let note = here.say("Small letters from a to z, and numbers");
        row(ui, here, &title, &note, |ui, _| {
            ui.add(TextField::new(title.as_str(), &mut login).width(FIELD).max_length(31));
        });
        let is_entered = twice(ui, here, &mut new);
        let title = here.say(ADMIN);
        row(ui, here, &title, &here.say("May change the computer for everybody"), |ui, _| {
            is_admin = toggle(ui, &title, is_admin).unwrap_or(is_admin);
        });
        wanted = finish(ui, here, "Add", is_login(&login) && new.is_good(), is_entered);
    });
    match wanted {
        Some(true) => {
            let password = new.take();
            change(here, move |connection| {
                let done = add(connection, &login, name.trim(), is_admin, &password);
                forget(password);
                done
            });
        }
        Some(false) => {}
        None => here.computer.form = Some(Form::Add { name, login, new, is_admin }),
    }
}
