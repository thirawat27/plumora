//! What has been copied.

use std::io::Write;
use std::time::{Duration, Instant};

use plumora_link::{Act, Clip, ClipAct, ClipWhat, State, Talk, Topic};
use serde_json::{Value, json};

use crate::failure::Failure;

/// The daemon tells what it has at once.
const PATIENCE: Duration = Duration::from_secs(5);

pub fn act(does: ClipAct) -> Result<(), Failure> {
    Ok(talk()?.act(Act::Clip(does))?)
}

/// By the number that the list shows.
pub fn take(number: &str) -> Result<(), Failure> {
    let wrong = || Failure::Asked(format!("nothing has the number {number}: `plumora clips` lists them"));
    let number = number.parse().map_err(|_| wrong())?;
    let is_it = |clip: &Clip| clip.number == number && clip.what != ClipWhat::Secret;
    if !all(&mut talk()?)?.iter().any(is_it) {
        return Err(wrong());
    }
    act(ClipAct::Take(number))
}

/// The newest first.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for clip in all(&mut talk()?)? {
        if json {
            writeln!(out, "{}", as_json(&clip))?;
        } else {
            writeln!(out, "{:>5}  {}", clip.number, as_words(&clip.what))?;
        }
    }
    Ok(())
}

fn talk() -> Result<Talk, Failure> {
    let place = plumora_link::socket().map_err(Failure::Failed)?;
    Talk::begin(&place).map_err(|error| Failure::Failed(format!("no desktop answers: {error}")))
}

fn all(talk: &mut Talk) -> Result<Vec<Clip>, Failure> {
    talk.follow(&[Topic::Clips])?;
    let end = Instant::now() + PATIENCE;
    loop {
        match talk.state_until(end)? {
            Some(State::Clips(clips)) => return Ok(clips),
            Some(_) => {}
            None => return Err(Failure::Failed("the daemon does not say what has been copied".into())),
        }
    }
}

fn as_words(what: &ClipWhat) -> String {
    match what {
        ClipWhat::Text { start, .. } => start.clone(),
        ClipWhat::Picture { size: (wide, high), .. } => format!("[a picture, {wide} x {high}]"),
        ClipWhat::Secret => "[a password, which is not kept]".into(),
    }
}

fn as_json(clip: &Clip) -> Value {
    let mut value = json!({ "number": clip.number, "time": clip.time });
    match &clip.what {
        ClipWhat::Text { start, long } => {
            value["text"] = start.as_str().into();
            value["letters"] = (*long).into();
        }
        ClipWhat::Picture { size, file } => {
            value["size"] = json!([size.0, size.1]);
            value["file"] = file.to_string_lossy().into();
        }
        ClipWhat::Secret => value["secret"] = true.into(),
    }
    value
}

#[cfg(test)]
mod tests {
    use plumora_link::{Clip, ClipWhat};
    use serde_json::json;

    use super::{as_json, as_words};

    #[test]
    fn each_kind_has_its_line() {
        let of = |what| (as_words(&what), as_json(&Clip { number: 4, time: 9, what }));
        let (words, json) = of(ClipWhat::Text { start: "a b".into(), long: 7 });
        assert_eq!((words.as_str(), json), ("a b", json!({"number": 4, "time": 9, "text": "a b", "letters": 7})));
        let (words, json) = of(ClipWhat::Picture { size: (8, 6), file: "/run/4.png".into() });
        assert_eq!(words, "[a picture, 8 x 6]");
        assert_eq!(json, json!({"number": 4, "time": 9, "size": [8, 6], "file": "/run/4.png"}));
        let (words, json) = of(ClipWhat::Secret);
        assert_eq!(words, "[a password, which is not kept]");
        assert_eq!(json, json!({"number": 4, "time": 9, "secret": true}));
    }
}
