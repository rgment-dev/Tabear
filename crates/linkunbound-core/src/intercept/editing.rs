#[cfg(test)]
use super::{watched::watched_on, *};
#[cfg(test)]
use crate::{Browser, Store};
#[cfg(test)]
use serde_json::json;

const LINK: &str = "https://example.com/a";
const PAGE: &str = "app://main/home";

fn here(windows: String, macos: String, linux: &str) -> String {
    match Os::here() {
        Some(Os::Windows) => windows,
        Some(Os::Macos) => macos,
        _ => linux.to_owned(),
    }
}

fn app(stem: &str) -> String {
    here(format!("{stem}.exe"), format!("com.{stem}.app"), stem)
}

fn draft(name: &str, stem: &str) -> Draft {
    Draft {
        name: name.to_owned(),
        app: app(stem),
        ui_origins: vec!["app://main".to_owned()],
        links: Links::All,
    }
}

fn holding(names: &[&str]) -> Chosen {
    let mut chosen = Chosen::default();
    for name in names {
        let stem = name.to_lowercase();
        chosen.add(&draft(name, &stem), &[]).expect("added");
    }
    chosen
}

fn ids(chosen: &Chosen) -> Vec<&str> {
    chosen.customs.iter().map(|one| one.id.as_str()).collect()
}

fn wildcard(said: &str) -> Links {
    Links::Wildcard(said.to_owned())
}

fn regex(said: &str) -> Links {
    Links::Regex(said.to_owned())
}

fn taken<'a>(links: &Links, among: &[&'a str]) -> Vec<&'a str> {
    among
        .iter()
        .copied()
        .filter(|link| links.take(link).expect("a pattern"))
        .collect()
}

#[test]
fn all_takes_every_link() {
    for link in [LINK, "http://a.test/?q=1#x", ""] {
        assert_eq!(Links::All.take(link), Some(true), "{link}");
    }
}

#[test]
fn a_wildcard_covers_the_whole_address_with_or_without_the_scheme_in_any_case() {
    let links = wildcard("Example.COM/docs/*");
    let inside = [
        "https://example.com/docs/a",
        "http://example.com/docs/a/b?c#d",
        "example.com/docs/",
        "HTTPS://EXAMPLE.com/DOCS/A",
        "  https://example.com/docs/a  ",
    ];
    assert_eq!(taken(&links, &inside), inside);
    let outside = [
        "https://example.com/other",
        "https://www.example.com/docs/a",
        "https://evil.test/?u=example.com/docs/a",
        "ftp://example.com/docs/a",
    ];
    assert!(taken(&links, &outside).is_empty());
    let whole = wildcard("https://example.com/a");
    let found = taken(&whole, &[LINK, "https://example.com/a/b"]);
    assert_eq!(found, [LINK]);
}

#[test]
fn a_wildcard_for_the_subdomains_of_a_site_does_not_cover_a_lookalike_host() {
    let links = wildcard("*.miempresa.com/*");
    let inside = "https://docs.miempresa.com/x";
    let among = [
        inside,
        "https://miempresa.com.evil.test/x",
        "https://docs.miempresa.com.evil.test/x",
        "https://evilmiempresa.com/x",
    ];
    assert_eq!(taken(&links, &among), [inside]);
}

#[test]
fn the_signs_of_a_regex_are_plain_text_in_a_wildcard() {
    let exact = "https://a.test/x+y(1)?z=[2]|3^$";
    let links = wildcard("a.test/x+y(1)?z=[2]|3^$");
    let among = [
        exact,
        "https://aXtest/x+y(1)?z=[2]|3^$",
        "https://a.test/xy",
    ];
    assert_eq!(taken(&links, &among), [exact]);
}

#[test]
fn a_regex_takes_any_part_of_the_address_in_any_case() {
    let links = regex("ticket-[0-9]+");
    let inside = "https://a.test/b/TICKET-12?x";
    let found = taken(&links, &[inside, "https://a.test/b/ticket-?x"]);
    assert_eq!(found, [inside]);
}

#[test]
fn a_pattern_does_not_mind_the_case_of_letters_beyond_ascii() {
    let link = "https://a.test/FACTURACIÓN";
    let missed: Vec<Links> = [regex("facturación"), wildcard("a.test/facturación")]
        .into_iter()
        .filter(|links| links.take(link) != Some(true))
        .collect();
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_pattern_that_is_empty_too_long_broken_or_too_big_to_compile_is_none() {
    let long = "a".repeat(513);
    let rows = [
        wildcard(""),
        wildcard("   "),
        regex(""),
        regex("   "),
        wildcard(&long),
        regex(&long),
        regex("("),
        regex("[a-"),
        regex("(a{1000}){1000}"),
    ];
    for links in rows {
        assert_eq!(links.take(LINK), None, "{links:?}");
    }
    let longest = "a".repeat(512);
    assert_eq!(wildcard(&longest).take(LINK), Some(false));
    assert_eq!(regex(&longest).take(LINK), Some(false));
}

#[test]
fn a_hostile_regex_answers_in_less_than_a_second() {
    let link = "a".repeat(4000) + "!";
    let started = std::time::Instant::now();
    assert_eq!(regex("(a+)+$").take(&link), Some(false));
    let took = started.elapsed();
    assert!(took < std::time::Duration::from_secs(1), "{took:?}");
}

fn custom(id: &str, links: Links) -> Custom {
    Custom {
        id: id.to_owned(),
        name: id.to_owned(),
        on: true,
        program: Program::named("mine.exe", Os::Windows).expect("a program"),
        ui_origins: vec!["app://main".to_owned()],
        links,
    }
}

fn watching(customs: Vec<Custom>) -> Watched {
    let chosen = Chosen {
        on: true,
        customs,
        ..Chosen::default()
    };
    watched_on(Os::Windows, &Catalogue::default(), &chosen, &[])
}

fn caught<'a>(watched: &Watched, among: &[&'a str]) -> Vec<&'a str> {
    let [app] = watched.apps() else {
        return Vec::new();
    };
    among
        .iter()
        .copied()
        .filter(|link| app.catches(PAGE, link).is_some())
        .collect()
}

const DOCS: &str = "https://docs.test/a";
const MAIL: &str = "https://mail.test/b";
const AMONG: [&str; 3] = [DOCS, MAIL, LINK];

#[test]
fn a_custom_app_limited_to_some_links_catches_only_those() {
    let watched = watching(vec![custom("one", wildcard("docs.test/*"))]);
    assert_eq!(caught(&watched, &AMONG), [DOCS]);
}

#[test]
fn two_entries_for_one_app_with_different_patterns_add_up() {
    let watched = watching(vec![
        custom("one", wildcard("docs.test/*")),
        custom("two", regex(r"mail\.test")),
    ]);
    assert_eq!(watched.apps().len(), 1);
    assert_eq!(caught(&watched, &AMONG), [DOCS, MAIL]);
}

#[test]
fn an_entry_with_a_broken_pattern_is_not_watched_and_costs_no_other() {
    let (dir, store) = folder();
    let saved = Chosen {
        on: true,
        customs: vec![
            custom("broken", regex("(")),
            custom("fine", wildcard("docs.test/*")),
        ],
        ..Chosen::default()
    };
    let written = serde_json::to_string(&saved).expect("written");
    std::fs::write(dir.path().join(FILE), written).expect("written");
    let read = store.intercepted();
    assert_eq!(read, saved);
    let watched = watched_on(Os::Windows, &Catalogue::default(), &read, &[]);
    assert_eq!(caught(&watched, &AMONG), [DOCS]);
    assert!(watching(vec![custom("broken", regex("("))]).is_empty());
}

#[test]
fn an_entry_saved_without_links_counts_as_all() {
    let mut said = serde_json::to_value(custom("old", regex("x"))).expect("written");
    said.as_object_mut().expect("a map").remove("links");
    let read: Custom = serde_json::from_value(said).expect("read");
    assert_eq!(read.links, Links::All);
    assert_eq!(caught(&watching(vec![read]), &AMONG), AMONG);
}

#[test]
fn a_program_is_named_as_each_system_names_apps() {
    let named = |said: &str, os| Program::named(said, os).map(|one| (one.os(), one.key()));
    let rows = [
        (r" C:\Apps\Mine.EXE ", Os::Windows, "mine"),
        ("mine", Os::Windows, "mine"),
        (" com.Mine.app ", Os::Macos, "com.Mine.app"),
        ("org.mine.App", Os::Linux, "org.mine.App"),
    ];
    for (said, os, key) in rows {
        assert_eq!(named(said, os), Some((os, key.to_owned())), "{said}");
    }
    for (said, os) in [
        ("", Os::Windows),
        (r"C:\Apps\", Os::Windows),
        ("", Os::Macos),
        ("Mine", Os::Macos),
        ("/Applications/Mine.app", Os::Macos),
        ("", Os::Linux),
        ("/usr/bin/mine", Os::Linux),
    ] {
        assert_eq!(named(said, os), None, "{said} {os:?}");
    }
}

#[test]
fn an_added_app_is_on_and_keeps_each_origin_once() {
    let mut said = draft("  Mine  ", "mine");
    said.ui_origins = [
        "https://B.test/chat?q=1",
        "app://main/index.html",
        "https://b.test:443/other",
        "about:blank",
        "nonsense",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut chosen = Chosen::default();
    chosen.add(&said, &[]).expect("added");
    let made = &chosen.customs[0];
    assert_eq!((made.name.as_str(), made.on), ("Mine", true));
    assert_eq!(made.ui_origins, ["app://main", "https://b.test"]);
    assert_eq!(made.id, "custom:1");
}

fn refusals() -> Vec<(Draft, Refused)> {
    let with = |change: &dyn Fn(&mut Draft)| {
        let mut said = draft("Fresh", "fresh");
        change(&mut said);
        said
    };
    let many: Vec<String> = (0..17).map(|n| format!("https://h{n}.test")).collect();
    vec![
        (with(&|d| d.name = String::new()), Refused::NoName),
        (with(&|d| d.name = "   ".to_owned()), Refused::NoName),
        (with(&|d| d.name = "a".repeat(129)), Refused::NoName),
        (with(&|d| d.name = "a\u{7}b".to_owned()), Refused::NoName),
        (with(&|d| d.name = " tWo ".to_owned()), Refused::NameTaken),
        (with(&|d| d.app = "  ".to_owned()), Refused::NoApp),
        (with(&|d| d.ui_origins.clear()), Refused::NoInterface),
        (
            with(&|d| d.ui_origins = vec!["about:blank".to_owned()]),
            Refused::NoInterface,
        ),
        (with(&|d| d.ui_origins = many.clone()), Refused::NoInterface),
        (with(&|d| d.links = wildcard("  ")), Refused::NoPattern),
        (with(&|d| d.links = regex("")), Refused::NoPattern),
        (with(&|d| d.links = regex("(")), Refused::BadPattern),
        (
            with(&|d| d.links = wildcard(&"a".repeat(513))),
            Refused::BadPattern,
        ),
    ]
}

#[test]
fn a_refused_add_or_change_says_why_and_leaves_everything_as_it_was() {
    let mut chosen = holding(&["One", "Two"]);
    let before = chosen.clone();
    for (said, why) in refusals() {
        assert_eq!(chosen.add(&said, &[]), Err(why), "{said:?}");
        let changed = chosen.change("custom:1", &said, &[]);
        assert_eq!(changed, Err(why), "{said:?}");
        assert_eq!(chosen, before, "{said:?}");
    }
}

#[test]
fn a_known_browser_or_a_barred_app_is_refused() {
    let browsers = [Browser {
        id: "custom-9".to_owned(),
        exe: "/apps/mine.exe".to_owned(),
        ..Default::default()
    }];
    let mut chosen = holding(&["Other"]);
    let before = chosen.clone();
    let mine = draft("Mine", "mine");
    assert_eq!(chosen.add(&mine, &browsers), Err(Refused::Barred));
    let changed = chosen.change("custom:1", &mine, &browsers);
    assert_eq!(changed, Err(Refused::Barred));
    let chrome = draft("Web", "chrome");
    assert_eq!(chosen.add(&chrome, &[]), Err(Refused::Barred));
    assert_eq!(chosen, before);
}

#[test]
fn an_id_nothing_has_is_gone() {
    let mut chosen = holding(&["One"]);
    let before = chosen.clone();
    let said = draft("New", "new");
    let changed = chosen.change("custom:7", &said, &[]);
    assert_eq!(changed, Err(Refused::Gone));
    assert_eq!(chosen.remove("custom:7"), Err(Refused::Gone));
    assert_eq!(chosen.turn_custom("custom:7", false), Err(Refused::Gone));
    assert_eq!(chosen, before);
}

#[test]
fn a_change_keeps_the_id_and_the_switch_and_may_keep_its_own_name() {
    let mut chosen = holding(&["One", "Two"]);
    chosen.turn_custom("custom:2", false).expect("turned");
    let mut said = draft("TWO", "second");
    said.links = wildcard("docs.test/*");
    chosen.change("custom:2", &said, &[]).expect("changed");
    let made = &chosen.customs[1];
    assert_eq!((made.id.as_str(), made.on), ("custom:2", false));
    assert_eq!(made.name, "TWO");
    assert_eq!(made.links, said.links);
    assert_eq!(
        made.program,
        holding(&["Second"]).customs[0].program,
        "the app changed"
    );
    assert_eq!(ids(&chosen), ["custom:1", "custom:2"]);
}

#[test]
fn a_new_id_is_never_one_in_use_after_one_in_the_middle_is_removed() {
    let mut chosen = holding(&["One", "Two", "Three"]);
    chosen.remove("custom:2").expect("removed");
    assert_eq!(ids(&chosen), ["custom:1", "custom:3"]);
    for name in ["Four", "Five"] {
        chosen.add(&draft(name, "more"), &[]).expect("added");
    }
    assert_eq!(
        ids(&chosen),
        ["custom:1", "custom:3", "custom:2", "custom:4"]
    );
}

#[test]
fn no_more_than_fifty_apps_can_be_added() {
    let mut chosen = Chosen::default();
    for n in 0..50 {
        let said = draft(&format!("App {n}"), "mine");
        chosen.add(&said, &[]).expect("added");
    }
    let before = chosen.clone();
    let one_more = draft("One more", "mine");
    assert_eq!(chosen.add(&one_more, &[]), Err(Refused::TooMany));
    assert_eq!(chosen, before);
    let changed = chosen.change("custom:50", &one_more, &[]);
    assert_eq!(changed, Ok(()));
}

fn listed(stays: &[&str]) -> Listed {
    Listed {
        id: "claude".to_owned(),
        name: "Claude".to_owned(),
        reach: Reach {
            program: Program::named("claude.exe", Os::Windows).expect("a program"),
            click: Click {
                link: LinkKind::AccessibleLinkValue,
                ui_origins: vec!["https://claude.ai".to_owned()],
                stays_in_app: stays.iter().map(|one| (*one).to_owned()).collect(),
            },
        },
    }
}

#[test]
fn turning_a_paused_app_on_accepts_what_it_asks_for_now() {
    let (before, now) = (listed(&["docs.test"]), listed(&[]));
    let mut chosen = Chosen::default();
    chosen.turn(&before, true);
    assert_eq!(chosen.standing(&now), Standing::Paused);
    chosen.turn(&now, true);
    assert_eq!(chosen.standing(&now), Standing::On);
    assert_eq!(chosen.apps.get("claude"), Some(&now.reach));
    chosen.turn(&now, false);
    assert_eq!(chosen.standing(&now), Standing::Off);
    assert!(chosen.apps.is_empty());
}

fn folder() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().expect("a folder");
    let store = Store::at(dir.path());
    (dir, store)
}

fn switching_on(store: &Store) {
    let written = store.edit_intercepted(|chosen| {
        chosen.on = true;
        true
    });
    assert!(written.expect("saved"));
}

#[test]
fn what_an_edit_saves_is_read_back_and_a_sound_file_gets_no_copy() {
    let (dir, store) = folder();
    let mut wanted = holding(&["One", "Two"]);
    wanted.turn(&listed(&[]), true);
    let written = store.edit_intercepted(|chosen| {
        *chosen = wanted.clone();
        true
    });
    assert!(written.expect("saved"));
    assert_eq!(store.intercepted(), wanted);
    switching_on(&store);
    assert!(store.intercepted().on);
    assert!(!dir.path().join(UNREAD).exists());
}

#[test]
fn an_edit_that_answers_no_writes_nothing() {
    let (dir, store) = folder();
    let refuse = |chosen: &mut Chosen| {
        chosen.on = true;
        false
    };
    assert!(!store.edit_intercepted(refuse).expect("read"));
    assert!(!dir.path().join(FILE).exists());
    std::fs::write(dir.path().join(FILE), b"{ broken").expect("written");
    assert!(!store.edit_intercepted(refuse).expect("read"));
    let kept = std::fs::read(dir.path().join(FILE)).expect("read");
    assert_eq!(kept, b"{ broken");
    assert!(!dir.path().join(UNREAD).exists());
}

fn lost_without_a_copy(rows: &[&[u8]]) -> Vec<String> {
    rows.iter()
        .filter(|bytes| {
            let (dir, store) = folder();
            std::fs::write(dir.path().join(FILE), bytes).expect("written");
            switching_on(&store);
            std::fs::read(dir.path().join(UNREAD)).ok().as_deref() != Some(**bytes)
        })
        .map(|bytes| String::from_utf8_lossy(&bytes[..bytes.len().min(80)]).into_owned())
        .collect()
}

#[test]
fn saving_over_a_file_that_was_not_read_whole_keeps_an_identical_copy() {
    let entry = json!({ "schema_version": 1, "customs": [{ "id": "custom:1" }] }).to_string();
    let lost = lost_without_a_copy(&[
        b"{ broken",
        entry.as_bytes(),
        br#"{"schema_version":1,"apps":{"claude":5}}"#,
        br#"{"schema_version":2,"on":true}"#,
        &[0xff, 0xfe, 0x00],
    ]);
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn saving_over_a_file_with_a_field_of_the_wrong_shape_keeps_an_identical_copy() {
    let lost = lost_without_a_copy(&[
        br#"{"schema_version":1,"on":"yes"}"#,
        br#"{"schema_version":1,"apps":[]}"#,
        br#"{"schema_version":1,"customs":{"mine":{}}}"#,
    ]);
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn saving_over_a_file_too_large_to_be_read_keeps_an_identical_copy() {
    let mut large = br#"{"schema_version":1,"on":true}"#.to_vec();
    large.resize(large.len() + 1024 * 1024, b' ');
    let lost = lost_without_a_copy(&[&large]);
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_and_nothing_is_touched() {
    let (dir, store) = folder();
    std::fs::create_dir(dir.path().join(FILE)).expect("a folder in its place");
    let mut asked = false;
    let written = store.edit_intercepted(|_| {
        asked = true;
        true
    });
    assert!(
        matches!(written, Err(crate::StoreError::Read { .. })),
        "{written:?}"
    );
    assert!(!asked);
    assert!(dir.path().join(FILE).is_dir());
    assert!(!dir.path().join(UNREAD).exists());
}

#[test]
fn eight_threads_adding_an_app_each_leave_all_eight() {
    let (dir, store) = folder();
    std::thread::scope(|scope| {
        for n in 0..8 {
            let path = dir.path();
            scope.spawn(move || {
                let said = draft(&format!("App {n}"), &format!("app{n}"));
                let written = Store::at(path).edit_intercepted(|chosen| {
                    chosen.add(&said, &[]).expect("added");
                    true
                });
                assert!(written.expect("saved"));
            });
        }
    });
    let chosen = store.intercepted();
    let mut names: Vec<&str> = chosen.customs.iter().map(|one| one.name.as_str()).collect();
    names.sort_unstable();
    let expected: Vec<String> = (0..8).map(|n| format!("App {n}")).collect();
    assert_eq!(names, expected);
}

#[test]
fn forgetting_removes_the_file_and_its_copy_and_minds_neither_missing() {
    let (dir, store) = folder();
    store.forget_intercepted().expect("nothing to forget");
    std::fs::write(dir.path().join(FILE), b"{ broken").expect("written");
    switching_on(&store);
    assert!(dir.path().join(UNREAD).exists());
    store.forget_intercepted().expect("forgotten");
    assert!(!dir.path().join(FILE).exists());
    assert!(!dir.path().join(UNREAD).exists());
    assert_eq!(store.intercepted(), Chosen::default());
}

#[test]
fn a_pattern_is_tried_on_the_address_as_a_person_reads_it() {
    let sent = "https://a.test/FACTURACI%C3%93N%202?x=1";
    for links in [
        Links::Regex("FACTURACIÓN 2".to_owned()),
        Links::Regex(r"facturaci\S+n\s\d".to_owned()),
        Links::Regex("%C3%93".to_owned()),
        Links::Wildcard("a.test/facturación*".to_owned()),
    ] {
        assert_eq!(links.take(sent), Some(true), "{links:?}");
    }
}

#[test]
fn a_wrapped_link_is_tried_as_the_one_a_click_would_open() {
    let docs = Links::Wildcard("docs.example.com/*".to_owned());
    let wrapped = "https://nam01.safelinks.protection.outlook.com/?url=https%3A%2F%2Fdocs.example.com%2Fa&data=x";
    assert_eq!(docs.take(wrapped), Some(true));
    let wrapper = Links::Regex("safelinks".to_owned());
    assert_eq!(wrapper.take(wrapped), Some(false));
    assert_eq!(docs.take("docs.example.com/a"), Some(true));
}

#[test]
fn a_link_too_long_to_try_stays_unless_every_link_is_taken() {
    let long = |size: usize| format!("https://a.test/?q={}", "a".repeat(size));
    let some = Links::Regex("a.test".to_owned());
    assert_eq!(some.take(&long(8_000)), Some(true));
    assert_eq!(some.take(&long(9_000)), Some(false));
    assert_eq!(Links::All.take(&long(9_000)), Some(true));
}

#[test]
fn a_heavy_pattern_on_the_longest_link_still_answers() {
    let heavy = Links::Regex("(a{0,30}){0,30}!".to_owned());
    let started = std::time::Instant::now();
    if let Some(taken) = heavy.take(&format!("https://a.test/{}", "a".repeat(8_000))) {
        assert!(!taken);
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
