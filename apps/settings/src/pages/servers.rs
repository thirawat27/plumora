//! Calendars on the internet: which accounts there are, how it goes with them, and a form for a new one.

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::hours;
use plumora_look::link::{Account, AccountAct, AccountStand, Accounts, Act, Provider, Secret};
use plumora_look::words::{self, to_say};

use crate::account::New;
use crate::here::Here;
use crate::rows::{card, one_of_said, press, row, toggle};

pub const TITLE: &str = to_say("Calendars on the internet");
pub const NEW_ONES: &str = to_say("New events come into");
const ADDRESS: &str = to_say("Address");
const EMAIL: &str = to_say("Email or user name");
const SUCH_AS: &str = to_say("Such as cloud.example.org");
const PASSWORD: &str = to_say("Password");
const ABOUT: &str = to_say(
    "Those of Nextcloud, iCloud, Fastmail and others with CalDAV can be here as well. \
     You can read and change them without the internet too.",
);
const FIELD: f32 = 260.0;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let Some(accounts) = here.computer.accounts.clone() else { return };
    let heading = here.say(TITLE);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        for account in &accounts.all {
            ui.keyed(&account.id, |ui| one(ui, here, account));
        }
        if accounts.all.is_empty() {
            let text = here.say(ABOUT);
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        } else {
            new_ones(ui, here, &accounts);
        }
    });
    let name = here.say("Add an account");
    if here.computer.new_account.is_some() {
        here.heading(ui, &name);
        card(ui, here, form);
    } else {
        ui.space(12.0);
        if press(ui, here, &name) {
            here.computer.new_account = Some(New::default());
        }
    }
}

fn one(ui: &mut Ui, here: &mut Here, account: &Account) {
    let host = account.address.split("://").last().unwrap_or_default().split('/').next().unwrap_or_default();
    // The domain of an email address says nothing new.
    let is_said = account.name.contains('@') && account.name.ends_with(host);
    let title = if is_said { account.name.clone() } else { format!("{} · {host}", account.name) };
    let note = note(here, account);
    row(ui, here, &title, &note, |ui, here| {
        let tip = here.say("Remove the account from this computer");
        if ui.icon_button(Icon::Trash).tooltip(ui, &tip).clicked {
            here.computer.leaving_account = Some(account.id.clone());
        }
        match account.stand {
            AccountStand::Busy | AccountStand::Password => {}
            AccountStand::Locked => {
                if ui.button(&*here.say("Open the keyring")).clicked {
                    here.act(Act::Account(AccountAct::Password { id: account.id.clone(), password: None }));
                }
            }
            _ => {
                if ui.button(&*here.say("Look now")).clicked {
                    here.act(Act::Account(AccountAct::Now));
                }
            }
        }
    });
    if here.computer.leaving_account.as_ref() == Some(&account.id) {
        leave(ui, here, account);
    }
    if account.is_forgotten && account.stand != AccountStand::Password {
        let text = here.say("No keyring: the password is asked for again after the next login");
        here.note(ui, &text);
        ui.space(8.0);
    }
    if account.stand == AccountStand::Password {
        password(ui, here, account);
    }
    if account.stand == AccountStand::NoCalendars {
        address(ui, here, account);
    }
    for calendar in &account.calendars {
        let note = if calendar.can_write { String::new() } else { here.say("Can only be read") };
        row(ui, here, &calendar.name, &note, |ui, here| {
            if let Some(is) = toggle(ui, &calendar.name, calendar.is_used) {
                let (id, folder) = (account.id.clone(), calendar.folder.clone());
                here.act(Act::Account(AccountAct::Use { id, folder, is }));
            }
        });
    }
}

fn note(here: &Here, account: &Account) -> String {
    match &account.stand {
        AccountStand::Busy => here.say("The server is being asked"),
        AccountStand::Fine => synced(here, account),
        AccountStand::Password => here.say("The user name or the password is not right"),
        AccountStand::Locked => here.say("The keyring with the password is locked"),
        AccountStand::Away => here.say("No answer. Changes wait here"),
        AccountStand::NoCalendars => here.say("There is no calendar at this address"),
        AccountStand::ReadOnly => here.say("You have changed one that can only be read"),
        AccountStand::Other(why) => here.fill("This did not work: {why}", &[("why", why)]),
    }
}

fn synced(here: &Here, account: &Account) -> String {
    let time = account.synced.and_then(|time| jiff::Timestamp::from_second(time).ok());
    let Some(time) = time.map(|time| time.to_zoned_datetime(words::zone())) else { return String::new() };
    let all = &here.desktop.words;
    let clock = all.time(time.time(), hours(&here.desktop.settings, all), false);
    let day = all.near(time.date(), words::now().date());
    here.fill("The same on both sides: {day}, {time}", &[("day", &day), ("time", &clock)])
}

fn leave(ui: &mut Ui, here: &mut Here, account: &Account) {
    let (name, note) = (here.say("Remove the account?"), here.say("Its events stay on the server"));
    row(ui, here, &name, &note, |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            here.computer.leaving_account = None;
        }
        if ui.prominent_button(&*here.say("Remove")).clicked {
            here.computer.leaving_account = None;
            here.act(Act::Account(AccountAct::Remove(account.id.clone())));
        }
    });
}

/// Another one for an account that is there already.
fn password(ui: &mut Ui, here: &mut Here, account: &Account) {
    let mut typed = match here.computer.account_password.take() {
        Some((id, typed)) if id == account.id => typed,
        other => {
            here.computer.account_password = other;
            String::new()
        }
    };
    let name = here.say(PASSWORD);
    row(ui, here, &name, "", |ui, here| {
        let field = ui.add(TextField::new(name.as_str(), &mut typed).password().width(FIELD));
        let is_sent = ui.prominent_button(&*here.say("Log in")).clicked || field.submitted(ui);
        if is_sent && !typed.is_empty() {
            let password = Some(Secret(std::mem::take(&mut typed)));
            here.act(Act::Account(AccountAct::Password { id: account.id.clone(), password }));
        }
    });
    if !typed.is_empty() {
        here.computer.account_password = Some((account.id.clone(), typed));
    }
}

/// Nobody has found the server, or there is no calendar on it.
fn address(ui: &mut Ui, here: &mut Here, account: &Account) {
    let mut typed = match here.computer.account_address.take() {
        Some((id, typed)) if id == account.id => typed,
        _ => String::new(),
    };
    let (name, note) = (here.say(ADDRESS), here.say(SUCH_AS));
    row(ui, here, &name, &note, |ui, here| {
        let field = ui.add(TextField::new(name.as_str(), &mut typed).width(FIELD));
        let is_sent = ui.prominent_button(&*here.say("Connect")).clicked || field.submitted(ui);
        if is_sent && !typed.trim().is_empty() {
            let address = std::mem::take(&mut typed);
            here.act(Act::Account(AccountAct::Address { id: account.id.clone(), address }));
        }
    });
    if !typed.is_empty() {
        here.computer.account_address = Some((account.id.clone(), typed));
    }
}

fn new_ones(ui: &mut Ui, here: &mut Here, accounts: &Accounts) {
    let far = accounts.all.iter().flat_map(|one| &one.calendars).filter(|one| one.is_used && one.can_write);
    let (folders, names): (Vec<_>, Vec<_>) = [(String::new(), here.say("Only this computer"))]
        .into_iter()
        .chain(far.map(|one| (one.folder.clone(), one.name.clone())))
        .unzip();
    let mut place = folders.iter().position(|folder| *folder == accounts.new_ones).unwrap_or(0);
    let name = here.say(NEW_ONES);
    row(ui, here, &name, "", |ui, here| {
        if one_of_said(ui, &name, &mut place, &names) {
            here.act(Act::Account(AccountAct::NewOnes(folders[place].clone())));
        }
    });
}

fn form(ui: &mut Ui, here: &mut Here) {
    let Some(mut new) = here.computer.new_account.take() else { return };
    let (mut is_open, mut is_sent) = (true, false);
    let provider = Provider::of(&new.name);
    let note = match provider {
        Some(Provider::Known(name, _)) => name.to_string(),
        Some(Provider::Closed(name)) => {
            here.fill("{name} lets no calendar program in with a password", &[("name", name)])
        }
        Some(Provider::Own) if !new.has_address => here.say("The server is found by itself"),
        _ => String::new(),
    };
    let name = here.say(EMAIL);
    row(ui, here, &name, &note, |ui, _| {
        is_sent |= ui.add(TextField::new(name.as_str(), &mut new.name).width(FIELD)).submitted(ui);
    });
    let name = here.say(PASSWORD);
    let note = match provider {
        Some(Provider::Known(..)) => here.say("Make one for apps in your account there"),
        _ => String::new(),
    };
    row(ui, here, &name, &note, |ui, _| {
        is_sent |= ui.add(TextField::new(name.as_str(), &mut new.password).password().width(FIELD)).submitted(ui);
    });
    if new.has_address {
        let (name, note) = (here.say(ADDRESS), here.say(SUCH_AS));
        row(ui, here, &name, &note, |ui, _| {
            is_sent |= ui.add(TextField::new(name.as_str(), &mut new.address).width(FIELD)).submitted(ui);
        });
    }
    let is_written = !(new.name.trim().is_empty() || new.password.is_empty());
    let is_found = matches!(provider, Some(Provider::Known(..) | Provider::Own));
    let is_whole = is_written && if new.has_address { !new.address.trim().is_empty() } else { is_found };
    // Who has a name of another kind has to say where the server is.
    new.has_address |= is_sent && is_written && provider.is_none();
    row(ui, here, "", "", |ui, here| {
        if ui.button(&*here.say("Cancel")).clicked {
            is_open = false;
        }
        if !new.has_address && ui.button(&*here.say("Enter the address of the server")).clicked {
            new.has_address = true;
        }
        ui.enabled(is_whole, |ui| is_sent |= ui.prominent_button(&*here.say("Log in")).clicked);
    });
    if is_sent && is_whole {
        let address = if new.has_address { new.address.trim().to_string() } else { String::new() };
        let (name, password) = (new.name.trim().to_string(), Secret(std::mem::take(&mut new.password)));
        here.act(Act::Account(AccountAct::Add { address, name, password }));
        is_open = false;
    }
    if is_open {
        here.computer.new_account = Some(new);
    }
}
