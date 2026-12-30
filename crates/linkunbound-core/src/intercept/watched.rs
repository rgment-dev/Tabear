use super::barred::barred;
use super::catalogue::Catalogue;
use super::chosen::{Chosen, Standing};
use super::links::{Links, Matcher, unwrapped};
use super::program::{Os, Program, Running};
use super::reach::Click;
use crate::{Browser, Origin};

/// The apps whose clicks are looked at now; nothing to do while it is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watched {
    apps: Vec<App>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    name: String,
    program: Program,
    /// More than one when the person added the same app twice.
    ways: Vec<Way>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Way {
    click: Click,
    links: Matcher,
}

/// Empty while the main switch is off. An app the person added themselves wins over the same one
/// in the catalogue.
#[must_use]
pub fn watched(catalogue: &Catalogue, chosen: &Chosen, browsers: &[Browser]) -> Watched {
    Os::here().map_or_else(Watched::default, |os| {
        watched_on(os, catalogue, chosen, browsers)
    })
}

pub(super) fn watched_on(
    os: Os,
    catalogue: &Catalogue,
    chosen: &Chosen,
    browsers: &[Browser],
) -> Watched {
    if !chosen.on {
        return Watched::default();
    }
    let mut apps: Vec<App> = Vec::new();
    for custom in chosen.customs.iter().filter(|custom| custom.on) {
        let (Some(reach), Some(links)) = (custom.reach(), custom.links.matcher()) else {
            continue;
        };
        let way = Way {
            click: reach.click,
            links,
        };
        match apps.iter_mut().find(|app| app.program == reach.program) {
            Some(app) => app.ways.push(way),
            None => apps.push(App {
                name: custom.name.clone(),
                program: reach.program,
                ways: vec![way],
            }),
        }
    }
    let listed: Vec<App> = catalogue
        .apps()
        .iter()
        .filter(|app| chosen.standing(app) == Standing::On)
        .filter(|app| {
            !apps
                .iter()
                .any(|mine| app.reach.program.within(&mine.program))
        })
        .filter_map(|app| {
            Some(App {
                name: app.name.clone(),
                program: app.reach.program.clone(),
                ways: vec![Way {
                    click: app.reach.click.clone(),
                    links: Links::All.matcher()?,
                }],
            })
        })
        .collect();
    apps.extend(listed);
    apps.retain(|app| app.program.os() == os && !barred(&app.program, browsers));
    Watched { apps }
}

impl Watched {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty()
    }

    #[must_use]
    pub fn apps(&self) -> &[App] {
        &self.apps
    }

    #[must_use]
    pub fn app_for(&self, running: &Running) -> Option<&App> {
        self.apps.iter().find(|app| app.program.is(running))
    }
}

impl App {
    /// As the rules know the app a link came from.
    #[must_use]
    pub fn origin(&self) -> Origin {
        Origin {
            key: self.program.key(),
            label: self.name.clone(),
        }
    }

    /// The link a plain click on it hands to TaBear, ready to be opened. `page` is the address of
    /// the document that holds it. Nothing leaves the click with the app: another page shown
    /// inside, the app's own site, this machine, or what cannot be read.
    #[must_use]
    pub fn catches(&self, page: &str, link: &str) -> Option<String> {
        self.caught(page, false, link)
    }

    /// The same, when `page` is known to be the main one of its window: no other holds it, and it
    /// covers the window. An interface served from this machine is only known this way.
    #[must_use]
    pub fn catches_in_main(&self, page: &str, link: &str) -> Option<String> {
        self.caught(page, true, link)
    }

    /// Whether a click on a link of a terminal is handed back to the app for the default browser.
    /// `page` holds the terminal; `is_main` as in `catches_in_main`. Its address is not known, so an
    /// app of which only some links were asked for keeps them all.
    #[must_use]
    pub fn hands_over(&self, page: &str, is_main: bool) -> bool {
        self.ways
            .iter()
            .any(|way| way.links.takes_all() && way.click.is_interface(page, is_main))
    }

    fn caught(&self, page: &str, is_main: bool, link: &str) -> Option<String> {
        let link = unwrapped(link)?;
        let host = crate::host_of(&link)?;
        self.ways
            .iter()
            .any(|way| {
                way.click.is_interface(page, is_main)
                    && !way.click.keeps(&host)
                    && way.links.takes(&link)
            })
            .then_some(link)
    }
}
