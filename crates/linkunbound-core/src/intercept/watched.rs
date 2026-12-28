use super::barred::barred;
use super::catalogue::Catalogue;
use super::chosen::{Chosen, Standing};
use super::program::{Os, Program, Running};
use super::reach::{Click, Reach};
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
    clicks: Vec<Click>,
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
        let Some(reach) = custom.reach() else {
            continue;
        };
        match apps.iter_mut().find(|app| app.program == reach.program) {
            Some(app) => app.clicks.push(reach.click),
            None => apps.push(App::new(&custom.name, reach)),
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
        .map(|app| App::new(&app.name, app.reach.clone()))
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
    fn new(name: &str, reach: Reach) -> Self {
        Self {
            name: name.to_owned(),
            program: reach.program,
            clicks: vec![reach.click],
        }
    }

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
        if !is_web(link) {
            return None;
        }
        let link = crate::normalise(link).filter(|link| is_web(link))?;
        let host = crate::host_of(&link)?;
        self.clicks
            .iter()
            .any(|click| click.is_interface(page) && !click.keeps(&host))
            .then_some(link)
    }
}

/// Asked before `normalise`, which looks at the disk for anything that names a file.
fn is_web(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}
