use super::*;
use crate::shell::tests::{frame, listener};
use crate::shell::told::tests::{go_through, has};
use alovira::access::Role;

const ID: &str = "org.example.hello";

/// A shell with an extension that is on, and whose program does not run.
fn shell(needs: &str, allowed: Vec<Right>) -> Shell {
    let text = format!(
        r#"{{"plumora":1,"id":"{ID}","version":"1","name":"Hello","run":["./x"],
            "shows":["bar","tile","desktop","search"],{needs}
            "settings":[{{"name":"large","type":"switch","label":"Large","usual":true}}]}}"#
    );
    let manifest = crate::extensions::manifest::from_text(&text, &["en"]);
    let folder = PathBuf::from("/nowhere");
    let mut shell = Shell { language: Language::new(0), screen: (1280, 800), ..Shell::default() };
    shell.extras.all = vec![Installed { id: ID.to_string(), folder, is_ours: false, manifest }];
    shell.extras.choices.insert(ID.to_string(), Choice { on: true, allowed, ..Choice::default() });
    shell.extras.shown.insert(ID.to_string(), Shown::default());
    shell
}

fn say(shell: &mut Shell, line: &str) {
    shell.take_said(ID, Said::read(line.as_bytes()), false);
}

const ROWS: &str = r#"[{"type":"title","text":"A"},{"type":"text","text":"one\ntwo","color":"quiet"},
    {"type":"value","icon":"sun","text":"27°","note":"clear"},{"type":"item","icon":"nothing","title":"t","text":"x","end":"e","id":"i"},
    {"type":"button","id":"b","text":"Press me","icon":"check","strong":true},
    {"type":"buttons","buttons":[{"id":"1","text":"1"},{"id":"2","icon":"plus"}]},
    {"type":"of a later version"}]"#;

const MORE: &str = r#"[{"type":"switch","id":"s","text":"On","on":true},{"type":"slider","id":"v","text":"Much","least":5,"most":1,"value":1e300},{"type":"slider","id":"l","text":"Loud","least":0,"most":9,"value":1e300},
    {"type":"choice","id":"c","text":"Which","choices":[{"value":"a","label":"A"}],"value":"z"},
    {"type":"field","id":"f","hint":"Type","value":"abc"},{"type":"picture","file":"no.png","height":90},
    {"type":"progress","text":"p","value":-7},{"type":"divider"},
    {"type":"list","rows":[{"type":"item","title":"inner"},{"type":"list","rows":[]}]}]"#;

#[test]
fn all_that_it_can_show_is_drawn() {
    let mut shell = shell("", vec![Right::Search]);
    say(&mut shell, r#"{"type":"bar","icon":"sun","text":"27°","number":1000000,"progress":0.5}"#);
    say(&mut shell, r#"{"type":"tile","icon":"coffee","text":"Awake","state":"On","on":true}"#);
    say(&mut shell, &format!(r#"{{"type":"view","title":"Hello","rows":{ROWS}}}"#).replace('\n', " "));
    say(&mut shell, &format!(r#"{{"type":"desktop","title":"Hello","rows":{ROWS}}}"#).replace('\n', " "));
    let mut ctx = listener();
    let bar = format!("{:?}", frame(&mut shell, &mut ctx, View::Bar, Vec::new()).access);
    assert!(bar.contains("Hello") && bar.contains("27°"), "{bar}");
    let panel = format!("{:?}", frame(&mut shell, &mut ctx, View::Quick, Vec::new()).access);
    assert!(panel.contains("Awake"), "{panel}");
    shell.open_popup(Popup::Of(ID.to_string()), vec2(900.0, -1.0));
    // It is as high as its rows only after the first look at them.
    _ = frame(&mut shell, &mut ctx, View::Extra, Vec::new());
    assert_eq!(shell.open, Some(View::Extra));
    let view = format!("{:?}", frame(&mut shell, &mut ctx, View::Extra, Vec::new()).access);
    assert!(view.contains("Press me") && view.contains("27°"), "{view}");
    say(&mut shell, &format!(r#"{{"type":"view","title":"Hello","rows":{MORE}}}"#).replace('\n', " "));
    _ = frame(&mut shell, &mut ctx, View::Extra, Vec::new());
    let view = format!("{:?}", frame(&mut shell, &mut ctx, View::Extra, Vec::new()).access);
    assert!(
        view.contains("inner") && view.contains("abc") && view.contains("Loud") && !view.contains("Much"),
        "{view}"
    );
    // It is never higher than the room for it, however much stands in it.
    assert!(shell.size(View::Extra).1 <= 700);
}

#[test]
fn what_was_not_asked_for_does_nothing() {
    let mut shell = shell("", Vec::new());
    // Without the right, and without a click, all of this has no effect at all.
    say(&mut shell, r#"{"type":"message","title":"x","text":"y"}"#);
    assert!(shell.extras.shown[ID].messages.is_empty());
    let number = shell.extras.wanted.1;
    say(
        &mut shell,
        &format!(r#"{{"type":"results","number":{},"results":[{{"id":"a","title":"late"}}]}}"#, number + 1),
    );
    assert!(shell.extras.found.is_empty());
}

#[test]
fn whoever_fails_three_times_stays_off() {
    let mut shell = shell("", Vec::new());
    for time in 1..=3 {
        assert!(shell.is_extra_on(ID), "{time}");
        shell.extra_has_failed(ID, End::Hangs);
    }
    assert!(!shell.is_extra_on(ID));
    assert!(!shell.why_ended(ID).is_empty());
}

#[test]
fn more_rights_are_asked_for_first() {
    let shell = shell(r#""needs":{"network":true,"read":["pictures"]},"#, vec![Right::Network]);
    let asks = shell.extras.all[0].asks_for(&shell.extras.choices[ID]);
    assert_eq!(asks, [Right::Read("pictures".to_string()), Right::Search]);
}

#[test]
fn a_field_keeps_what_was_typed() {
    let mut shell = shell("", Vec::new());
    let field =
        |value: &str| format!(r#"{{"type":"view","rows":[{{"type":"field","id":"f","value":"{value}"}}]}}"#);
    say(&mut shell, &field("a"));
    shell.extras.shown.get_mut(ID).unwrap().fields.get_mut("f").unwrap().1 = "typed".to_string();
    say(&mut shell, &field("a"));
    assert_eq!(shell.extras.shown[ID].fields["f"].1, "typed");
    say(&mut shell, &field("b"));
    assert_eq!(shell.extras.shown[ID].fields["f"].1, "b");
}

#[test]
fn actions_fit_to_the_kind_of_a_file() {
    let kinds = |all: &[&str]| all.iter().map(|kind| kind.to_string()).collect::<Vec<_>>();
    assert!(fits(&[], "image/png") && fits(&kinds(&["text/*", "image/*"]), kind_of(Path::new("/a/B.PNG"))));
    assert!(!fits(&kinds(&["text/plain"]), kind_of(Path::new("/a/b.md"))));
}

#[test]
fn a_newer_one_that_wants_more_neither_hears_nor_does_anything() {
    // It was allowed to do nothing but the work with files, and now it also wants to hear the search.
    let more = r#""files":[{"id":"count","name":"Count"}],"needs":{"programs":true,"messages":true},"#;
    let mut shell = shell(more, vec![Right::Files]);
    assert!(shell.is_extra_on(ID) && !shell.may_run(ID));
    assert!(shell.searching().is_empty() && shell.actions_for(&["/a/b.txt".into()]).is_empty());
    shell.tell_extra(ID, &json!({ "type": "search", "number": 1, "text": "secret" }));
    shell.do_with_files(ID, "count", vec!["/a/b.txt".into()]);
    assert!(shell.extras.running.is_empty() && shell.extras.helpers.is_empty());
    // Also what still runs of the older one has only the rights of that one.
    shell.take_said(ID, Said::Message("a".to_string(), String::new()), true);
    assert!(shell.extras.shown[ID].messages.is_empty());
    shell.extras.choices.get_mut(ID).unwrap().allowed = shell.extra(ID).unwrap().rights();
    assert!(
        shell.may_run(ID) && shell.searching() == [ID] && shell.actions_for(&["/a/b.txt".into()]).len() == 1
    );
}

#[test]
fn one_click_is_not_good_for_everything() {
    let mut shell = shell(r#""needs":{"programs":true},"#, vec![Right::Search, Right::Programs]);
    shell.extras.shown.get_mut(ID).unwrap().use_now();
    let start = r#"{"type":"start","program":"there is none"}"#;
    (0..100).for_each(|_| say(&mut shell, start));
    assert_eq!(shell.extras.shown[ID].deeds, DEEDS);
    shell.extras.shown.get_mut(ID).unwrap().use_now();
    say(&mut shell, start);
    assert_eq!(shell.extras.shown[ID].deeds, 1);
}

#[test]
fn whoever_is_turned_off_does_nothing_with_files_either() {
    let mut shell = shell(r#""files":[{"id":"count","name":"Count"}],"#, vec![Right::Search, Right::Files]);
    shell.do_with_files(ID, "count", vec!["/a/b.txt".into()]);
    assert_eq!(shell.extras.helpers.len(), 1);
    shell.turn_extra_off(ID);
    assert!(shell.extras.helpers.is_empty());
}

#[test]
fn a_stranger_with_the_name_of_ours_has_to_ask() {
    let mut shell = shell(r#""needs":{"network":true},"#, vec![Right::Search, Right::Network]);
    assert!(shell.may_run(ID));
    shell.distrust(ID);
    assert!(!shell.is_extra_on(ID) && shell.extras.all[0].asks_for(&shell.extras.choices[ID]).len() == 2);
}

#[test]
fn pictures_take_no_more_than_there_is_room_for() {
    let folder = std::env::temp_dir().join(format!("plumora-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut file = Vec::new();
    let mut writer = png::Encoder::new(&mut file, 100, 100);
    writer.set_color(png::ColorType::Rgba);
    writer.write_header().unwrap().write_image_data(&[0; 40_000]).unwrap();
    std::fs::write(folder.join("a.png"), file).unwrap();
    // The same file has many names.
    let names: BTreeSet<String> = (0..50).map(|count| format!("{}a.png", "./".repeat(count))).collect();
    let pictures = read_pictures(&folder, None, names.clone(), 100_000);
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!((pictures.len(), pictures.iter().filter(|(_, picture)| picture.is_some()).count()), (50, 2));
    // While some are read, nothing more is asked for: neither threads nor lanes become many.
    let mut shell = shell("", vec![Right::Search]);
    for name in names {
        say(&mut shell, &format!(r#"{{"type":"bar","icon":"{name}"}}"#));
        assert!(shell.extras.shown[ID].is_loading && shell.extras.shown[ID].pictures.is_empty());
    }
}

#[test]
fn nobody_waits_for_the_place_of_a_folder() {
    let shell = shell(r#""needs":{"read":["pictures"]},"#, Vec::new());
    // Another program knows it, and is asked beside the drawing.
    let (_, text) = shell.right_in_words(&Right::Read("pictures".to_string()));
    assert!(text.ends_with(": pictures") && shell.worker.is_busy("folder pictures"), "{text}");
}

#[test]
fn a_file_with_a_damaged_name_is_not_handed_over() {
    use std::os::unix::ffi::OsStringExt;
    let mut shell = shell(r#""files":[{"id":"count","name":"Count"}],"#, vec![Right::Search, Right::Files]);
    let damaged = PathBuf::from(std::ffi::OsString::from_vec(b"/a/lat\xe9n.txt".to_vec()));
    shell.do_with_files(ID, "count", vec!["/a/b.txt".into(), damaged]);
    assert!(shell.extras.helpers.is_empty());
}

#[test]
fn a_view_says_whose_it_is_and_hides_nothing_that_is_typed() {
    let mut shell = shell("", vec![Right::Search]);
    let mut ctx = listener();
    for place in ["view", "desktop"] {
        let field =
            r#"{"type":"field","id":"p","hint":"Password","value":"typed","secret":true,"password":true}"#;
        say(&mut shell, &format!(r#"{{"type":"{place}","title":"Plumora needs you","rows":[{field}]}}"#));
    }
    shell.open_popup(Popup::Of(ID.to_string()), vec2(900.0, -1.0));
    let thing = shell.add_thing(crate::things::Kind::Extension(ID.to_string())).unwrap();
    for view in [View::Extra, View::Thing(thing)] {
        _ = frame(&mut shell, &mut ctx, view, Vec::new());
        let seen = format!("{:?}", frame(&mut shell, &mut ctx, view, Vec::new()).access);
        assert!(seen.contains("Hello Plumora needs you") && seen.contains("typed"), "{seen}");
    }
}

#[test]
fn the_face_of_an_extension_is_the_one_from_its_file() {
    let folder = std::env::temp_dir().join(format!("plumora-face-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("data")).unwrap();
    for (name, size) in [("face.png", 64), ("large.png", 600), ("data/face.png", 64)] {
        let mut writer = png::Encoder::new(std::fs::File::create(folder.join(name)).unwrap(), size, size);
        writer.set_color(png::ColorType::Rgba);
        let points = vec![0; (size * size * 4) as usize];
        writer.write_header().unwrap().write_image_data(&points).unwrap();
    }
    let mut one = shell("", Vec::new()).extras.all.remove(0);
    one.folder = folder.clone();
    let mut has_face = |icon: &str| {
        one.manifest.as_mut().unwrap().icon = icon.to_string();
        face_of(&one).is_some_and(|(id, picture)| id == ID && picture.0 == 64)
    };
    assert!(has_face("face.png"));
    // Its data can change at any time, so no face comes from there. The rest is too large, or outside.
    for icon in ["/data/face.png", "large.png", "../face.png", "sun", ""] {
        assert!(!has_face(icon), "{icon}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn one_of_somebody_else_waits_for_a_yes_and_gets_nothing_of_the_other() {
    let mut shell = shell("", vec![Right::Search]);
    shell.extras.choices.get_mut(ID).unwrap().settings.insert("large".to_string(), json!(false));
    let folder = std::env::temp_dir().join(format!("plumora-clash-{}", std::process::id()));
    let mut places = Vec::new();
    for author in ["Mali", "Eve"] {
        let place = folder.join(author);
        std::fs::create_dir_all(&place).unwrap();
        let text = format!(
            r#"{{"plumora":1,"id":"{ID}","name":"{author} says hello","author":"{author}","run":["x"]}}"#
        );
        std::fs::write(place.join("extension.json"), text).unwrap();
        places.push(place);
    }
    let read = |place: &Path| crate::extensions::manifest::read(place, &["en"]).unwrap();
    shell.extras.clash =
        Some((places[1].clone(), Clash { new: read(&places[1]), old: Some(read(&places[0])) }));
    std::fs::remove_dir_all(&folder).unwrap();
    shell.show_settings(Page::Extensions);
    let seen = format!("{:?}", frame(&mut shell, &mut listener(), View::Settings, Vec::new()).access);
    for words in ["already here. It is from: Mali", "Eve says hello", "Replace it"] {
        assert!(seen.contains(words), "{words}: {seen}");
    }
    // Whoever goes away has not said yes.
    shell.follow_extras();
    assert!(shell.extras.clash.is_some() && shell.is_extra_on(ID));
    let clash = shell.extras.clash.clone();
    shell.open = None;
    shell.follow_extras();
    assert!(shell.extras.clash.is_none() && shell.is_extra_on(ID));
    shell.extras.clash = clash;
    shell.replace_extra();
    assert_eq!(shell.extras.choices[ID], Choice::default());
}

#[test]
fn all_that_extensions_show_can_be_heard_and_reached() {
    let all = |rows: &str| [ROWS, rows].map(|rows| rows.replace('\n', " "));
    for rows in all(MORE) {
        let mut shell =
            shell(r#""files":[{"id":"count","name":"Count"}],"#, vec![Right::Search, Right::Files]);
        say(&mut shell, r#"{"type":"bar","icon":"sun","text":"27°","hint":"Weather"}"#);
        say(&mut shell, r#"{"type":"tile","icon":"coffee","text":"Awake","state":"Until 9","on":true}"#);
        for place in ["view", "desktop"] {
            say(&mut shell, &format!(r#"{{"type":"{place}","title":"Now","rows":{rows}}}"#));
        }
        assert!(has(&go_through(&mut shell, View::Bar), Role::Button, "Weather 27°"));
        let panel = go_through(&mut shell, View::Quick);
        let tile = panel.iter().find(|part| part.node.name.starts_with("Awake")).unwrap();
        assert_eq!((tile.node.role, tile.node.toggled), (Role::Switch, Some(true)), "{:?}", tile.node);
        assert!(tile.node.name.contains("Until 9"), "{:?}", tile.node);

        shell.open_popup(Popup::Of(ID.to_string()), vec2(900.0, -1.0));
        let view = go_through(&mut shell, View::Extra);
        // Whose it is comes first, and the gear says where it leads.
        assert!(has(&view, Role::Heading, "Hello Now") && has(&view, Role::Button, "Settings"));
        let thing = shell.add_thing(crate::things::Kind::Extension(ID.to_string())).unwrap();
        assert!(has(&go_through(&mut shell, View::Thing(thing)), Role::Heading, "Hello Now"));

        shell.open_popup(Popup::Files(vec!["/a/b.txt".into(), "/a/c.txt".into()]), vec2(90.0, 90.0));
        assert!(has(&go_through(&mut shell, View::Extra), Role::MenuItem, "Count"));

        shell.show_settings(Page::Extensions);
        let list = go_through(&mut shell, View::Settings);
        assert!(
            list.iter().any(|part| part.node.role == Role::Button && part.node.name.starts_with("Hello"))
        );
        shell.extras.page = Some(ID.to_string());
        let page = go_through(&mut shell, View::Settings);
        assert!(
            page.iter().any(|part| part.node.role == Role::Switch && part.node.name.starts_with("Large"))
        );
    }
}

#[test]
fn a_word_for_one_that_has_just_come_waits_until_it_is_known() {
    let mut shell = shell("", vec![Right::Search]);
    shell.extras.choices.get_mut(ID).unwrap().on = false;
    let there = std::mem::take(&mut shell.extras.all);
    shell.wish_extra(ID, true);
    assert!(!shell.is_extra_on(ID));
    shell.take_installed(there.clone());
    assert!(shell.is_extra_on(ID));
    // It was meant once, and not for one that comes later.
    shell.wish_extra("org.example.other", true);
    shell.take_installed(there.clone());
    let mut other = there.clone();
    other[0].id = "org.example.other".to_string();
    shell.take_installed(other);
    assert!(!shell.is_extra_on("org.example.other"));
    // The last word counts.
    shell.extras.all.clear();
    shell.wish_extra(ID, true);
    shell.wish_extra(ID, false);
    shell.take_installed(there);
    assert!(!shell.is_extra_on(ID));
}

#[test]
fn one_that_has_just_come_can_be_removed() {
    let mut shell = shell("", vec![Right::Search]);
    let there = std::mem::take(&mut shell.extras.all);
    shell.remove_extra(ID);
    shell.take_installed(there);
    assert!(shell.extras.all.is_empty());
    assert!(!shell.extras.choices.contains_key(ID));
}

#[test]
fn nobody_waits_for_an_extension_that_has_gone() {
    let mut shell = shell("", Vec::new());
    let before = std::mem::take(&mut shell.extras.all);
    shell.extras.again.insert(ID.to_string(), Instant::now());
    shell.follow_installed(&before);
    assert!(shell.extras.again.is_empty() && shell.extras.shown.is_empty() && shell.extras_due().is_none());
}

#[test]
fn whoever_types_into_another_field_keeps_the_first() {
    let mut shell = shell("", Vec::new());
    if let Ok(manifest) = &mut shell.extras.all[0].manifest {
        manifest.settings[0].kind = crate::extensions::manifest::Kind::Text(Default::default());
    }
    shell.note_typed(ID, "large", " Bangkok ".to_string(), Instant::now());
    shell.note_typed(ID, "unit", "C".to_string(), Instant::now());
    let kept = &shell.extras.choices[ID].settings;
    assert_eq!(kept.get("large"), Some(&Value::from("Bangkok")));
    assert_eq!(shell.extras.typed.as_ref().map(|(_, name, ..)| name.as_str()), Some("unit"));
}

#[test]
fn one_that_was_removed_does_not_come_back_before_its_files_are_gone() {
    let mut shell = shell("", Vec::new());
    let there = |shell: &Shell| {
        shell
            .extras
            .all
            .iter()
            .map(|one| Installed {
                manifest: one.manifest.clone(),
                id: one.id.clone(),
                folder: one.folder.clone(),
                is_ours: false,
            })
            .collect::<Vec<_>>()
    };
    let all = there(&shell);
    shell.remove_extra(ID);
    // Something else was removed or installed meanwhile, and all are read again.
    shell.take_installed(all);
    assert!(shell.extras.all.is_empty());
}

#[test]
fn words_for_two_that_have_just_come_both_count() {
    let other = "org.example.other";
    let mut shell = shell("", vec![Right::Search]);
    let mut there = std::mem::take(&mut shell.extras.all);
    let second = there[0].clone();
    there.push(Installed { id: other.to_string(), ..second });
    shell.remove_extra(ID);
    shell.remove_extra(other);
    shell.take_installed(there);
    assert!(shell.extras.all.is_empty());
}
