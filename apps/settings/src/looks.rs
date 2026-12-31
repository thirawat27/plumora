//! The look of the desktop as one file: written there, or taken from there.

use std::fs;
use std::path::PathBuf;

use alovira::{TextField, Ui, Widgets};
use plumora_base::write_whole;
use plumora_look::programs::{home, own_folder};
use plumora_look::settings::{Settings, pack, unpack};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::row;

pub const NAME: &str = to_say("The look as a file");
const USUAL: &str = "~/Plumora.look";

/// What came of it, said below the name.
#[derive(Clone, Default)]
struct Done(String);

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let id = ui.name("look");
    let mut path: String = ui.ctx.get(id);
    if path.is_empty() {
        path = USUAL.into();
    }
    let Done(said) = ui.ctx.get(id.with("done"));
    let note = if said.is_empty() { here.say("To keep it, or to give it to somebody") } else { said };
    row(ui, here, &here.say(NAME), &note, |ui, here| {
        ui.add(TextField::new(here.say("Where the file is").as_str(), &mut path).width(220.0));
        let done = if ui.button(&*here.say("Save")).clicked {
            Some((save(&path), "It is saved"))
        } else if ui.button(&*here.say("Open")).clicked {
            Some((open(&path), "The desktop looks like that now"))
        } else {
            None
        };
        if let Some((done, said)) = done {
            let said = done
                .map_or_else(|why| here.fill("That did not work: {reason}", &[("reason", &why)]), |()| here.say(said));
            ui.ctx.set(id.with("done"), Done(said));
        }
    });
    ui.ctx.set(id, path);
}

fn place_of(path: &str) -> PathBuf {
    path.strip_prefix("~/").map_or_else(|| PathBuf::from(path), |rest| home().join(rest))
}

fn save(path: &str) -> Result<(), String> {
    let settings = Settings::load(&Settings::place()?).map_err(|error| error.to_string())?;
    let look = pack(&settings, &home()).map_err(|error| error.to_string())?;
    write_whole(&place_of(path), look.as_bytes()).map_err(|error| error.to_string())
}

/// The daemon sees the new file with the settings by itself.
fn open(path: &str) -> Result<(), String> {
    let text = fs::read_to_string(place_of(path)).map_err(|error| error.to_string())?;
    let place = Settings::place()?;
    let mut settings = Settings::load(&place).map_err(|error| error.to_string())?;
    let data = own_folder(&|name| std::env::var_os(name), "XDG_DATA_HOME", ".local/share").ok_or("HOME is not set")?;
    unpack(&text, &mut settings, &data.join("plumora/pictures"))?;
    settings.save(&place).map_err(|error| error.to_string())
}
