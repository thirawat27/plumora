//! Reads from Rust code which modules it names. It works on the signs of the code, so it also sees what stands in macros.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

/// The paths in the code, each from the root of the crate. `module` is where the code stands, and `is_module` knows
/// which modules there are. What is only there for tests is left out.
pub fn named(code: TokenStream, module: &[String], is_module: &dyn Fn(&[String]) -> bool) -> Vec<Vec<String>> {
    let mut reader = Reader { is_module, found: Vec::new() };
    reader.read(code, module, 0);
    reader.found
}

struct Reader<'a> {
    is_module: &'a dyn Fn(&[String]) -> bool,
    found: Vec<Vec<String>>,
}

impl Reader<'_> {
    /// `inside` counts the modules that are written out in this file around the code.
    fn read(&mut self, code: TokenStream, module: &[String], inside: usize) {
        let signs: Vec<TokenTree> = code.into_iter().collect();
        let mut at = 0;
        while at < signs.len() {
            if is_for_tests(&signs[at..]) {
                at = after_item(&signs, at + 2);
                continue;
            }
            if let Some(body) = written_out(&signs[at..]) {
                self.read(body, module, inside + 1);
                at += 3;
                continue;
            }
            if is_reach(&signs[at..]) {
                at += 2;
                continue;
            }
            match &signs[at] {
                TokenTree::Group(group) => self.read(group.stream(), module, inside),
                TokenTree::Ident(_) if !goes_on(&signs, at) => at = self.path(&signs, at, module, inside, Vec::new()),
                _ => {}
            }
            at += 1;
        }
    }

    /// Reads a path that starts at `at` and says where its last sign stands. `before` is what stands in front of a `{`.
    fn path(&mut self, signs: &[TokenTree], at: usize, module: &[String], inside: usize, before: Vec<String>) -> usize {
        let mut words = before;
        let mut at = at;
        loop {
            match signs.get(at) {
                Some(TokenTree::Ident(word)) => words.push(word.to_string()),
                Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace && !words.is_empty() => {
                    let inner: Vec<TokenTree> = group.stream().into_iter().collect();
                    let is_comma = |sign: &TokenTree| matches!(sign, TokenTree::Punct(it) if it.as_char() == ',');
                    for part in inner.split(is_comma).filter(|part| !part.is_empty()) {
                        self.path(part, 0, module, inside, words.clone());
                    }
                    return at;
                }
                // A star, or a type in brackets.
                _ => {
                    self.keep(&words, module, inside);
                    return at.saturating_sub(1);
                }
            }
            if !is_colons(signs, at + 1) {
                self.keep(&words, module, inside);
                return at;
            }
            at += 3;
        }
    }

    fn keep(&mut self, words: &[String], module: &[String], mut inside: usize) {
        let mut place = module.to_vec();
        let mut words = words;
        match words.first().map(String::as_str) {
            Some("crate") => place.clear(),
            Some("self" | "super") => {
                while let Some(first @ ("self" | "super")) = words.first().map(String::as_str) {
                    if first == "super" && inside > 0 {
                        inside -= 1;
                    } else if first == "super" {
                        place.pop();
                    }
                    words = &words[1..];
                }
                self.found.push(deepest(place, words, self.is_module));
                return;
            }
            Some(first) => {
                place.push(first.to_string());
                if !(self.is_module)(&place) {
                    return;
                }
            }
            None => return,
        }
        self.found.push(deepest(place, &words[1..], self.is_module));
    }
}

/// Follows the words as long as they are modules. The next one is something in the module.
fn deepest(mut place: Vec<String>, words: &[String], is_module: &dyn Fn(&[String]) -> bool) -> Vec<String> {
    for word in words {
        place.push(word.clone());
        if !is_module(&place) {
            place.pop();
            break;
        }
    }
    place
}

fn is_colons(signs: &[TokenTree], at: usize) -> bool {
    let colon = |at| matches!(signs.get(at), Some(TokenTree::Punct(it)) if it.as_char() == ':');
    colon(at) && colon(at + 1) && signs.get(at + 2).is_some()
}

/// Whether the word at `at` belongs to something in front of it: `a::word` or `a.word`, or is given a name by `mod`.
fn goes_on(signs: &[TokenTree], at: usize) -> bool {
    let sign = |back: usize| at.checked_sub(back).map(|at| signs[at].to_string());
    match sign(1).as_deref() {
        Some(".") => sign(2).as_deref() != Some("."),
        Some(":") => sign(2).as_deref() == Some(":"),
        Some("mod") => true,
        _ => false,
    }
}

/// `#[cfg(test)]`
pub fn is_for_tests(signs: &[TokenTree]) -> bool {
    let [TokenTree::Punct(hash), TokenTree::Group(group), ..] = signs else { return false };
    hash.as_char() == '#' && group.stream().to_string().replace(' ', "") == "cfg(test)"
}

/// `pub(crate)`, `pub(super)` or `pub(in path)`: who may use something, and nothing that is used here.
fn is_reach(signs: &[TokenTree]) -> bool {
    let [TokenTree::Ident(word), TokenTree::Group(group), ..] = signs else { return false };
    let inner: Vec<String> = group.stream().into_iter().map(|sign| sign.to_string()).collect();
    let is_place = |word: &str| matches!(word, "crate" | "self" | "super");
    let is_reach = match inner.as_slice() {
        [only] => is_place(only),
        [first, ..] => first == "in",
        [] => false,
    };
    word == "pub" && group.delimiter() == Delimiter::Parenthesis && is_reach
}

/// The place after the item that starts at `at`: it ends with `;` or with its body.
pub fn after_item(signs: &[TokenTree], at: usize) -> usize {
    let ends = |sign: &TokenTree| match sign {
        TokenTree::Punct(it) => it.as_char() == ';',
        TokenTree::Group(it) => it.delimiter() == Delimiter::Brace,
        _ => false,
    };
    signs[at..].iter().position(ends).map_or(signs.len(), |more| at + more + 1)
}

/// The body of `mod name { ... }`.
fn written_out(signs: &[TokenTree]) -> Option<TokenStream> {
    let [TokenTree::Ident(word), TokenTree::Ident(_), TokenTree::Group(body), ..] = signs else { return None };
    (word == "mod" && body.delimiter() == Delimiter::Brace).then(|| body.stream())
}
