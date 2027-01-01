//! What somebody types who wants to switch something: `dark mode on`, `turn off wifi`, or `เปิดโหมดมืด`.

use crate::fold::fold;

/// What can be on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Dark,
    Quiet,
    Wifi,
    Bluetooth,
    Airplane,
    Night,
    Awake,
    Sound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub thing: Thing,
    pub is_on: bool,
}

/// What each one is called, and whether that name means the other way, as `light mode` does.
const NAMES: [(Thing, bool, &[&str]); 9] = [
    (Thing::Dark, false, &["dark mode", "dark", "dark theme", "โหมดมืด", "ธีมมืด", "หน้าจอมืด", "الوضع الداكن"]),
    (Thing::Dark, true, &["light mode", "light theme", "โหมดสว่าง", "ธีมสว่าง"]),
    (Thing::Quiet, false, &["do not disturb", "dnd", "don't disturb", "ห้ามรบกวน", "โหมดห้ามรบกวน", "عدم الإزعاج"]),
    (Thing::Wifi, false, &["wifi", "wi-fi", "wireless", "ไวไฟ", "ไวฟาย", "واي فاي"]),
    (Thing::Bluetooth, false, &["bluetooth", "บลูทูธ", "บลูทูท", "บลูธูท", "البلوتوث", "بلوتوث"]),
    (Thing::Airplane, false, &["airplane mode", "aeroplane mode", "flight mode", "โหมดเครื่องบิน", "وضع الطيران"]),
    (Thing::Night, false, &["night light", "night mode", "blue light filter", "แสงกลางคืน", "โหมดกลางคืน", "ถนอมสายตา"]),
    (Thing::Awake, false, &["stay awake", "caffeine", "ไม่พักเครื่อง", "โหมดไม่พักเครื่อง"]),
    (Thing::Sound, false, &["sound", "the sound", "volume", "audio", "เสียง", "الصوت"]),
];
/// Sentences that say it all.
const WHOLE: [(&str, Thing, bool); 15] = [
    ("do not disturb", Thing::Quiet, true),
    ("don't disturb", Thing::Quiet, true),
    ("do not disturb me", Thing::Quiet, true),
    ("ห้ามรบกวน", Thing::Quiet, true),
    ("อย่ารบกวน", Thing::Quiet, true),
    ("stay awake", Thing::Awake, true),
    ("do not sleep", Thing::Awake, true),
    ("ไม่พักเครื่อง", Thing::Awake, true),
    ("อย่าพักเครื่อง", Thing::Awake, true),
    ("ห้ามพักเครื่อง", Thing::Awake, true),
    ("mute", Thing::Sound, false),
    ("unmute", Thing::Sound, true),
    ("mute sound", Thing::Sound, false),
    ("เงียบเสียง", Thing::Sound, false),
    ("كتم الصوت", Thing::Sound, false),
];
/// Before the name or behind it, and then only before it.
const WORDS: [(&str, bool); 2] = [("on", true), ("off", false)];
const BEFORE: [(&str, bool); 11] = [
    ("turn on", true),
    ("switch on", true),
    ("enable", true),
    ("turn off", false),
    ("switch off", false),
    ("disable", false),
    ("เปิดใช้", true),
    ("เปิด", true),
    ("ปิด", false),
    ("تشغيل", true),
    ("إيقاف", false),
];
/// `turn wifi off`.
const AROUND: [&str; 2] = ["turn", "switch"];
/// Words of somebody who is polite.
const AFTER: [&str; 9] = ["ให้หน่อย", "หน่อย", "ด้วย", "ที", "ครับ", "ค่ะ", "คะ", "นะ", "please"];

/// Only if it is that and nothing else.
pub fn order(text: &str) -> Option<Order> {
    let mut text = joined(text);
    while let Some(rest) = AFTER.iter().find_map(|after| text.strip_suffix(&joined(after))) {
        text = rest.into();
    }
    if let Some((_, thing, is_on)) = WHOLE.iter().find(|(whole, ..)| joined(whole) == text) {
        return Some(Order { thing: *thing, is_on: *is_on });
    }
    let of = |name: &str, is_on: bool| {
        let (thing, is_other, _) = NAMES.iter().find(|(_, _, names)| names.iter().any(|one| joined(one) == name))?;
        Some(Order { thing: *thing, is_on: is_on != *is_other })
    };
    let before = BEFORE.iter().find_map(|(word, is_on)| of(text.strip_prefix(&joined(word))?, *is_on));
    before.or_else(|| {
        WORDS.iter().find_map(|(word, is_on)| {
            let rest = text.strip_suffix(word)?;
            let inner = AROUND.iter().find_map(|around| rest.strip_prefix(around)).unwrap_or(rest);
            of(inner, *is_on)
        })
    })
}

/// People write `Wi-Fi` and `wifi`, and Thai with spaces or without them.
fn joined(text: &str) -> String {
    fold(text).chars().filter(|sign| sign.is_alphanumeric() || crate::scan::is_thai(*sign)).collect()
}

#[cfg(test)]
mod tests {
    use super::{Order, Thing, order};

    #[test]
    fn a_switch_is_turned_in_many_ways() {
        for (text, thing, is_on) in [
            ("เปิดโหมดมืด", Thing::Dark, true),
            ("dark mode on", Thing::Dark, true),
            ("Turn off dark mode", Thing::Dark, false),
            ("เปิดโหมดสว่าง", Thing::Dark, false),
            ("ปิดบลูทูธ", Thing::Bluetooth, false),
            ("ปิด บลูทูธ ให้หน่อยครับ", Thing::Bluetooth, false),
            ("turn off wifi", Thing::Wifi, false),
            ("turn Wi-Fi off", Thing::Wifi, false),
            ("เปิด wifi", Thing::Wifi, true),
            ("เปิดไวไฟ", Thing::Wifi, true),
            ("ห้ามรบกวน", Thing::Quiet, true),
            ("ปิดห้ามรบกวน", Thing::Quiet, false),
            ("do not disturb", Thing::Quiet, true),
            ("airplane mode off", Thing::Airplane, false),
            ("เปิดโหมดเครื่องบิน", Thing::Airplane, true),
            ("enable night light", Thing::Night, true),
            ("ปิดแสงกลางคืน", Thing::Night, false),
            ("stay awake", Thing::Awake, true),
            ("mute", Thing::Sound, false),
            ("ปิดเสียง", Thing::Sound, false),
            ("เปิดเสียง", Thing::Sound, true),
            ("unmute", Thing::Sound, true),
        ] {
            assert_eq!(order(text), Some(Order { thing, is_on }), "{text}");
        }
    }

    #[test]
    fn a_name_alone_is_none() {
        for text in [
            "",
            "dark",
            "dark mode",
            "โหมดมืด",
            "wifi",
            "บลูทูธ",
            "bluetooth",
            "on",
            "off",
            "เปิด",
            "ปิด",
            "ปิดเครื่อง",
            "turn off",
            "sound",
            "เปิดไฟล์",
            "เปิดเพลง",
            "turn off computer",
            "dark mode on github",
            "office",
            "onenote",
            "night",
            "sound recorder",
            "Bluetooth Manager",
            "wifi analyzer",
            "darktable",
            "เสียง",
            "moon",
        ] {
            assert_eq!(order(text), None, "{text}");
        }
    }
}
