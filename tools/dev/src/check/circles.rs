//! Finds what depends on itself through others.

use std::collections::{BTreeMap, BTreeSet};

pub type Graph = BTreeMap<String, BTreeSet<String>>;

/// The groups in which everybody reaches everybody. A graph without circles has none.
pub fn circles(graph: &Graph) -> Vec<Vec<String>> {
    let reach: BTreeMap<&String, BTreeSet<&String>> = graph.keys().map(|from| (from, reached(graph, from))).collect();
    let mut seen = BTreeSet::new();
    let mut groups = Vec::new();
    for from in graph.keys() {
        if !reach[from].contains(from) || seen.contains(from) {
            continue;
        }
        let group: Vec<String> =
            graph.keys().filter(|to| reach[from].contains(to) && reach[to].contains(from)).cloned().collect();
        seen.extend(group.iter().cloned());
        groups.push(group);
    }
    groups
}

fn reached<'a>(graph: &'a Graph, from: &String) -> BTreeSet<&'a String> {
    let mut reached = BTreeSet::new();
    let mut open: Vec<&String> = graph.get(from).into_iter().flatten().collect();
    while let Some(next) = open.pop() {
        if reached.insert(next) {
            open.extend(graph.get(next).into_iter().flatten());
        }
    }
    reached
}
