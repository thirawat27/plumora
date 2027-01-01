//! What each part of the computer did in the last two minutes.

use std::collections::HashMap;
use std::hash::Hash;

use plumora_busy::Look;

use crate::history::{History, LONG};

/// Which of the things in a pair it is.
pub type Pair = [History; 2];

#[derive(Default)]
pub struct Before {
    pub cores: Vec<History>,
    disks: HashMap<String, Pair>,
    links: HashMap<String, Pair>,
    cards: HashMap<String, History>,
}

impl Before {
    pub fn add(&mut self, look: &Look) {
        let cores = &look.reading.whole.cores;
        self.cores.resize_with(cores.len(), History::default);
        for (kept, value) in self.cores.iter_mut().zip(cores) {
            kept.add(look.at, *value);
        }
        let Some(machine) = &look.machine else { return };
        let moved = machine.disks.iter().map(|disk| (&disk.name, disk.moved));
        add(&mut self.disks, look, moved);
        add(&mut self.links, look, machine.links.iter().map(|link| (&link.name, link.moved)));
        self.cards.retain(|name, _| machine.cards.iter().any(|card| card.name == *name));
        for card in &machine.cards {
            if let Some(busy) = card.busy {
                self.cards.entry(card.name.clone()).or_default().add(look.at, busy);
            }
        }
    }

    pub fn disk(&self, name: &str) -> Vec<Vec<Option<f32>>> {
        pair(&self.disks, name)
    }

    pub fn link(&self, name: &str) -> Vec<Vec<Option<f32>>> {
        pair(&self.links, name)
    }

    pub fn card(&self, name: &str) -> Vec<Option<f32>> {
        self.cards.get(name).map(|kept| kept.bars(LONG)).unwrap_or_default()
    }
}

/// What was taken out is forgotten.
fn add<'a>(
    kept: &mut HashMap<String, Pair>,
    look: &Look,
    all: impl Iterator<Item = (&'a String, Option<(u64, u64)>)> + Clone,
) {
    kept.retain(|name, _| all.clone().any(|(known, _)| known == name));
    for (name, moved) in all {
        if let Some((one, other)) = moved {
            let [first, second] = kept.entry(name.clone()).or_default();
            first.add(look.at, one as f32);
            second.add(look.at, other as f32);
        }
    }
}

fn pair<K: Hash + Eq + std::borrow::Borrow<str>>(kept: &HashMap<K, Pair>, name: &str) -> Vec<Vec<Option<f32>>> {
    let bars = |pair: &Pair| pair.iter().map(|kept| kept.bars(LONG)).collect();
    kept.get(name).map_or_else(|| vec![vec![None; LONG]; 2], bars)
}
