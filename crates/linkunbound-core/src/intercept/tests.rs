#[cfg(test)]
use super::{catalogue::SHIPPED, watched::watched_on, *};
#[cfg(test)]
use crate::{Browser, Store};
#[cfg(test)]
use serde_json::{Value, json};

const FAMILY: &str = "Claude_pzs8sxrjxfjjc";
const CLASS: &str = "Chrome_WidgetWin_1";
const SYSTEMS: [Os; 3] = [Os::Windows, Os::Macos, Os::Linux];

fn windows(exe: &str, family: Option<&str>, class: Option<&str>) -> Program {
    Program::Windows(WindowsApp {
        exe: exe.to_owned(),
        package_family: family.map(str::to_owned),
        window_class: class.map(str::to_owned),
    })
}

fn plain(exe: &str) -> Program {
    windows(exe, None, None)
}

fn mac(id: &str) -> Program {
    Program::Macos(MacApp {
        bundle_id: id.to_owned(),
    })
}

fn linux(entry: &str) -> Program {
    Program::Linux(LinuxApp {
        desktop_entry: entry.to_owned(),
    })
}

fn reaching(program: Program) -> Reach {
    Reach {
        program,
        click: Click {
            link: LinkKind::AccessibleLinkValue,
            ui_origins: vec!["https://claude.ai".to_owned()],
            stays_in_app: vec!["docs.claude.test".to_owned()],
        },
    }
}

fn claude() -> Reach {
    reaching(windows("claude.exe", Some(FAMILY), Some(CLASS)))
}

fn entry(id: &str) -> Value {
    let claude = claude();
    json!({ "id": id, "name": "Claude", "match": claude.program, "click": claude.click })
}

fn file(entries: &[Value]) -> String {
    json!({ "schema": 1, "interceptors": entries }).to_string()
}

fn catalogue(apps: &[(&str, &Reach)]) -> Catalogue {
    let entries: Vec<Value> = apps
        .iter()
        .map(|(id, reach)| {
            json!({ "id": id, "name": "Claude", "match": reach.program, "click": reach.click })
        })
        .collect();
    Catalogue::read(&file(&entries), Os::Windows).expect("a catalogue")
}

fn accepting(apps: &[(&str, &Reach)]) -> Chosen {
    Chosen {
        on: true,
        apps: apps
            .iter()
            .map(|(id, reach)| ((*id).to_owned(), (*reach).clone()))
            .collect(),
        ..Chosen::default()
    }
}

fn custom(name: &str, program: Program, origins: &[&str]) -> Custom {
    Custom {
        id: format!("custom:{name}"),
        name: name.to_owned(),
        on: true,
        program,
        ui_origins: origins.iter().map(|one| (*one).to_owned()).collect(),
        links: Links::All,
    }
}

fn mine(name: &str, program: Program) -> Custom {
    custom(name, program, &["app://main"])
}

fn adding(customs: Vec<Custom>) -> Chosen {
    Chosen {
        on: true,
        customs,
        ..Chosen::default()
    }
}

fn seen(os: Os, catalogue: &Catalogue, chosen: &Chosen) -> Watched {
    watched_on(os, catalogue, chosen, &[])
}

fn names(watched: &Watched) -> Vec<String> {
    watched
        .apps()
        .iter()
        .map(|app| app.origin().label)
        .collect()
}

fn only(reach: &Reach) -> Watched {
    let apps = [("claude", reach)];
    let watched = seen(Os::Windows, &catalogue(&apps), &accepting(&apps));
    assert_eq!(watched.apps().len(), 1);
    watched
}

fn running<'a>(program: &'a str, family: Option<&'a str>, class: &'a str) -> Running<'a> {
    Running::Windows {
        program,
        package_family: family,
        window_class: class,
    }
}

#[test]
fn the_shipped_catalogue_lists_claude_desktop_on_windows_and_macos_and_nothing_on_linux() {
    let expected: [&[&str]; 3] = [&["claude-desktop"], &["claude-desktop"], &[]];
    for (os, expected) in SYSTEMS.into_iter().zip(expected) {
        let read = Catalogue::read(SHIPPED, os).expect("a catalogue");
        let ids: Vec<&str> = read.apps().iter().map(|app| app.id.as_str()).collect();
        assert_eq!(ids, expected, "{os:?}");
        for app in read.apps() {
            assert_eq!(read.named(&app.id), Some(app));
            assert_eq!(app.reach.program.os(), os);
            assert!(!barred::by_name(&app.reach.program), "{}", app.id);
        }
        if Os::here() == Some(os) {
            assert_eq!(&read, bundled());
        }
    }
}

fn three_systems() -> Value {
    let mut app = entry("claude");
    app["match"]["macos"] = json!({ "bundle_id": "com.anthropic.claude-desktop" });
    app["match"]["linux"] = json!({ "desktop_entry": "org.claude_app.desktop" });
    app
}

#[test]
fn an_entry_gives_each_system_its_own_program() {
    for os in SYSTEMS {
        let read = Catalogue::read(&file(&[three_systems()]), os).expect("a catalogue");
        assert_eq!(read.apps().len(), 1, "{os:?}");
        assert_eq!(read.apps()[0].reach.program.os(), os);
    }
    let read = Catalogue::read(&file(&[entry("claude")]), Os::Linux).expect("a catalogue");
    assert!(read.apps().is_empty());
}

fn changed(path: &str, value: Value) -> String {
    let mut app = three_systems();
    let (parent, key) = path.rsplit_once('/').expect("a path");
    app.pointer_mut(parent).expect("a parent")[key] = value;
    file(&[app])
}

#[test]
fn a_catalogue_that_cannot_be_parsed_is_malformed() {
    let mut top = json!({ "schema": 1, "interceptors": [] });
    top["setting"] = json!(true);
    let mut rows = vec!["{ not json".to_owned(), String::new(), top.to_string()];
    for path in [
        "/setting",
        "/match/setting",
        "/match/windows/setting",
        "/match/macos/setting",
        "/match/linux/setting",
        "/click/setting",
        "/click/window_class",
        "/click/link",
    ] {
        rows.push(changed(path, json!("screen-scraping")));
    }
    for raw in rows {
        let read = Catalogue::read(&raw, Os::Windows);
        assert!(
            matches!(read, Err(CatalogueError::Malformed(_))),
            "{raw}: {read:?}"
        );
    }
}

#[test]
fn a_catalogue_of_another_schema_is_not_read() {
    for schema in [0, 2] {
        let raw = json!({ "schema": schema, "interceptors": [] }).to_string();
        let read = Catalogue::read(&raw, Os::Windows);
        assert!(
            matches!(read, Err(CatalogueError::OtherSchema(got)) if got == schema),
            "{read:?}"
        );
    }
}

#[test]
fn a_catalogue_with_too_many_apps_or_bytes_is_too_big() {
    let entries: Vec<Value> = (0..65).map(|n| entry(&format!("app-{n}"))).collect();
    assert!(Catalogue::read(&file(&entries[..64]), Os::Windows).is_ok());
    let crowded = file(&entries);
    assert!(crowded.len() < 64 * 1024);
    let padded = file(&entries[..1]) + &" ".repeat(64 * 1024);
    for raw in [crowded, padded] {
        let read = Catalogue::read(&raw, Os::Windows);
        assert!(matches!(read, Err(CatalogueError::TooBig)), "{read:?}");
    }
}

#[test]
fn an_entry_that_breaks_a_rule_refuses_the_catalogue_on_every_system() {
    let long = "a".repeat(129);
    let many: Vec<String> = (0..17).map(|n| format!("h{n}.test")).collect();
    let many_origins: Vec<String> = many.iter().map(|host| format!("https://{host}")).collect();
    let texts: [(&str, &[&str]); 9] = [
        ("/id", &["custom:claude", "Claude", "", &long]),
        ("/name", &["  ", "Clau\u{7}de", &long]),
        (
            "/match/windows/exe",
            &[
                r"C:\apps\claude.exe",
                "apps/claude.exe",
                "claude",
                ".exe",
                "clau\nde.exe",
                "chrome.exe",
                "MSTSC.exe",
                "1password.exe",
                "linkunbound-shell.exe",
            ],
        ),
        (
            "/match/windows/package_family",
            &["Claude", "Claude_", "_pzs8", "a_b_c", "a b_c", "a_b\nc"],
        ),
        (
            "/match/windows/window_class",
            &["", "Chrome\tWidget", &long],
        ),
        (
            "/match/macos/bundle_id",
            &[
                "Notion",
                "com.apple.Safari",
                "",
                "com.a b",
                "com/notion.id",
                r"com\notion.id",
            ],
        ),
        (
            "/match/linux/desktop_entry",
            &["google-chrome", "", "a b", "apps/notion", r"apps\notion"],
        ),
        (
            "/click/ui_origins",
            &[
                "https://claude.ai/chat",
                "https://claude.ai/",
                "about:blank",
                "claude.ai",
                "https://CLAUDE.ai",
            ],
        ),
        (
            "/click/stays_in_app",
            &[
                "",
                "claude.ai/x",
                "https://claude.ai",
                "Claude.ai",
                "claude.ai.",
                "claude.ai:443",
                "a b",
            ],
        ),
    ];
    let mut rows: Vec<(&str, Value)> = vec![
        ("/match", json!({})),
        ("/click/ui_origins", json!([])),
        ("/click/ui_origins", json!(many_origins)),
        ("/click/stays_in_app", json!(many)),
    ];
    for (path, values) in texts {
        let listed = path.starts_with("/click");
        for one in values {
            rows.push((path, if listed { json!([one]) } else { json!(one) }));
        }
    }
    let mut accepted = Vec::new();
    for (path, value) in rows {
        let raw = changed(path, value.clone());
        for os in SYSTEMS {
            let read = Catalogue::read(&raw, os);
            if !matches!(read, Err(CatalogueError::Refused { .. })) {
                accepted.push(format!("{os:?} {path} = {value}: {read:?}"));
            }
        }
    }
    assert!(accepted.is_empty(), "{accepted:#?}");
}

#[test]
fn an_id_listed_twice_refuses_the_catalogue() {
    let twice = entry("claude");
    let read = Catalogue::read(&file(&[twice.clone(), twice]), Os::Linux);
    assert!(
        matches!(&read, Err(CatalogueError::Refused { id, .. }) if id == "claude"),
        "{read:?}"
    );
}

fn saved(bytes: &[u8]) -> Chosen {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::write(dir.path().join(FILE), bytes).expect("written");
    Store::at(dir.path()).intercepted()
}

#[test]
fn out_of_the_box_everything_is_off_and_nothing_is_watched() {
    let dir = tempfile::tempdir().expect("a folder");
    let chosen = Store::at(dir.path()).intercepted();
    assert_eq!(chosen, Chosen::default());
    assert!(!chosen.on && chosen.apps.is_empty() && chosen.customs.is_empty());
    for os in SYSTEMS {
        let shipped = Catalogue::read(SHIPPED, os).expect("a catalogue");
        assert!(seen(os, &shipped, &chosen).is_empty());
        for app in shipped.apps() {
            assert_eq!(chosen.standing(app), Standing::Off);
        }
    }
    assert!(watched(bundled(), &chosen, &[]).is_empty());
}

#[test]
fn a_file_that_cannot_be_trusted_reads_as_everything_off() {
    let good = br#"{"schema_version":1,"on":true}"#;
    assert!(saved(good).on);
    let rows: [Vec<u8>; 6] = [
        b"{ broken".to_vec(),
        Vec::new(),
        vec![0xff, 0xfe, 0x00],
        br#"{"on":true}"#.to_vec(),
        br#"{"schema_version":2,"on":true}"#.to_vec(),
        [good.as_slice(), &vec![b' '; 1024 * 1024]].concat(),
    ];
    for bytes in rows {
        assert_eq!(saved(&bytes), Chosen::default(), "{} bytes", bytes.len());
    }
}

#[test]
fn what_was_chosen_is_read_back_with_or_without_a_byte_order_mark() {
    let mut chosen = accepting(&[("claude-desktop", &claude())]);
    chosen.customs = vec![
        mine("Win", plain("mine.exe")),
        mine("Mac", mac("com.mine.app")),
        mine("Linux", linux("mine")),
    ];
    let written = serde_json::to_string(&chosen).expect("written");
    assert_eq!(saved(written.as_bytes()), chosen);
    assert_eq!(saved(format!("\u{feff}{written}").as_bytes()), chosen);
}

#[test]
fn one_broken_entry_costs_only_itself() {
    let good = mine("Mine", plain("mine.exe"));
    let raw = json!({
        "schema_version": 1,
        "on": true,
        "apps": { "broken": 5, "half": { "program": {} }, "claude": claude() },
        "customs": [5, { "id": "custom:2" }, good],
    });
    let chosen = saved(raw.to_string().as_bytes());
    assert!(chosen.on);
    assert_eq!(chosen.apps, accepting(&[("claude", &claude())]).apps);
    assert_eq!(chosen.customs, [good]);
}

fn standing_and_watched(accepted: &Reach, now: &Reach) -> (Standing, bool) {
    let listed = catalogue(&[("claude", now)]);
    let chosen = accepting(&[("claude", accepted)]);
    let watched = !seen(Os::Windows, &listed, &chosen).is_empty();
    (chosen.standing(&listed.apps()[0]), watched)
}

#[test]
fn an_app_new_to_the_catalogue_arrives_off() {
    let newcomer = reaching(plain("newcomer.exe"));
    let listed = catalogue(&[("claude", &claude()), ("newcomer", &newcomer)]);
    let chosen = accepting(&[("claude", &claude())]);
    assert_eq!(chosen.standing(&listed.apps()[1]), Standing::Off);
    let watched = seen(Os::Windows, &listed, &chosen);
    assert_eq!(watched.apps().len(), 1);
    assert_eq!(watched.apps()[0].origin().key, "claude");
}

#[test]
fn asking_for_more_pauses_and_asking_for_less_stays_on() {
    let mut base = claude();
    base.click.ui_origins.push("app://main".to_owned());
    assert_eq!(standing_and_watched(&base, &base), (Standing::On, true));
    let wider: [fn(&mut Reach); 4] = [
        |r| {
            r.click
                .ui_origins
                .push("https://docs.claude.test".to_owned())
        },
        |r| r.click.stays_in_app.clear(),
        |r| r.program = windows("claude.exe", None, Some(CLASS)),
        |r| r.program = windows("claude.exe", Some(FAMILY), None),
    ];
    for (row, widen) in wider.iter().enumerate() {
        let mut more = base.clone();
        widen(&mut more);
        let asked_more = standing_and_watched(&base, &more);
        assert_eq!(asked_more, (Standing::Paused, false), "row {row}");
        let asked_less = standing_and_watched(&more, &base);
        assert_eq!(asked_less, (Standing::On, true), "row {row}");
    }
}

#[test]
fn an_interface_that_goes_away_waits_for_another_yes_unless_its_links_still_stay() {
    let mut before = claude();
    before.click.ui_origins.push("https://more.test".to_owned());
    let mut kept = claude();
    kept.click.stays_in_app.push("more.test".to_owned());
    assert_eq!(
        standing_and_watched(&before, &claude()),
        (Standing::Paused, false)
    );
    assert_eq!(standing_and_watched(&before, &kept), (Standing::On, true));
}

#[test]
fn two_custom_entries_for_one_app_both_count() {
    let chosen = adding(vec![
        custom("One", plain("mine.exe"), &["app://one"]),
        custom("Two", plain("mine.exe"), &["app://two"]),
    ]);
    let watched = seen(Os::Windows, &catalogue(&[]), &chosen);
    let app = watched
        .app_for(&running("mine.exe", None, ""))
        .expect("watched");
    for page in ["app://one/x", "app://two/x"] {
        assert!(
            app.catches(page, "https://example.com/").is_some(),
            "{page}"
        );
    }
    assert_eq!(app.catches("app://three/x", "https://example.com/"), None);
}

#[test]
fn another_program_family_or_window_waits_for_another_yes() {
    for program in [
        windows("other.exe", Some(FAMILY), Some(CLASS)),
        windows("claude.exe", Some("Other_abc"), Some(CLASS)),
        windows("claude.exe", Some(FAMILY), Some("Other")),
    ] {
        let now = reaching(program);
        let found = standing_and_watched(&claude(), &now);
        assert_eq!(found, (Standing::Paused, false), "{now:?}");
    }
}

#[test]
fn an_app_gone_from_the_catalogue_is_no_longer_watched() {
    let chosen = accepting(&[("claude", &claude())]);
    let before = catalogue(&[("claude", &claude())]);
    assert!(!seen(Os::Windows, &before, &chosen).is_empty());
    assert!(seen(Os::Windows, &catalogue(&[]), &chosen).is_empty());
}

#[test]
fn the_main_switch_turns_everything_off() {
    let listed = catalogue(&[("claude", &claude())]);
    let mut chosen = accepting(&[("claude", &claude())]);
    chosen.customs = vec![mine("Mine", plain("mine.exe"))];
    let watched = seen(Os::Windows, &listed, &chosen);
    assert_eq!(names(&watched), ["Mine", "Claude"]);
    chosen.on = false;
    assert!(seen(Os::Windows, &listed, &chosen).is_empty());
}

#[test]
fn a_custom_app_is_watched_only_when_on_known_and_of_this_system() {
    fn shareable<T: Clone + Send + Sync>() {}
    shareable::<Watched>();
    let mut off = mine("Off", plain("off.exe"));
    off.on = false;
    let chosen = adding(vec![
        off,
        custom("Blind", plain("blind.exe"), &[]),
        mine("Win", plain("win.exe")),
        mine("Mac", mac("com.mine.app")),
        mine("Linux", linux("mine")),
    ]);
    for (os, name) in SYSTEMS.into_iter().zip(["Win", "Mac", "Linux"]) {
        assert_eq!(names(&seen(os, &catalogue(&[]), &chosen)), [name], "{os:?}");
    }
}

#[test]
fn a_custom_app_wins_over_the_listed_one_it_stands_for() {
    let listed = catalogue(&[("claude", &claude())]);
    let mut chosen = accepting(&[("claude", &claude())]);
    chosen.customs = vec![mine("Mine", plain("Claude.exe"))];
    assert_eq!(names(&seen(Os::Windows, &listed, &chosen)), ["Mine"]);
}

#[test]
fn barred_apps_and_known_browsers_are_never_watched_whatever_the_file_says() {
    let browsers = [Browser {
        id: "custom-9".to_owned(),
        name: "Odd".to_owned(),
        exe: r"C:\Apps\OddBrowser.exe".to_owned(),
        ..Default::default()
    }];
    let nothing = catalogue(&[]);
    let watched = |exe: &str| {
        let chosen = adding(vec![mine("Mine", plain(exe))]);
        watched_on(Os::Windows, &nothing, &chosen, &browsers)
    };
    assert!(!watched("mine.exe").is_empty());
    for exe in [
        "chrome.exe",
        "MSTSC.exe",
        "1Password.exe",
        "linkunbound-shell.exe",
        "oddbrowser.exe",
    ] {
        assert!(watched(exe).is_empty(), "{exe}");
    }
    let odd = reaching(plain("oddbrowser.exe"));
    let apps = [("odd", &odd)];
    let (listed, chosen) = (catalogue(&apps), accepting(&apps));
    assert!(!seen(Os::Windows, &listed, &chosen).is_empty());
    assert!(watched_on(Os::Windows, &listed, &chosen, &browsers).is_empty());
}

#[test]
fn browsers_and_password_keepers_are_never_watched_on_mac_or_linux() {
    let rows = [
        (Os::Macos, mac("com.google.Chrome")),
        (Os::Macos, mac("com.apple.Safari")),
        (Os::Macos, mac("com.operasoftware.OperaGX")),
        (Os::Macos, mac("org.mozilla.firefoxdeveloperedition")),
        (Os::Macos, mac("com.1password.1password")),
        (Os::Macos, mac("me.proton.pass.electron")),
        (Os::Macos, mac("com.keepersecurity.passwordmanager")),
        (Os::Macos, mac("com.nordsec.nordpass")),
        (Os::Macos, mac("in.sinew.Enpass-Desktop")),
        (Os::Macos, mac("com.lastpass.lastpassmacdesktop")),
        (Os::Macos, mac("com.apple.Passwords")),
        (Os::Macos, mac("com.microsoft.rdc.macos")),
        (Os::Macos, mac("tv.parsec.www")),
        (Os::Macos, mac("com.callpod.keepermac.lite")),
        (Os::Macos, mac("com.hicknhacksoftware.MacPass")),
        (Os::Macos, mac("com.markmcguill.strongbox")),
        (Os::Macos, mac("com.keepassium.ios")),
        (Os::Macos, mac("com.apple.RemoteDesktop")),
        (Os::Macos, mac("com.p5sys.jump.mac.viewer")),
        (Os::Macos, mac("com.parallels.desktop.console")),
        (Os::Macos, mac("com.citrix.receiver.nomas")),
        (Os::Linux, linux("google-chrome")),
        (Os::Linux, linux("org.mozilla.firefox")),
        (Os::Linux, linux("org.keepassxc.KeePassXC")),
    ];
    let watched: Vec<String> = rows
        .into_iter()
        .filter(|(os, program)| {
            let chosen = adding(vec![mine("x", program.clone())]);
            !seen(*os, &catalogue(&[]), &chosen).is_empty()
        })
        .map(|(_, program)| program.key())
        .collect();
    assert!(watched.is_empty(), "{watched:?}");
}

#[test]
fn a_browser_this_machine_has_is_never_watched_on_mac_or_linux_either() {
    let known = |id: &str, exe: &str| Browser {
        id: id.to_owned(),
        exe: exe.to_owned(),
        ..Default::default()
    };
    let rows = [
        (
            Os::Macos,
            mac("com.odd.Orbit"),
            known("orbit", "/Applications/Orbit.app"),
        ),
        (
            Os::Linux,
            linux("org.odd.Orbit"),
            known("x", "/usr/bin/orbit"),
        ),
        (
            Os::Linux,
            linux("odd-web"),
            known("odd-web", "/usr/lib/odd/run"),
        ),
    ];
    for (os, program, browser) in rows {
        let chosen = adding(vec![mine("x", program)]);
        let nothing = catalogue(&[]);
        assert!(!seen(os, &nothing, &chosen).is_empty(), "{browser:?}");
        let watched = watched_on(os, &nothing, &chosen, std::slice::from_ref(&browser));
        assert!(watched.is_empty(), "{browser:?}");
    }
}

#[test]
fn a_window_is_the_app_by_its_program_and_the_family_and_class_it_asks_for() {
    let strict = only(&claude());
    let loose = only(&reaching(plain("claude.exe")));
    let path = r"C:\Program Files\WindowsApps\Claude_1\app\Claude.exe";
    let shouted = r"C:\APPS\CLAUDE.EXE";
    let family = FAMILY.to_lowercase();
    let helper = r"C:\claude-helper.exe";
    let folder = r"C:\claude.exe\other.exe";
    let rows = [
        (running(path, Some(FAMILY), CLASS), true, true),
        (running(shouted, Some(&family), CLASS), true, true),
        (running(path, None, CLASS), false, true),
        (running(path, Some("Claude_other"), CLASS), false, true),
        (running(path, Some(FAMILY), "Other"), false, true),
        (running(path, Some(FAMILY), ""), false, true),
        (running(helper, Some(FAMILY), CLASS), false, false),
        (running(folder, Some(FAMILY), CLASS), false, false),
    ];
    for (window, with, without) in rows {
        assert_eq!(strict.app_for(&window).is_some(), with, "{window:?}");
        assert_eq!(loose.app_for(&window).is_some(), without, "{window:?}");
    }
}

#[test]
fn a_window_of_one_system_never_matches_a_program_of_another() {
    let programs = [plain("claude.exe"), mac("com.x.claude"), linux("claude")];
    let windows_of = [
        running("claude.exe", None, ""),
        Running::Macos {
            bundle_id: "com.x.claude",
        },
        Running::Linux {
            desktop_entry: "claude",
        },
    ];
    for (mine_at, (os, program)) in SYSTEMS.into_iter().zip(programs).enumerate() {
        let chosen = adding(vec![mine("x", program)]);
        let watched = seen(os, &catalogue(&[]), &chosen);
        for (at, window) in windows_of.iter().enumerate() {
            let found = watched.app_for(window).is_some();
            assert_eq!(found, mine_at == at, "{os:?} {window:?}");
        }
    }
}

#[test]
fn the_rules_know_an_app_by_the_key_its_system_gives_it() {
    for (os, program, key) in [
        (Os::Windows, plain("Claude.exe"), "claude"),
        (Os::Macos, mac("com.Mine.App"), "com.Mine.App"),
        (Os::Linux, linux("org.mine.App"), "org.mine.App"),
    ] {
        let chosen = adding(vec![mine("Name", program)]);
        let origin = seen(os, &catalogue(&[]), &chosen).apps()[0].origin();
        assert_eq!((origin.key.as_str(), origin.label.as_str()), (key, "Name"));
    }
}

#[test]
fn a_web_link_clicked_in_the_interface_is_caught_unless_it_stays_in_the_app() {
    let watched = only(&claude());
    let app = &watched.apps()[0];
    let page = "https://claude.ai/chat/1";
    for link in [
        "https://example.com/a?b#c",
        "http://example.com/",
        "https://claude.ai.evil.test/",
        "https://claude.ai@evil.test/",
    ] {
        assert_eq!(app.catches(page, link).as_deref(), Some(link));
    }
    let kept: Vec<&str> = [
        "http://localhost:3000/",
        "http://LOCALHOST./",
        "http://x.localhost/",
        "http://127.0.0.1:8080/",
        "http://127.8.8.8/",
        "http://[::1]/",
        "http://[::ffff:127.0.0.1]/",
        "http://0.0.0.0:5000/",
        "https://claude.ai/new",
        "http://claude.ai/new",
        "https://CLAUDE.AI/new",
        "https://claude.ai./new",
        "https://docs.claude.test/x",
        "mailto:ana@example.com",
        "javascript:alert(1)",
        "file:///C:/x/a.pdf",
        "microsoft-edge:https://example.com",
        "/relative",
        "not a link",
        "",
    ]
    .into_iter()
    .filter(|link| app.catches(page, link).is_some())
    .collect();
    assert!(kept.is_empty(), "{kept:?}");
}

#[test]
fn a_wrapped_link_is_caught_unwrapped_unless_it_leads_back_to_the_app() {
    let watched = only(&claude());
    let app = &watched.apps()[0];
    let page = "https://claude.ai/chat";
    let caught = |inner: &str| {
        let wrapper = "https://nam01.safelinks.protection.outlook.com/";
        app.catches(page, &format!("{wrapper}?url={inner}&data=x"))
    };
    let out = caught("https%3A%2F%2Fexample.com%2Fa");
    assert_eq!(out.as_deref(), Some("https://example.com/a"));
    for inner in [
        "https%3A%2F%2Fclaude.ai%2Fnew",
        "http%3A%2F%2Flocalhost%3A3000%2F",
    ] {
        assert_eq!(caught(inner), None, "{inner}");
    }
}

#[test]
fn a_link_in_a_page_that_is_not_the_interface_is_left_alone() {
    let watched = only(&claude());
    let app = &watched.apps()[0];
    let link = "https://example.com/";
    assert!(app.catches("https://CLAUDE.AI/chat", link).is_some());
    for page in [
        "http://localhost:3000",
        "https://claude.ai.evil.test",
        "https://claude.ai@evil.test",
        "https://claude.ai./chat",
        "https://claude.ai:8443",
        "http://claude.ai",
        "about:blank",
        "",
    ] {
        assert_eq!(app.catches(page, link), None, "{page}");
    }
}

#[test]
fn a_custom_app_keeps_links_to_its_own_site_and_to_this_machine() {
    let own = custom("x", plain("mine.exe"), &["https://intranet.test:8443"]);
    let watched = seen(Os::Windows, &catalogue(&[]), &adding(vec![own]));
    let app = &watched.apps()[0];
    let page = "https://intranet.test:8443/home";
    assert!(app.catches(page, "https://example.com/").is_some());
    for link in [
        "https://intranet.test/other",
        "http://intranet.test/",
        "http://localhost/",
        "http://127.0.0.1/",
        "http://[::1]:9/",
    ] {
        assert_eq!(app.catches(page, link), None, "{link}");
    }
}

#[test]
fn the_interface_of_a_page_is_where_it_is_served_from() {
    let rows = [
        (
            "https://CLAUDE.ai:8443/a?c#d",
            Some("https://claude.ai:8443"),
        ),
        ("https://claude.ai:443/a", Some("https://claude.ai")),
        ("app://main/x", Some("app://main")),
        (
            "vscode-file://vscode-app/c:/x",
            Some("vscode-file://vscode-app"),
        ),
        ("file:///C:/x/index.html", Some("file://")),
        ("about:blank", None),
        ("data:text/html,<a>", None),
        ("blob:https://claude.ai/1234", None),
        ("javascript:void(0)", None),
        ("view-source:https://claude.ai", None),
        ("not a page", None),
        ("", None),
    ];
    for (page, from) in rows {
        assert_eq!(interface_of(page).as_deref(), from, "{page}");
    }
}
