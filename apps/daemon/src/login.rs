//! Networks such as those of a hotel want something on a web page before anything else goes through.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use plumora_base::complain;
use plumora_link::{Button, State};
use plumora_notices::{Notices, Own};
use plumora_programs::open;
use plumora_words::{Language, Words};

const TAG: &str = "login page";

pub struct Login {
    notices: Arc<Notices>,
    words: Words,
    /// Which one somebody has heard of.
    page: Mutex<Option<String>>,
}

impl Login {
    pub fn new(notices: Arc<Notices>) -> Arc<Self> {
        Arc::new(Self { notices, words: Words::of(Language::of_session()), page: Mutex::default() })
    }

    pub fn hear(&self, state: &State) {
        let State::Network(network) = state else { return };
        let before =
            std::mem::replace(&mut *self.page.lock().unwrap_or_else(PoisonError::into_inner), network.login.clone());
        match (before, &network.login) {
            (None, Some(_)) => {
                let title = self.words.say("This network wants you to log in on a web page first.").to_string();
                let text = self.words.say("Open the login page").to_string();
                let button = |name: &str| Button { name: name.into(), text: text.clone() };
                let buttons = vec![button(Button::WHOLE), button("open")];
                let (tag, icon) = (TAG.to_string(), "network".into());
                self.notices.ring(Own { tag, title, icon, buttons, ..Own::default() });
            }
            (Some(_), None) => self.notices.take_back(TAG),
            _ => {}
        }
    }

    /// Hears of every notice of the desktop.
    pub fn answer(&self, tag: &str, button: Option<&str>) {
        let page = self.page.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(page) = page.filter(|_| tag == TAG && button.is_some())
            && let Err(error) = open(Path::new(&page))
        {
            complain!("plumora-daemon: the page of the network does not open: {error}");
        }
    }
}
