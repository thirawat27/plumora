//! The calendars on the internet, next to the one that is only here.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use plumora_calendar::Calendar;
use plumora_link::{AccountAct, CalendarAct, State};
use plumora_sync::{Sync, Ways};

pub struct Servers {
    calendar: Arc<Calendar>,
    sync: Sync,
    /// Whether others can be reached, as far as somebody has said so.
    is_online: AtomicBool,
}

impl Servers {
    pub fn start(
        calendar: Calendar,
        folder: PathBuf,
        kept: PathBuf,
        tell: impl Fn(State) + Send + 'static,
    ) -> Arc<Self> {
        let calendar = Arc::new(calendar);
        let own = Arc::clone(&calendar);
        let tell = move |state: State| {
            if let State::Accounts(accounts) = &state {
                own.set_own(&accounts.new_ones);
            }
            tell(state);
        };
        let sync = Sync::start(Ways { folder, kept, bus: None, tell });
        Arc::new(Self { calendar, sync, is_online: AtomicBool::new(false) })
    }

    pub fn act(&self, does: CalendarAct) -> Result<(), String> {
        let is_look = matches!(does, CalendarAct::Look { .. });
        let done = self.calendar.act(does);
        if done.is_ok() && !is_look {
            self.sync.soon();
        }
        done
    }

    pub fn account(&self, does: AccountAct) -> Result<(), String> {
        self.sync.act(does)
    }

    /// Nobody has to wait for the next look once the network is there again.
    pub fn hear(&self, state: &State) {
        let State::Network(network) = state else { return };
        let is = network.way.is_some() && !network.begins && network.trouble.is_none();
        if is && !self.is_online.swap(is, Ordering::Relaxed) {
            self.sync.soon();
        } else {
            self.is_online.store(is, Ordering::Relaxed);
        }
    }
}
