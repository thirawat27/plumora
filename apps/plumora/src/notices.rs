//! The notices of programs.

use std::io::Write;
use std::time::{Duration, Instant, SystemTime};

use plumora_link::{Act, Notice, NoticeAct, State, Talk, Topic, Weight};
use serde_json::{Value, json};

use crate::failure::Failure;

/// The daemon tells what it has at once.
const PATIENCE: Duration = Duration::from_secs(5);

fn talk() -> Result<Talk, Failure> {
    let place = plumora_link::socket().map_err(Failure::Failed)?;
    Talk::begin(&place).map_err(|error| Failure::Failed(format!("no desktop answers: {error}")))
}

pub fn show(title: &str, text: &str) -> Result<(), Failure> {
    if title.trim().is_empty() {
        return Err(Failure::Asked("a notice has to have a title".into()));
    }
    let act = NoticeAct::Show { title: title.into(), text: text.into(), is_urgent: false, icon: String::new() };
    Ok(talk()?.act(Act::Notice(act))?)
}

pub fn clear() -> Result<(), Failure> {
    Ok(talk()?.act(Act::Notice(NoticeAct::CloseAll))?)
}

/// The newest first.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    let mut talk = talk()?;
    talk.follow(&[Topic::Notices])?;
    let end = Instant::now() + PATIENCE;
    let notices = loop {
        match talk.state_until(end)? {
            Some(State::Notices(notices)) => break notices,
            Some(_) => {}
            None => return Err(Failure::Failed("the daemon does not say which notices there are".into())),
        }
    };
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().cast_signed();
    for notice in notices.iter().rev() {
        if json {
            writeln!(out, "{}", as_json(notice))?;
        } else {
            writeln!(out, "{}", as_line(notice, now))?;
        }
    }
    Ok(())
}

fn as_json(notice: &Notice) -> Value {
    json!({
        "program": notice.from.program,
        "name": notice.from.name,
        "title": notice.title,
        "text": notice.text,
        "time": notice.time,
        "urgent": notice.weight == Weight::Urgent,
    })
}

fn as_line(notice: &Notice, now: i64) -> String {
    let age = match (now - notice.time).max(0) / 60 {
        0 => "now".to_string(),
        minutes @ 1..60 => format!("{minutes} min"),
        minutes @ 60..1440 => format!("{} h", minutes / 60),
        minutes => format!("{} d", minutes / 1440),
    };
    let text = notice.text.replace('\n', " ");
    format!("{age:>6}  {}  {}  {text}", notice.from.name, notice.title).trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use plumora_link::{Notice, Sender};

    use super::{as_json, as_line};

    #[test]
    fn a_notice_is_one_line() {
        let from = Sender { program: "org.a.Mail".into(), name: "Mail".into() };
        let mut notice = Notice { from, title: "Ann".into(), text: "one\ntwo".into(), time: 1000, ..Notice::default() };
        let ages = [990, 1059, 1060, 4600, 90_000].map(|now| as_line(&notice, now)[..6].trim().to_string());
        assert_eq!(ages, ["now", "now", "1 min", "1 h", "1 d"]);
        assert_eq!(as_line(&notice, 1000), "   now  Mail  Ann  one two");
        assert_eq!(as_json(&notice)["text"], "one\ntwo");
        notice.text.clear();
        assert_eq!(as_line(&notice, 1000), "   now  Mail  Ann");
    }
}
