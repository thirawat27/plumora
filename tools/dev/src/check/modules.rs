//! No modules of one crate may need each other in a circle.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use proc_macro2::TokenStream;

use super::circles::{Graph, circles};
use super::crates::{folders, name};
use super::files::below;
use super::paths::named;

pub fn look(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for folder in folders(root)? {
        let own = name(root, &folder);
        for circle in circles(&rust(&folder.join("src"))?) {
            found.push(format!("{own}: these modules need each other: {}", circle.join(", ")));
        }
    }
    Ok(found)
}

fn rust(folder: &Path) -> Result<Graph, String> {
    let mut code = BTreeMap::new();
    for file in below(folder) {
        // Tests may look at everything.
        if file.extension().is_none_or(|it| it != "rs") || file.file_stem().is_some_and(|it| it == "tests") {
            continue;
        }
        let text = fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let tokens: TokenStream = text.parse().map_err(|error| format!("{}: {error}", file.display()))?;
        code.insert(module(folder, &file), tokens);
    }
    let modules: BTreeSet<Vec<String>> = code.keys().cloned().collect();
    let shown = |module: &[String]| if module.is_empty() { "crate".to_string() } else { module.join("::") };
    let mut graph = Graph::new();
    for (own, tokens) in code {
        let used = named(tokens, &own, &|path| modules.contains(path));
        let used = used.into_iter().filter(|used| *used != own).map(|used| shown(&used)).collect();
        graph.insert(shown(&own), used);
    }
    Ok(graph)
}

/// The path of a file as Rust calls it: `check/mod.rs` and `check.rs` are both `check`.
fn module(folder: &Path, file: &Path) -> Vec<String> {
    let path = file.strip_prefix(folder).unwrap_or(file).with_extension("");
    let mut words: Vec<String> = path.iter().map(|it| it.to_string_lossy().into_owned()).collect();
    if words.last().is_some_and(|it| it == "mod") || words == ["main"] || words == ["lib"] {
        words.pop();
    }
    words
}
