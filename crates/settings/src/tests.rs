use std::fs;

use crate::{ALL, BAR_DATE, BAR_PROGRAMS, BAR_SECONDS, DARK, HOURS, Hours, ICONS, Settings, Wrong, called};

fn wrong(place: &str, why: &str) -> Wrong {
    Wrong { place: place.into(), why: why.into() }
}

#[test]
fn without_a_file_everything_is_usual() {
    let settings = Settings::load("/nowhere/settings.toml".as_ref()).unwrap();
    assert!(!settings.get(&DARK) && settings.get(&BAR_DATE));
    assert_eq!(settings.get(&HOURS), Hours::Usual);
    assert_eq!((settings.text(), settings.wrong()), (String::new(), Vec::new()));
}

#[test]
fn a_change_leaves_the_rest_of_the_file_alone() {
    let text = "# mine\n[look]\ndark = false # at night\nlater = 3\n\n[bar]\nseconds = true\n";
    let mut settings = Settings::read(text);
    settings.set(&DARK, &true);
    assert_eq!(settings.text(), text.replace("false", "true"));
    settings.set(&HOURS, &Hours::TwentyFour);
    assert!(settings.text().ends_with("seconds = true\n\n[time]\nhours = \"24\"\n"), "{}", settings.text());
    let again = Settings::read(&settings.text());
    assert!(again.get(&DARK) && again.get(&BAR_SECONDS));
    assert_eq!(again.get(&HOURS), Hours::TwentyFour);
}

#[test]
fn what_is_wrong_counts_as_the_usual_and_stays() {
    let text = "[bar]\nseconds = \"maybe\"\ndate = false\n[time]\nhours = 12\n[other]\nthing = 1\n";
    let settings = Settings::read(text);
    assert!(!settings.get(&BAR_SECONDS) && !settings.get(&BAR_DATE));
    assert_eq!(settings.get(&HOURS), Hours::Usual);
    assert_eq!(settings.text(), text);
    let expected = [
        wrong("bar.seconds", "has to be true or false"),
        wrong("time.hours", "has to be one of usual, 12, 24"),
        wrong("other.thing", "is no setting"),
    ];
    assert_eq!(settings.wrong(), expected);
}

#[test]
fn all_settings_are_described() {
    let page = include_str!("../../../docs/settings.md");
    for setting in crate::ALL {
        assert!(page.contains(&format!("\n| `{}` |", setting.name())), "{} is not in docs/settings.md", setting.name());
    }
}

#[test]
fn names_stay_in_their_order_and_none_is_there_twice() {
    let mut settings = Settings::read("[bar]\nprograms = [\"b\", \"\", \"a\", \"b\"]\n[look]\nicons = \" \"\n");
    assert_eq!(settings.get(&BAR_PROGRAMS), ["b", "a"]);
    assert_eq!(settings.get(&ICONS), "Plumora");
    settings.set_typed("bar.programs", "files, org.a.Web").unwrap();
    assert_eq!(settings.get(&BAR_PROGRAMS), ["files", "org.a.Web"]);
    settings.set_typed("bar.programs", "").unwrap();
    assert!(settings.get(&BAR_PROGRAMS).is_empty());
    assert!(settings.text().contains("programs = []"), "{}", settings.text());
    settings.set(&ICONS, &"Papirus".into());
    assert_eq!(Settings::read(&settings.text()).get(&ICONS), "Papirus");
}

#[test]
fn only_workspaces_that_can_be_have_names() {
    let names = |text: &str| Settings::read(&format!("[windows]\nspace_names = {text}\n")).get(&crate::SPACE_NAMES);
    assert_eq!(names("[\"2 = Mail\", \"1 = งาน\"]"), [(2, "Mail".to_string()), (1, "งาน".to_string())]);
    for wrong in ["[\"0 = a\"]", "[\"33 = a\"]", "[\"x = a\"]", "[\"1 = a, b\"]", "[\"1 = \"]", "3"] {
        assert!(names(wrong).is_empty(), "{wrong}");
    }
}

#[test]
fn lines_that_are_no_toml_become_comments() {
    let settings = Settings::read("[look]\ndark = true\nnonsense here\n[bar\nseconds = true\n[time]\nhours = \"12\"\n");
    assert!(settings.get(&DARK));
    assert_eq!(settings.get(&HOURS), Hours::Twelve);
    assert!(settings.text().contains("\n# nonsense here\n# [bar\n"), "{}", settings.text());
    assert_eq!(
        settings.wrong()[..2],
        [wrong("line 3", "cannot be understood"), wrong("line 4", "cannot be understood")]
    );
}

#[test]
fn no_file_is_too_broken() {
    for text in [
        "\0",
        "ไทย",
        "= = =",
        "[",
        "a = \"\"\"\nnever\nends",
        "[look]\n[look]\ndark = true",
        "\u{feff}x",
        "a.b.c = [\n1,\n",
    ] {
        let settings = Settings::read(text);
        assert!(!settings.wrong().is_empty(), "{text:?}");
        for word in text.replace('\0', "\u{fffd}").split_whitespace() {
            assert!(settings.text().contains(word), "{text:?} became {:?}", settings.text());
        }
    }
}

#[test]
fn a_table_of_the_wrong_kind_can_still_be_set() {
    let mut settings = Settings::read("look = 3\n");
    assert_eq!(settings.wrong(), [wrong("look", "is no setting")]);
    settings.set(&DARK, &true);
    assert!(Settings::read(&settings.text()).get(&DARK));
    let mut settings = Settings::read("look = { dark = false }\n");
    settings.set(&DARK, &true);
    assert!(Settings::read(&settings.text()).get(&DARK));
}

#[test]
fn any_setting_can_be_typed() {
    let mut settings = Settings::default();
    settings.set_typed("look.dark", "on").unwrap();
    assert!(settings.get(&DARK));
    assert_eq!(settings.set_typed("look.dark", "blue"), Err("look.dark has to be true or false".into()));
    assert_eq!(settings.set_typed("look", "on"), Err("there is no setting look".into()));
    assert_eq!(settings.shown(called("look.dark").unwrap()).to_string(), "true");
    settings.forget("look.dark");
    assert_eq!((settings.get(&DARK), settings.text()), (false, String::new()));
}

#[test]
fn every_setting_has_its_own_name_and_a_usual_that_fits() {
    for (place, setting) in ALL.iter().enumerate() {
        assert_eq!(setting.name().split('.').filter(|part| !part.is_empty()).count(), 2, "{}", setting.name());
        assert!(setting.fits(&setting.usual()), "{}", setting.name());
        assert!(ALL[..place].iter().all(|other| other.name() != setting.name()), "{}", setting.name());
    }
}

#[test]
fn a_file_is_kept() {
    let folder = std::env::temp_dir().join(format!("plumora-settings-{}", std::process::id()));
    let path = folder.join("plumora/settings.toml");
    let mut settings = Settings::default();
    settings.set(&DARK, &true);
    settings.save(&path).unwrap();
    assert!(Settings::load(&path).unwrap().get(&DARK));
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_themes_for_gtk_have_the_same_accents() {
    let list = include_str!("../../../package/accents");
    let told: Vec<_> = list.lines().filter(|line| !line.starts_with('#')).collect();
    let ours = crate::ACCENT.kind.0.iter().map(|(name, accent)| {
        let [light, dark] = accent.colors();
        format!("{name} {light:06X} {dark:06X}")
    });
    assert_eq!(told, ours.collect::<Vec<_>>());
}
