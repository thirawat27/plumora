//! Every text that the code says has to be in each language that is built in. Texts are found where they are said, as
//! `crates/words` describes: `say("...")`, `fill("...", ...)` and `to_say("...")`, also as the ends of an `if` or a
//! `match` in there.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use proc_macro2::{Delimiter, Group, Literal, TokenStream, TokenTree};

use super::crates::name;
use super::files::below;
use super::paths::{after_item, is_for_tests};

/// What the desktop itself reads the files with, so that both find the same translations.
#[path = "../../../../crates/words/src/po.rs"]
mod po;

const LANGUAGES: &str = "assets/words";

pub fn look(root: &Path) -> Result<Vec<String>, String> {
    let mut languages = Vec::new();
    for file in below(&root.join(LANGUAGES)) {
        if file.extension().is_some_and(|it| it == "po") {
            let known = po::read(&read(root, &file)?).into_iter().filter(|text| text.context.is_empty());
            languages.push((name(root, &file), known.map(|text| text.english).collect::<BTreeSet<_>>()));
        }
    }
    let mut found = Vec::new();
    for (text, (file, line)) in said(root)? {
        let lack: Vec<&str> =
            languages.iter().filter(|(_, known)| !known.contains(&text)).map(|(file, _)| file.as_str()).collect();
        if !lack.is_empty() {
            let what = format!("{file}:{line}: {text:?} has no translation that fits in {}", lack.join(", "));
            found.push((file, line, what));
        }
    }
    found.sort();
    Ok(found.into_iter().map(|(_, _, what)| what).collect())
}

/// Every text with the first file and line where it is said.
fn said(root: &Path) -> Result<BTreeMap<String, (String, usize)>, String> {
    let mut all = BTreeMap::new();
    for file in ["crates", "services", "apps"].iter().flat_map(|folder| below(&root.join(folder))) {
        let own = name(root, &file);
        let is_test = own.ends_with("/tests.rs") || own.contains("/tests/");
        if is_test || file.extension().is_none_or(|it| it != "rs") {
            continue;
        }
        let code: TokenStream = read(root, &file)?.parse().map_err(|error| format!("{own}: {error}"))?;
        let mut texts = Vec::new();
        find(code, &mut texts);
        for literal in texts {
            let line = literal.span().start().line;
            if let Some(text) = spoken(&literal.to_string()) {
                all.entry(text).or_insert_with(|| (own.clone(), line));
            }
        }
    }
    Ok(all)
}

fn find(code: TokenStream, texts: &mut Vec<Literal>) {
    let signs: Vec<TokenTree> = code.into_iter().collect();
    let mut at = 0;
    while at < signs.len() {
        if is_for_tests(&signs[at..]) {
            at = after_item(&signs, at + 2);
            continue;
        }
        if let TokenTree::Group(group) = &signs[at] {
            if is_said(&signs[..at], group) {
                let first = group.stream().into_iter().take_while(|sign| !is(Some(sign), ","));
                ends(first.collect(), texts);
            }
            find(group.stream(), texts);
        }
        at += 1;
    }
}

/// Whether what stands in the group is given to one of the functions that say a text.
fn is_said(before: &[TokenTree], group: &Group) -> bool {
    let Some((TokenTree::Ident(function), before)) = before.split_last() else { return false };
    group.delimiter() == Delimiter::Parenthesis
        && match function.to_string().as_str() {
            "say" | "fill" => is(before.last(), "."),
            "to_say" => true,
            _ => false,
        }
}

/// The texts that code can come out as: it is nothing else, or a branch of it ends with them.
fn ends(code: Vec<TokenTree>, texts: &mut Vec<Literal>) {
    for (at, sign) in code.iter().enumerate() {
        let (before, after) = (at.checked_sub(1).map(|at| &code[at]), code.get(at + 1));
        match sign {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                ends(group.stream().into_iter().collect(), texts);
            }
            TokenTree::Literal(literal) => {
                let is_first = before.is_none() || is(before, ";") || is(before, ">");
                if is_first && (after.is_none() || is(after, ",")) {
                    texts.push(literal.clone());
                }
            }
            _ => {}
        }
    }
}

fn is(sign: Option<&TokenTree>, wanted: &str) -> bool {
    sign.is_some_and(|sign| sign.to_string() == wanted)
}

/// The text of a literal as it stands in the code, or nothing if it is something else.
fn spoken(literal: &str) -> Option<String> {
    if let Some(raw) = literal.strip_prefix('r') {
        return Some(raw.trim_matches('#').strip_prefix('"')?.strip_suffix('"')?.into());
    }
    let mut signs = literal.strip_prefix('"')?.strip_suffix('"')?.chars();
    let mut text = String::new();
    while let Some(sign) = signs.next() {
        if sign != '\\' {
            text.push(sign);
            continue;
        }
        match signs.next()? {
            'n' => text.push('\n'),
            't' => text.push('\t'),
            'u' => {
                let number: String = signs.by_ref().take_while(|sign| *sign != '}').filter(|it| *it != '{').collect();
                text.push(char::from_u32(u32::from_str_radix(&number.replace('_', ""), 16).ok()?)?);
            }
            // The text goes on where the next line begins.
            '\n' => signs = signs.as_str().trim_start().chars(),
            other => text.push(other),
        }
    }
    Some(text)
}

fn read(root: &Path, file: &Path) -> Result<String, String> {
    fs::read_to_string(file).map_err(|error| format!("{}: {error}", name(root, file)))
}
