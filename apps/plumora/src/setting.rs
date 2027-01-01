//! The settings.

use std::io::{self, Write};

use plumora_link::{Act, Talk};
use plumora_settings::{ALL, Named, Setting, Settings, Switch, Value, called};
use serde_json::{Map, json};

use crate::failure::Failure;

const USUAL: &str = "usual";

pub fn load() -> Result<Settings, Failure> {
    let place = Settings::place().map_err(Failure::Failed)?;
    Settings::load(&place).map_err(|error| Failure::Failed(format!("{}: {error}", place.display())))
}

fn known(name: &str) -> Result<&'static dyn Named, Failure> {
    called(name)
        .ok_or_else(|| Failure::Asked(format!("there is no setting {name}: `plumora setting` shows all of them")))
}

pub fn as_json(value: &Value) -> serde_json::Value {
    match value {
        Value::String(text) => json!(text.value()),
        Value::Integer(number) => json!(number.value()),
        Value::Boolean(is) => json!(is.value()),
        Value::Array(all) => all.iter().map(as_json).collect(),
        Value::InlineTable(all) => all.iter().map(|(name, value)| (name.to_string(), as_json(value))).collect(),
        other => json!(other.to_string()),
    }
}

/// As it is typed.
pub fn plain(value: &Value) -> String {
    // Names have commas between them, and everything else is as in the file.
    let names = value.as_array().and_then(|all| all.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
    match (value.as_str(), names) {
        (Some(text), _) => text.into(),
        (None, Some(names)) => names.join(","),
        (None, None) => value.to_string(),
    }
}

pub fn all(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let settings = load()?;
    if json {
        let all: Map<_, _> = ALL.iter().map(|it| (it.name().into(), as_json(&settings.shown(*it)))).collect();
        writeln!(out, "{}", serde_json::Value::from(all))?;
        return Ok(());
    }
    let values: Vec<_> = ALL.iter().map(|it| (it, plain(&settings.shown(*it)))).collect();
    let (name, value) =
        values.iter().fold((0, 0), |(name, value), it| (name.max(it.0.name().len()), value.max(it.1.len())));
    for (setting, is) in values {
        writeln!(out, "{:name$}  {is:value$}  {}", setting.name(), setting.allowed())?;
    }
    Ok(())
}

pub fn one(out: &mut impl Write, name: &str, json: bool) -> Result<(), Failure> {
    let setting = known(name)?;
    let value = load()?.shown(setting);
    if json {
        writeln!(out, "{}", as_json(&value))?
    } else {
        writeln!(out, "{}", plain(&value))?
    }
    Ok(())
}

pub fn turn(setting: &'static Setting<Switch>) -> Result<(), Failure> {
    change(setting.name, if load()?.get(setting) { "off" } else { "on" })
}

pub fn change(name: &str, word: &str) -> Result<(), Failure> {
    let setting = known(name)?;
    let act = if word == USUAL {
        Act::Forget { name: name.into() }
    } else if setting.typed(word).is_some() {
        Act::Set { name: name.into(), word: word.into() }
    } else {
        return Err(Failure::Asked(format!("{name} has to be {}, or {USUAL}", setting.allowed())));
    };
    match plumora_link::socket().map_err(io::Error::other).and_then(|place| Talk::begin(&place)) {
        Ok(mut talk) => Ok(talk.act(act)?),
        // Without a desktop it counts when there is one.
        Err(_) => {
            let mut settings = load()?;
            if word == USUAL {
                settings.forget(name);
            } else {
                settings.set_typed(name, word).map_err(Failure::Failed)?;
            }
            Ok(settings.save(&Settings::place().map_err(Failure::Failed)?)?)
        }
    }
}

pub fn check(out: &mut impl Write) -> Result<(), Failure> {
    let wrong = load()?.wrong();
    for wrong in &wrong {
        writeln!(out, "{} {}", wrong.place, wrong.why)?;
    }
    match wrong.len() {
        0 => Ok(writeln!(out, "everything counts")?),
        1 => Err(Failure::Failed("this does not count".into())),
        count => Err(Failure::Failed(format!("these {count} do not count"))),
    }
}
