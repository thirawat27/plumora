//! What did not work, in words for people.

use std::io::ErrorKind;
use std::path::Path;

use plumora_base::complain;
use plumora_deeds::Failure;
use plumora_look::words::{Words, to_say};

/// Something that is said for a while.
pub struct Notice {
    pub text: String,
    pub since: Option<f64>,
}

impl Notice {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), since: None }
    }

    /// The first thing that did not work, and how many more there are.
    pub fn of(failed: &[Failure], words: &Words) -> Option<Self> {
        for Failure { path, error } in failed {
            complain!("plumora-files: {path:?}: {error}");
        }
        let first = failed.first()?;
        let name = name_of(&first.path);
        let why = why(first.error.kind(), &first.error.to_string(), words);
        let text = words.fill("“{name}”: {why}", &[("name", &name), ("why", &why)]);
        let more = failed.len() - 1;
        let more = (more > 0).then(|| words.fill("The same with {count} more.", &[("count", &more.to_string())]));
        Some(Self::new([Some(text), more].into_iter().flatten().collect::<Vec<_>>().join(" ")))
    }
}

pub fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| "/".into(), plumora_files::title)
}

/// Why something did not work, in words for people.
pub fn why(kind: ErrorKind, text: &str, words: &Words) -> String {
    let known = match kind {
        ErrorKind::PermissionDenied => to_say("You may not do this here."),
        ErrorKind::ReadOnlyFilesystem => to_say("This disk can only be read."),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => to_say("There is no more room on the disk."),
        ErrorKind::NotFound => to_say("It is not there any more."),
        ErrorKind::AlreadyExists => to_say("Something else has this name already."),
        ErrorKind::InvalidFilename => to_say("This disk cannot have such a name."),
        ErrorKind::FileTooLarge => to_say("This disk cannot have such a large file."),
        ErrorKind::Unsupported => to_say("The program for this is not installed."),
        ErrorKind::InvalidInput => to_say("A folder cannot go into itself."),
        ErrorKind::CrossesDevices => to_say("It can only be put back on its own disk."),
        _ => return text.to_string(),
    };
    words.say(known).to_string()
}
