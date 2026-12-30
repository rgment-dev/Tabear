#[cfg(test)]
use super::{watched::watched_on, *};
#[cfg(test)]
use serde_json::json;

const OUTSIDE: &str = "https://example.com/a";
const SERVERS: [&str; 4] = ["127.0.0.1", "localhost", "[::1]", "app.localhost"];

fn program() -> Program {
    Program::Windows(WindowsApp {
        exe: "notes.exe".to_owned(),
        package_family: None,
        window_class: None,
    })
}

fn served(origin: &str, links: Links) -> Watched {
    let chosen = Chosen {
        on: true,
        customs: vec![Custom {
            id: "custom:notes".to_owned(),
            name: "Notes".to_owned(),
            on: true,
            program: program(),
            ui_origins: vec![origin.to_owned()],
            links,
        }],
        ..Chosen::default()
    };
    let watched = watched_on(Os::Windows, &Catalogue::default(), &chosen, &[]);
    assert_eq!(watched.apps().len(), 1, "{origin}");
    watched
}

fn reach(origin: &str) -> Reach {
    Reach {
        program: program(),
        click: Click {
            link: LinkKind::AccessibleLinkValue,
            ui_origins: vec![origin.to_owned()],
            stays_in_app: Vec::new(),
        },
    }
}

fn standing(accepted: &str, listed: &str) -> Standing {
    let now = reach(listed);
    let entry = json!({ "id": "notes", "name": "Notes", "match": now.program, "click": now.click });
    let raw = json!({ "schema": 1, "interceptors": [entry] }).to_string();
    let catalogue = Catalogue::read(&raw, Os::Windows).expect("a catalogue");
    let chosen = Chosen {
        on: true,
        apps: [("notes".to_owned(), reach(accepted))].into(),
        ..Chosen::default()
    };
    chosen.standing(&catalogue.apps()[0])
}

#[test]
fn a_local_interface_is_known_on_any_port_only_in_the_main_page() {
    for scheme in ["http", "https"] {
        for host in SERVERS {
            let watched = served(&format!("{scheme}://{host}:49158"), Links::All);
            let app = &watched.apps()[0];
            for port in [":49158", ":49162", ""] {
                let page = format!("{scheme}://{host}{port}/x");
                let main = app.catches_in_main(&page, OUTSIDE);
                assert_eq!(main.as_deref(), Some(OUTSIDE), "{page}");
                assert_eq!(app.catches(&page, OUTSIDE), None, "{page}");
            }
        }
    }
}

#[test]
fn another_scheme_or_name_of_this_machine_is_not_the_interface_even_in_the_main_page() {
    let watched = served("https://localhost:49158", Links::All);
    let app = &watched.apps()[0];
    let found = app.catches_in_main("https://localhost:49162/x", OUTSIDE);
    assert_eq!(found.as_deref(), Some(OUTSIDE));
    for page in [
        "http://localhost:49158/x",
        "https://127.0.0.1:49158/x",
        "https://[::1]:49158/x",
        "https://app.localhost:49158/x",
        "file:///C:/notes/index.html",
    ] {
        assert_eq!(app.catches_in_main(page, OUTSIDE), None, "{page}");
        assert_eq!(app.catches(page, OUTSIDE), None, "{page}");
    }
}

#[test]
fn an_interface_read_from_disk_is_known_only_in_the_main_page() {
    let watched = served("file://", Links::All);
    let app = &watched.apps()[0];
    let page = "file:///C:/notes/index.html";
    let main = app.catches_in_main(page, OUTSIDE);
    assert_eq!(main.as_deref(), Some(OUTSIDE));
    assert_eq!(app.catches(page, OUTSIDE), None);
}

#[test]
fn an_interface_that_is_not_local_is_told_apart_whole_in_any_page() {
    let rows: [(&str, &str, &[&str]); 4] = [
        (
            "https://intranet.test:8443",
            "https://intranet.test:8443/x",
            &[
                "https://intranet.test:8444/x",
                "https://intranet.test/x",
                "http://intranet.test:8443/x",
                "https://docs.intranet.test:8443/x",
                "https://127.0.0.1.evil.test:8443/x",
            ],
        ),
        ("app://main", "app://main/x", &["app://other/x"]),
        ("tauri://localhost", "tauri://localhost/x", &[]),
        (
            "vscode-webview://abc",
            "vscode-webview://abc/x",
            &["vscode-webview://abd/x"],
        ),
    ];
    for (origin, own, others) in rows {
        let watched = served(origin, Links::All);
        let app = &watched.apps()[0];
        assert_eq!(app.catches(own, OUTSIDE).as_deref(), Some(OUTSIDE), "{own}");
        let main = app.catches_in_main(own, OUTSIDE);
        assert_eq!(main.as_deref(), Some(OUTSIDE), "{own}");
        for page in others {
            assert_eq!(app.catches(page, OUTSIDE), None, "{page}");
            assert_eq!(app.catches_in_main(page, OUTSIDE), None, "{page}");
        }
    }
}

#[test]
fn a_local_address_in_another_origin_is_not_taken_for_a_server_here() {
    let watched = served("https://127.0.0.1:49158", Links::All);
    let app = &watched.apps()[0];
    let page = "https://127.0.0.1.evil.test:49158/x";
    assert_eq!(app.catches(page, OUTSIDE), None);
    assert_eq!(app.catches_in_main(page, OUTSIDE), None);
}

#[test]
fn links_to_this_machine_stay_in_the_app_even_from_the_main_page() {
    let watched = served("https://127.0.0.1:49158", Links::All);
    let app = &watched.apps()[0];
    let page = "https://127.0.0.1:49162/x";
    let outside = app.catches_in_main(page, OUTSIDE);
    assert_eq!(outside.as_deref(), Some(OUTSIDE));
    for link in [
        "https://127.0.0.1:49162/y",
        "https://127.0.0.1:8080/y",
        "http://localhost:3000/",
        "http://[::1]:3000/",
        "http://app.localhost/",
        "http://0.0.0.0:3000/",
    ] {
        assert_eq!(app.catches_in_main(page, link), None, "{link}");
    }
}

#[test]
fn a_link_pattern_still_applies_in_the_main_page() {
    let links = Links::Wildcard("example.com/docs/*".to_owned());
    let watched = served("https://localhost:49158", links);
    let app = &watched.apps()[0];
    let page = "https://localhost:49162/x";
    let inside = "https://example.com/docs/a";
    let taken = app.catches_in_main(page, inside);
    assert_eq!(taken.as_deref(), Some(inside));
    assert_eq!(app.catches_in_main(page, OUTSIDE), None);
    assert_eq!(app.catches(page, inside), None);
}

#[test]
fn a_listed_local_origin_stays_on_after_a_change_of_port_alone() {
    for host in SERVERS {
        let accepted = format!("https://{host}:49158");
        for listed in [format!("https://{host}:49162"), format!("https://{host}")] {
            assert_eq!(standing(&accepted, &listed), Standing::On, "{listed}");
        }
    }
}

#[test]
fn a_listed_origin_that_changes_more_than_a_local_port_is_paused() {
    let rows = [
        ("https://127.0.0.1:49158", "https://localhost:49158"),
        ("https://localhost:49158", "https://app.localhost:49158"),
        ("https://localhost:49158", "http://localhost:49158"),
        ("https://intranet.test:8443", "https://intranet.test:8444"),
    ];
    for (accepted, listed) in rows {
        assert_eq!(standing(accepted, listed), Standing::Paused, "{listed}");
    }
}

#[test]
fn a_terminal_is_handed_over_only_from_the_interface_and_with_every_link_asked_for() {
    let some = Links::Wildcard("example.com/*".to_owned());
    let rows = [
        ("app://main", "app://main/x", Links::All, true, true),
        (
            "app://main",
            "https://site.test/x",
            Links::All,
            false,
            false,
        ),
        (
            "file://",
            "file:///C:/notes/index.html",
            Links::All,
            false,
            true,
        ),
        ("app://main", "app://main/x", some, false, false),
    ];
    for (origin, page, links, anywhere, in_main) in rows {
        let watched = served(origin, links);
        let app = &watched.apps()[0];
        assert_eq!(app.hands_over(page, false), anywhere, "{page}");
        assert_eq!(app.hands_over(page, true), in_main, "{page}");
    }
}
