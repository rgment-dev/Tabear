use serde::{Deserialize, Serialize};
use url::Url;

use super::program::Program;

const TEXT_AT_MOST: usize = 128;
const HOSTS_AT_MOST: usize = 16;
/// Pages written on the spot or held in memory: they name no app that wrote them.
const NAMELESS: [&str; 5] = ["about", "blob", "data", "javascript", "view-source"];

/// How an app shows its links, among the ways the code knows how to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkKind {
    AccessibleLinkValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Click {
    pub link: LinkKind,
    /// Where the app's own interface is served from; a page shown inside it has another address.
    pub ui_origins: Vec<String>,
    /// Hosts that keep opening inside the app, besides its own and this machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stays_in_app: Vec<String>,
}

/// All that TaBear may look at in an app: what the person agrees to when they turn it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    pub program: Program,
    pub click: Click,
}

impl Click {
    fn within(&self, accepted: &Self) -> bool {
        self.link == accepted.link
            && self.ui_origins.iter().all(|one| {
                accepted
                    .ui_origins
                    .iter()
                    .any(|had| same_interface(one, had))
            })
            && accepted.kept().all(|host| self.keeps(&host))
    }

    /// The hosts whose links stay: a page of the app's own is one more place it opens itself.
    fn kept(&self) -> impl Iterator<Item = String> {
        let own = self.ui_origins.iter().filter_map(|one| crate::host_of(one));
        own.chain(self.stays_in_app.iter().cloned())
    }

    fn flaw(&self) -> Option<&'static str> {
        if self.ui_origins.is_empty() {
            return Some("ui_origins names no origin");
        }
        if self.ui_origins.len() > HOSTS_AT_MOST || self.stays_in_app.len() > HOSTS_AT_MOST {
            return Some("too many origins or hosts");
        }
        let origins = self
            .ui_origins
            .iter()
            .all(|one| fits(one) && interface_of(one).as_deref() == Some(one));
        if !origins {
            return Some("ui_origins holds something that is not an origin");
        }
        let hosts = self.stays_in_app.iter().all(|one| {
            fits(one) && crate::host_of(&format!("https://{one}/")).as_ref() == Some(one)
        });
        (!hosts).then_some("stays_in_app holds something that is not a host")
    }

    /// An app that serves its interface from this machine cannot be told by it from a local page
    /// it shows inside, so there only the main page of the window will do.
    pub(super) fn is_interface(&self, page: &str, is_main: bool) -> bool {
        interface_of(page).is_some_and(|from| {
            (is_main || !is_local(&from))
                && self.ui_origins.iter().any(|one| same_interface(one, &from))
        })
    }

    pub(super) fn keeps(&self, host: &str) -> bool {
        this_machine(host) || self.kept().any(|one| one == host)
    }
}

impl Reach {
    /// Whether this asks for nothing beyond what was accepted. Leaving fewer links in the app
    /// counts as more.
    #[must_use]
    pub fn within(&self, accepted: &Self) -> bool {
        self.program.within(&accepted.program) && self.click.within(&accepted.click)
    }

    /// Why this cannot be used, whoever wrote it: the limits live here and no data widens them.
    #[must_use]
    pub fn flaw(&self) -> Option<&'static str> {
        self.program.flaw().or_else(|| self.click.flaw())
    }
}

/// Where a page is served from: `https://claude.ai` for any page of it, `app://main` for an app
/// that serves its own. Compared whole, so `https://claude.ai.evil.test` is somewhere else.
#[must_use]
pub fn interface_of(address: &str) -> Option<String> {
    let url = Url::parse(address.trim()).ok()?;
    if NAMELESS.contains(&url.scheme()) || url.cannot_be_a_base() {
        return None;
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if host.is_empty() && url.scheme() != "file" {
        return None;
    }
    let port = url
        .port()
        .map(|port| format!(":{port}"))
        .unwrap_or_default();
    Some(format!("{}://{host}{port}", url.scheme()))
}

/// Whether two origins are one. A server on this machine may take another port on each start, so
/// there the port says nothing.
fn same_interface(one: &str, other: &str) -> bool {
    one == other || local_server(one).is_some_and(|one| local_server(other) == Some(one))
}

fn is_local(origin: &str) -> bool {
    origin.starts_with("file://") || local_server(origin).is_some()
}

/// The origin without its port, when it is a web server on this machine.
fn local_server(origin: &str) -> Option<String> {
    let url = Url::parse(origin).ok()?;
    let host = url.host_str().filter(|host| this_machine(host))?;
    matches!(url.scheme(), "http" | "https").then(|| format!("{}://{host}", url.scheme()))
}

fn this_machine(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .map(|at| at.to_canonical())
            .is_ok_and(|at| at.is_loopback() || at.is_unspecified())
}

pub(super) fn fits(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= TEXT_AT_MOST && !text.chars().any(char::is_control)
}
