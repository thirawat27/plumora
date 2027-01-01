use std::fs;
use std::path::{Path, PathBuf};

use jiff::civil::{Date, Weekday, date, time};

use crate::dates::{ALONE, DAYS, MONTHS, SHORT};
use crate::{Hours, Language, Words, po, read_time, to_say};

/// As if no files were installed.
fn words(locale: &str) -> Words {
    Words::with(Language::from_locale(locale), &[])
}

/// A folder for one test, with files in it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, files: &[(&str, &[u8])]) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-words-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for (name, text) in files {
            fs::write(folder.join(name), text).unwrap();
        }
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn entry(english: &str, own: &str) -> String {
    format!("msgid \"{english}\"\nmsgstr \"{own}\"\n")
}

#[test]
fn a_locale_has_its_names() {
    let names = |locale| Language::from_locale(locale).names();
    assert_eq!(names("th_TH.UTF-8"), ["th_TH", "th"]);
    assert_eq!(names("th"), ["th"]);
    assert_eq!(names("sr_RS.UTF-8@latin"), ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]);
    assert_eq!(names("kok_IN"), ["kok_IN", "kok"]);
}

#[test]
fn what_is_no_language_is_english() {
    for locale in ["", "C", "C.UTF-8", "POSIX", "a/b", "../th", "th_/x", "th@../x", "ไทย", "_TH", "@", ".", "thai"]
    {
        let words = words(locale);
        assert_eq!(words.language().names(), ["en"], "{locale}");
        assert_eq!((words.say("Close"), words.is_from_right()), ("Close", false), "{locale}");
    }
}

#[test]
fn the_first_name_that_is_set_counts() {
    let code = |set: &[(&str, &str)]| {
        let value = |name: &str| set.iter().find(|(known, _)| *known == name).map(|(_, value)| value.to_string());
        Language::from_environment(value).code().to_string()
    };
    assert_eq!(code(&[]), "en");
    assert_eq!(code(&[("LANG", "th_TH.UTF-8")]), "th");
    assert_eq!(code(&[("LANG", "th_TH.UTF-8"), ("LC_MESSAGES", "ar_EG.UTF-8")]), "ar");
    assert_eq!(code(&[("LANG", "th_TH.UTF-8"), ("LC_MESSAGES", "ar_EG.UTF-8"), ("LC_ALL", "C")]), "en");
    assert_eq!(code(&[("LANG", "th_TH.UTF-8"), ("LC_MESSAGES", ""), ("LC_ALL", "")]), "th");
}

#[test]
fn some_languages_are_read_from_the_right() {
    let is_from_right = |locale| Language::from_locale(locale).is_from_right();
    for locale in ["ar_EG.UTF-8", "he_IL", "fa", "ur_PK", "pa_PK", "sd_IN", "az_IR", "uz_UZ@arabic"] {
        assert!(is_from_right(locale), "{locale}");
    }
    for locale in ["th_TH", "en_US", "C", "pa_IN", "az_AZ", "sd_IN@devanagari", "ug_CN@latin", "arn_CL", "xx_YY"] {
        assert!(!is_from_right(locale), "{locale}");
    }
    // Hebrew has no translations yet, and English stands at the left.
    assert!(words("ar_MA").is_from_right() && !words("he_IL").is_from_right());
}

#[test]
fn texts_are_said_in_the_language_or_in_english() {
    assert_eq!(words("th_TH.UTF-8").say("Network"), "เครือข่าย");
    assert_eq!(words("ar_SA.UTF-8").say("Network"), "الشبكة");
    assert_eq!(words("xx_YY.UTF-8").say("Network"), "Network");
    assert_eq!(words("th").say("Nobody has translated this"), "Nobody has translated this");
    assert_eq!((words("th").say(""), to_say("Close")), ("", "Close"));
}

#[test]
fn values_come_to_their_places() {
    assert_eq!(words("th").fill("Until {time}.", &[("time", "9:00")]), "ถึง 9:00");
    let english = words("C");
    assert_eq!(english.fill("Until {time}.", &[("time", "9:00")]), "Until 9:00.");
    // A value is never taken for a place, and what is no place stays.
    let values = [("a", "{b}"), ("b", "2")];
    assert_eq!(english.fill("{b}{a} {c} {} {a b} {", &values), "2{b} {c} {} {a b} {");
    assert_eq!(english.fill("{ {a}", &[("a", "ก")]), "{ ก");
}

#[test]
fn another_language_may_have_another_order() {
    let file = entry("{a} of {b}", "{b}: {a}");
    let folder = Folder::new("order", &[("fi.po", file.as_bytes())]);
    let words = Words::with(Language::from_locale("fi_FI"), &[&folder.0]);
    assert_eq!(words.fill("{a} of {b}", &[("a", "1"), ("b", "2")]), "2: 1");
}

#[test]
fn values_keep_their_direction_between_texts_from_the_right() {
    let free = words("ar").fill("{free} of {size} free", &[("free", "239 GB"), ("size", "271 GB")]);
    assert_eq!(free, "\u{2068}239 GB\u{2069} متاحة من \u{2068}271 GB\u{2069}");
}

#[test]
fn files_add_to_what_is_built_in_and_replace_it() {
    let file = |close: &str, more: &str| entry("Close", close) + &entry(more, more);
    let own = Folder::new("own", &[("th.po", file("A", "one").as_bytes())]);
    let usual = Folder::new("usual", &[("th_TH.po", file("B", "two").as_bytes()), ("th.po", b"")]);
    let none = Path::new("/nowhere");
    let words = |folders: &[&Path]| Words::with(Language::from_locale("th_TH"), folders);
    let all = words(&[none, &own.0, &usual.0]);
    assert_eq!([all.say("Close"), all.say("Network")], ["A", "เครือข่าย"]);
    assert_eq!(words(&[&usual.0, &own.0]).say("Close"), "B");
    // One for the country needs only what differs.
    let both = [("th.po", file("A", "x")), ("th_TH.po", entry("Close", "B"))];
    let both = Folder::new("both", &both.each_ref().map(|(name, text)| (*name, text.as_bytes())));
    assert_eq!(words(&[&both.0]).say("Close"), "B");
}

#[test]
fn a_broken_file_loses_only_what_is_broken() {
    let entries = [
        "\u{feff}msgid \"\"\nmsgstr \"Language: xx\\n\"\n",
        "# A note\nmsgid \"Say \\\"{name}\\\"?\\n\"\r\n\"Now\"\nmsgstr \"\"\n  \"„{name}”?\\n\"\n\"Jetzt\"\n",
        "msgid \"Never\"\nmsgstr \"\"\n",
        "msgid \"{time} left\"\nmsgstr \"{tiem} da\"\n",
        "msgid \"Plain\"\nmsgstr \"{time}\"\n",
        "#, c-format, fuzzy\nmsgid \"Guess\"\nmsgstr \"x\"\n",
        "msgid \"After\"\nmsgstr \"y\"\n",
        "#~ msgid \"Old\"\n#~ msgstr \"x\"\n",
        "msgid \"File\"\nmsgid_plural \"Files\"\nmsgstr[0] \"x\"\nmsgstr[1] \"x\"\n",
        "msgid \"Open\"\nmsgstr \"never ends\nmsgid \"Two\" \"x\"\nmsgstr \"x\"\n",
        "msgctxt \"short\"\nmsgid \"May\"\nmsgstr \"M\"\nmsgid \"May\"\nmsgstr \"Mai\"\n",
        "<<<<<<< this is no translation\n\u{0}\nmsgid \"Last\"\nmsgstr \"z\"\nmsgid \"Cut",
    ];
    // It is not in UTF-8 in one place.
    let file = [entries.concat().as_bytes(), b"\nmsgid \"Latin\"\nmsgstr \"gr\xfc\xdf\"\n"].concat();
    let file = String::from_utf8_lossy(&file);
    let found: Vec<_> = po::read(&file).into_iter().map(|it| (it.context, it.english, it.own)).collect();
    let expected = [
        ("", "Say \"{name}\"?\nNow", "„{name}”?\nJetzt"),
        ("", "After", "y"),
        ("short", "May", "M"),
        ("", "Last", "z"),
    ];
    assert_eq!(found, expected.map(|(context, english, own)| (context.into(), english.into(), own.into())));
}

#[test]
fn no_file_is_too_broken() {
    let folder = Folder::new("broken", &[("th.po", b"\xff\xfe\x00msgid\"\"\"\\"), ("th_TH.po", b"msgstr \"x\"")]);
    fs::create_dir_all(folder.0.join("ar.po")).unwrap();
    assert_eq!(Words::with(Language::from_locale("th_TH"), &[&folder.0]).say("Close"), "ปิด");
    assert_eq!(Words::with(Language::from_locale("ar"), &[&folder.0]).say("Close"), "إغلاق");
    for text in ["", "\"", "msgid", "msgid \"", "msgid \"\\", "msgctxt \"a\"", "\"a\"\nmsgstr \"b\""] {
        assert!(po::read(text).is_empty(), "{text}");
    }
}

#[test]
fn the_built_in_languages_have_the_same_texts() {
    let texts = |name: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../assets/words/{name}.po"));
        let file = fs::read_to_string(path).unwrap();
        let mut texts: Vec<_> = po::read(&file).into_iter().map(|it| (it.context, it.english)).collect();
        // The first one says who made the file. No other one may be left out.
        assert_eq!(texts.len() + 1, file.lines().filter(|line| line.starts_with("msgid ")).count(), "{name}");
        texts.sort();
        let of_few: Vec<_> = texts.extract_if(.., |(context, _)| context == ALONE).collect();
        assert!(of_few.is_empty() || of_few.len() == MONTHS.len(), "{name}");
        assert!(texts.windows(2).all(|two| two[0] != two[1]), "{name} says something twice");
        texts
    };
    let thai = texts("th");
    for file in fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/words")).unwrap() {
        let name = file.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned();
        assert_eq!(thai, texts(&name), "{name}");
    }
    for name in DAYS.iter().chain(&MONTHS) {
        assert!(thai.contains(&(String::new(), name.to_string())), "{name}");
        assert!(thai.contains(&(SHORT.into(), name[..3].into())), "{name} in short");
    }
}

#[test]
fn a_near_language_is_closer_than_english() {
    let files = |locale| Language::from_locale(locale).files();
    assert_eq!(files("th_TH.UTF-8"), ["th_TH", "th"]);
    assert_eq!(files("zh_CN.UTF-8"), ["zh_CN", "zh"]);
    assert_eq!(files("zh_HK.UTF-8"), ["zh_HK", "zh", "zh_TW"]);
    assert_eq!(files("zh_SG"), ["zh_SG", "zh", "zh_CN"]);
    assert_eq!(files("pt_PT"), ["pt_PT", "pt", "pt_BR"]);
}

#[test]
fn a_month_without_a_day_has_its_own_form() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/words");
    let words = |locale| Words::with(Language::from_locale(locale), &[&folder]);
    let monday = date(2026, 12, 28);
    assert_eq!(words("ru_RU").long_date(monday), "понедельник, 28 декабря 2026 г.");
    assert_eq!(words("zh_HK").long_date(monday), "2026年12月28日 星期一");
    let heading = |locale| words(locale).month(monday);
    assert_eq!(
        ["C", "ru", "vi", "ja"].map(heading),
        ["December 2026", "Декабрь 2026", "Tháng 12 năm 2026", "2026年12月"]
    );
}

#[test]
fn dates_are_those_of_the_language() {
    let long = |locale, date| words(locale).long_date(date);
    let short = |locale, date| words(locale).short_date(date);
    let monday = date(2026, 12, 28);
    assert_eq!(long("en_GB", monday), "Monday, 28 December 2026");
    assert_eq!(long("th_TH", monday), "วันจันทร์ที่ 28 ธันวาคม 2569");
    assert_eq!(long("ar_EG", monday), "الاثنين، 28 ديسمبر 2026");
    assert_eq!(short("C", monday), "Mon 28 Dec 2026");
    assert_eq!(short("th_TH", monday), "จ. 28 ธ.ค. 2569");
    assert_eq!(short("ar_EG", monday), "الاثنين 28 ديسمبر 2026");
    assert_eq!(["C", "th"].map(|locale| words(locale).day(monday)), ["Mon 28", "จ. 28"]);
    // Only Thai counts since the Buddha, also where nothing is translated.
    assert_eq!(long("lo_LA", monday), "Monday, 28 December 2026");
    // The year 2571 has no such day.
    assert_eq!(long("th", date(2028, 2, 29)), "วันอังคารที่ 29 กุมภาพันธ์ 2571");
    assert_eq!((long("th", date(2026, 5, 3)), short("th", date(2026, 5, 3))), {
        ("วันอาทิตย์ที่ 3 พฤษภาคม 2569".to_string(), "อา. 3 พ.ค. 2569".to_string())
    });
    assert_eq!(short("th", Date::MAX), "ศ. 31 ธ.ค. 10542");
    assert_eq!(long("th", date(-1, 1, 1)), "วันศุกร์ที่ 1 มกราคม 542");
}

#[test]
fn times_have_12_or_24_hours() {
    let say = |locale, hour, hours, seconds| words(locale).time(time(hour, 5, 7, 999), hours, seconds);
    let (twelve, more) = (Hours::Twelve, Hours::TwentyFour);
    assert_eq!([0, 9, 23].map(|hour| say("en_GB", hour, more, false)), ["00:05", "09:05", "23:05"]);
    assert_eq!(say("th", 0, more, true), "00:05:07");
    let all = [0, 1, 11, 12, 13, 23].map(|hour| say("en_US", hour, twelve, false));
    assert_eq!(all, ["12:05 AM", "1:05 AM", "11:05 AM", "12:05 PM", "1:05 PM", "11:05 PM"]);
    assert_eq!(say("en_US", 12, twelve, true), "12:05:07 PM");
    assert_eq!([0, 12].map(|hour| say("ar", hour, twelve, false)), ["12:05 ص", "12:05 م"]);
    assert_eq!(say("th", 13, twelve, false), "1:05 PM");
}

#[test]
fn a_time_is_read_as_it_is_said() {
    for locale in ["en_US", "en_GB", "th_TH", "ar_EG"] {
        for hours in [Hours::Twelve, Hours::TwentyFour] {
            for hour in 0..24 {
                let (said, is) = (words(locale).time(time(hour, 5, 0, 0), hours, false), time(hour, 5, 0, 0));
                assert_eq!(read_time(&said), Some(is), "{said}");
            }
        }
    }
    let others = [("9", 9, 0), ("7.30", 7, 30), (" 12:15am", 0, 15), ("๑๙:๓๐ น.", 19, 30), ("٧:٣٠ م", 19, 30)];
    let others = others.into_iter().chain([("上午 9:30", 9, 30), ("오후 12:05", 12, 5), ("9:30 CH", 21, 30)]);
    for (text, hour, minute) in others {
        assert_eq!(read_time(text), Some(time(hour, minute, 0, 0)), "{text}");
    }
    for wrong in ["", "x", "24:00", "9:60", "13 pm", "9:30 tea", "tea 9:30", "午後 9:30 pm", "下午 13:00", ":", "9:-3"]
    {
        assert_eq!(read_time(wrong), None, "{wrong}");
    }
}

#[test]
fn a_language_knows_what_is_usual() {
    use Hours::{Twelve, TwentyFour};
    use Weekday::{Friday, Monday, Saturday, Sunday};
    let expected = [
        ("C", TwentyFour, Monday),
        ("en_US.UTF-8", Twelve, Sunday),
        ("en_GB", TwentyFour, Monday),
        ("th_TH.UTF-8", TwentyFour, Monday),
        ("th", TwentyFour, Monday),
        ("ar_EG", Twelve, Saturday),
        ("ar", Twelve, Saturday),
        ("ar_SA", Twelve, Sunday),
        ("ar_MA", Twelve, Monday),
        ("de_DE", TwentyFour, Monday),
        ("pt_BR", TwentyFour, Sunday),
        ("es_MX", Twelve, Sunday),
        ("es_ES", TwentyFour, Monday),
        ("ja_JP", TwentyFour, Sunday),
        ("dv_MV", TwentyFour, Friday),
        ("xx_YY", TwentyFour, Monday),
    ];
    for (locale, hours, first_day) in expected {
        let language = Language::from_locale(locale);
        assert_eq!((language.hours(), language.first_day()), (hours, first_day), "{locale}");
    }
}

#[test]
fn a_span_says_only_what_is_needed() {
    let words = words("en");
    let day = date(2026, 12, 28);
    let span = |from, until, is_whole| words.span(from, until, is_whole, Hours::TwentyFour);
    assert_eq!(span(day.at(9, 0, 0, 0), day.at(10, 30, 0, 0), false), "09:00 – 10:30");
    assert_eq!(span(day.at(9, 0, 0, 0), day.at(9, 0, 0, 0), false), "09:00");
    assert_eq!(span(day.at(23, 0, 0, 0), date(2026, 12, 29).at(4, 0, 0, 0), false), "Mon 28, 23:00 – Tue 29, 04:00");
    assert_eq!(span(day.into(), date(2026, 12, 29).into(), true), "All day");
    assert_eq!(span(day.into(), date(2026, 12, 31).into(), true), "Mon 28 – Wed 30");
    assert_eq!(words.near(day, day), "Today");
    assert_eq!(words.near(date(2026, 12, 29), day), "Tomorrow");
    assert_eq!(words.near(date(2026, 12, 30), day), "Wed 30 Dec 2026");
}
