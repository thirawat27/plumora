//! The page that the phone shows. It is one file without anything from elsewhere.

use plumora_files::shown;

use crate::names::in_page;

/// What it says, in the language of the desktop.
#[derive(Clone, Debug, Default)]
pub struct Said {
    pub code: String,
    pub is_from_right: bool,
    pub title: String,
    pub note: String,
    /// On the buttons.
    pub take: String,
    pub choose: String,
    pub done: String,
    pub failed: String,
}

const STYLE: &str = "\
:root{color-scheme:light dark}*{box-sizing:border-box}\
body{margin:0;padding:24px 16px;font:16px/1.5 system-ui,sans-serif;background:#f7f6fb;color:#26272c}\
main{max-width:480px;margin:0 auto}h1{font-size:22px;margin:0 0 4px}p{margin:0 0 16px;color:#6b6e78}\
ul{list-style:none;margin:16px 0;padding:0}li{display:flex;gap:12px;align-items:center;justify-content:space-between;\
background:#fff;border:1px solid #dcdce3;border-radius:16px;padding:12px 16px;margin:0 0 8px}\
bdi{overflow-wrap:anywhere;min-width:0}small{display:block;color:#6b6e78}\
.b{display:inline-block;flex:none;background:#6a57d5;color:#fff;text-decoration:none;border-radius:12px;padding:10px 16px}\
input{position:absolute;opacity:0;width:1px;height:1px}:focus-visible,label:focus-within{outline:3px solid #8576ea}\
@media(prefers-color-scheme:dark){body{background:#2a2b33;color:#f7f7fa}li{background:#34353f;border-color:#565866}\
p,small{color:#c3c5d0}}";

const SCRIPT: &str = "\
const i=document.querySelector('input'),l=document.querySelector('ul');\
i.onchange=async()=>{const all=[...i.files];i.value='';for(const f of all){\
const e=document.createElement('li'),n=document.createElement('bdi'),s=document.createElement('span');\
n.textContent=f.name;e.append(n,s);l.append(e);await new Promise(go=>{const r=new XMLHttpRequest();\
r.open('PUT',location.pathname+'?name='+encodeURIComponent(f.name));\
r.upload.onprogress=p=>s.textContent=Math.floor(100*p.loaded/(p.total||1))+' %';\
r.onloadend=()=>{s.textContent=r.status==201?l.dataset.done:l.dataset.failed;go()};r.send(f)})}}";

/// What a browser may do with the page: nothing but to show it and to run our own script.
pub fn rules(once: &str) -> String {
    format!(
        "default-src 'none'; style-src 'nonce-{once}'; script-src 'nonce-{once}'; connect-src 'self'; \
         form-action 'none'; base-uri 'none'; frame-ancestors 'none'"
    )
}

/// With a button for each of these files. `word` is the secret one of the address.
pub fn offers(said: &Said, files: &[(String, u64)], word: &str, once: &str) -> String {
    let line = |(number, (name, size)): (usize, &(String, u64))| {
        let (name, size, take) = (in_page(name), size_of(*size), in_page(&said.take));
        format!("<li><bdi>{name}<small>{size}</small></bdi><a class=b href=\"/{word}/{number}\">{take}</a></li>")
    };
    let lines: String = files.iter().enumerate().map(line).collect();
    whole(said, once, &format!("<ul>{lines}</ul>"))
}

fn size_of(bytes: u64) -> String {
    if bytes < 1_000_000 { format!("{} kB", bytes.div_ceil(1000)) } else { shown(bytes) }
}

/// With a button to choose files of the phone.
pub fn asks(said: &Said, once: &str) -> String {
    let [choose, done, failed] = [&said.choose, &said.done, &said.failed].map(|text| in_page(text));
    let inside = format!(
        "<label class=b>{choose}<input type=file multiple></label>\
         <ul aria-live=polite data-done=\"{done}\" data-failed=\"{failed}\"></ul>\
         <script nonce=\"{once}\">{SCRIPT}</script>"
    );
    whole(said, once, &inside)
}

fn whole(said: &Said, once: &str, inside: &str) -> String {
    let way = if said.is_from_right { "rtl" } else { "ltr" };
    let [code, title, note] = [&said.code, &said.title, &said.note].map(|text| in_page(text));
    format!(
        "<!doctype html><html lang=\"{code}\" dir={way}><meta charset=utf-8>\
         <meta name=viewport content=\"width=device-width,initial-scale=1\"><title>{title}</title>\
         <style nonce=\"{once}\">{STYLE}</style><main><h1>{title}</h1><p>{note}</p>{inside}</main></html>"
    )
}

#[cfg(test)]
mod tests {
    use super::{Said, asks, offers, size_of};

    #[test]
    fn names_of_files_cannot_change_the_page() {
        let said = Said { title: "a<b".into(), take: "Save".into(), is_from_right: true, ..Said::default() };
        let page = offers(&said, &[("<script>x</script>".into(), 2_000_000)], "word", "once");
        assert!(page.contains("&lt;script&gt;x") && !page.contains("<script"), "{page}");
        assert!(page.contains("href=\"/word/0\"") && page.contains("2 MB") && page.contains("dir=rtl"));
        assert_eq!([0, 7, 999_001].map(size_of), ["0 kB", "1 kB", "1000 kB"]);
        assert!(asks(&said, "once").contains("<script nonce=\"once\">"));
    }
}
