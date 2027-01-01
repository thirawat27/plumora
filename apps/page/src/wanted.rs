//! What the words behind `plumora page` ask for.

const USAGE: &str = "plumora page <tell|ask|write|secret|choose|wait> [--yes <word>] [--no <word>] [--start <text>] \
                     [--many] <title> [text, or what there is to choose from]";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Tell,
    Ask,
    Write { start: String, is_secret: bool },
    Choose { choices: Vec<String>, many: bool },
    Wait,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub kind: Kind,
    pub title: String,
    pub text: String,
    /// What the buttons are called instead of the usual.
    pub yes: Option<String>,
    pub no: Option<String>,
}

/// As it is, but without signs that are no letters, in so many lines and letters at the most.
pub fn shown(text: &str, lines: usize, most: usize) -> String {
    let is_seen = |sign: char| !(sign.is_control() && sign != '\n');
    let text: String = text.replace('\t', " ").chars().filter(|sign| is_seen(*sign)).take(most).collect();
    let mut all = text.trim().lines();
    let mut kept: Vec<&str> = all.by_ref().take(lines).map(str::trim_end).collect();
    // One line has to hold all of it.
    if lines == 1 {
        kept.extend(all);
    }
    kept.join(if lines == 1 { " " } else { "\n" })
}

impl Wanted {
    pub fn read(words: &[String]) -> Result<Self, String> {
        let mut words = words.iter().map(String::as_str);
        let name = words.next().ok_or(USAGE)?;
        let (mut yes, mut no, mut start, mut many) = (None, None, None, false);
        let mut rest = Vec::new();
        let mut is_over = false;
        while let Some(word) = words.next() {
            let mut value =
                || words.next().map(str::to_string).ok_or_else(|| format!("`{word}` needs a word behind it"));
            match word {
                _ if is_over => rest.push(word.to_string()),
                "--" => is_over = true,
                "--yes" => yes = Some(value()?),
                "--no" => no = Some(value()?),
                "--start" => start = Some(value()?),
                "--many" => many = true,
                other if other.starts_with("--") => return Err(format!("`{other}` is not known. {USAGE}")),
                other => rest.push(other.to_string()),
            }
        }
        let mut rest = rest.into_iter();
        let title = rest.next().map(|title| shown(&title, 3, 300)).filter(|title| !title.is_empty()).ok_or(USAGE)?;
        let is_write = matches!(name, "write");
        if start.is_some() && !is_write {
            return Err("`--start` is only for `write`".into());
        }
        if many && name != "choose" {
            return Err("`--many` is only for `choose`".into());
        }
        let start = start.unwrap_or_default();
        let kind = match name {
            "tell" => Kind::Tell,
            "ask" => Kind::Ask,
            "write" => Kind::Write { start: shown(&start, 1, 2000), is_secret: false },
            "secret" => Kind::Write { start: String::new(), is_secret: true },
            "choose" => Kind::Choose { choices: rest.by_ref().collect(), many },
            "wait" => Kind::Wait,
            other => return Err(format!("`{other}` is not known. {USAGE}")),
        };
        let text = rest.next().map(|text| shown(&text, 200, 20_000)).unwrap_or_default();
        if rest.next().is_some() {
            return Err(format!("too many words. Put a text in quotes. {USAGE}"));
        }
        let short = |word: Option<String>| word.map(|word| shown(&word, 1, 40)).filter(|word| !word.is_empty());
        Ok(Self { kind, title, text, yes: short(yes), no: short(no) })
    }
}

/// What a line says about how far something is: a number up to 100, with or without `%`, or what is done now.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Far(f32),
    Now(String),
}

impl Step {
    pub fn read(line: &str) -> Self {
        let number = line.trim().trim_end_matches('%').trim_end().parse::<f32>().ok().filter(|far| far.is_finite());
        number.map_or_else(|| Self::Now(shown(line, 1, 300)), |far| Self::Far((far / 100.0).clamp(0.0, 1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, Step, Wanted, shown};

    fn read(words: &[&str]) -> Result<Wanted, String> {
        Wanted::read(&words.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn words_become_a_window() {
        let ask = read(&["ask", "--yes", "Delete", "Delete it?", "It is gone then"]).unwrap();
        assert_eq!((ask.kind, ask.title.as_str(), ask.text.as_str()), (Kind::Ask, "Delete it?", "It is gone then"));
        assert_eq!((ask.yes.as_deref(), ask.no), (Some("Delete"), None));
        let choose = read(&["choose", "--many", "Which?", "one", "two", "--", "--three"]).unwrap();
        let choices = ["one", "two", "--three"].map(String::from).to_vec();
        assert_eq!(choose.kind, Kind::Choose { choices, many: true });
        let write = read(&["write", "Name", "--start", "Emma"]).unwrap();
        assert_eq!(write.kind, Kind::Write { start: "Emma".into(), is_secret: false });
        assert_eq!(read(&["choose", "From the input"]).unwrap().kind, Kind::Choose { choices: vec![], many: false });
    }

    #[test]
    fn a_text_is_shown_as_it_is() {
        assert_eq!(shown(" <b>a</b>\tb\u{1b}[1m\nc\n", 3, 50), "<b>a</b> b[1m\nc");
        assert_eq!(shown("a\nb\nc", 1, 50), "a b c");
        assert_eq!(shown("a\nb\nc", 2, 50), "a\nb");
    }

    #[test]
    fn what_is_not_meant_is_said() {
        for wrong in [
            &[][..],
            &["ask"],
            &["ask", " "],
            &["dance", "Title"],
            &["ask", "--yes"],
            &["ask", "--maybe", "Title"],
            &["ask", "Title", "a text", "without quotes"],
            &["tell", "--many", "Title"],
            &["secret", "--start", "known to all", "Title"],
        ] {
            assert!(read(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_line_says_how_far_it_is_or_what_is_done() {
        assert_eq!(Step::read("50"), Step::Far(0.5));
        assert_eq!(Step::read(" 7.5 % "), Step::Far(0.075));
        assert_eq!(Step::read("250"), Step::Far(1.0));
        assert_eq!(Step::read("NaN"), Step::Now("NaN".into()));
        assert_eq!(Step::read("# copies 3 files"), Step::Now("# copies 3 files".into()));
    }
}
