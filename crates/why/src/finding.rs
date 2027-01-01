//! What was found.

use plumora_busy::Of;
use plumora_link::Act;
use plumora_words::to_say;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum About {
    Slow,
    Network,
    Sound,
    Battery,
}

impl About {
    pub const ALL: [Self; 4] = [Self::Slow, Self::Network, Self::Sound, Self::Battery];

    /// For the command.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Slow => "slow",
            Self::Network => "network",
            Self::Sound => "sound",
            Self::Battery => "battery",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Slow => to_say("The computer is slow"),
            Self::Network => to_say("There is no internet"),
            Self::Sound => to_say("There is no sound"),
            Self::Battery => to_say("The battery empties fast"),
        }
    }
}

/// What a button could do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mend {
    /// The daemon can do it.
    Does(Act),
    /// Asks this program to end.
    End(Of),
    Tasks,
    /// A page of the settings.
    Page(&'static str),
    /// The page on which the network wants something first.
    Site(String),
}

impl Mend {
    /// What its button says.
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Does(_) => to_say("Mend it"),
            Self::End(_) => to_say("End it"),
            Self::Tasks => to_say("Task manager"),
            Self::Page(_) => to_say("Show"),
            Self::Site(_) => to_say("Open the login page"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub about: About,
    /// For scripts.
    pub name: &'static str,
    /// In English, with places for the values. `{program}` is the name of `who`.
    pub text: &'static str,
    pub help: &'static str,
    pub who: Option<Of>,
    pub values: Vec<(&'static str, String)>,
    pub mend: Option<Mend>,
}

impl Finding {
    pub(crate) const fn new(about: About, name: &'static str, text: &'static str, help: &'static str) -> Self {
        Self { about, name, text, help, who: None, values: Vec::new(), mend: None }
    }

    pub(crate) fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.values.push((name, value.into()));
        self
    }

    pub(crate) fn mend(mut self, mend: Mend) -> Self {
        self.mend = Some(mend);
        self
    }

    pub(crate) fn does(self, act: Act) -> Self {
        self.mend(Mend::Does(act))
    }

    /// A program of the person can be asked to end. Of the rest the task manager tells more.
    pub(crate) fn of(mut self, who: &Of) -> Self {
        self.mend = Some(if matches!(who, Of::Program(_)) { Mend::End(who.clone()) } else { Mend::Tasks });
        self.who = Some(who.clone());
        self
    }
}
