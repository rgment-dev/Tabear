use percent_encoding::percent_decode_str;
use regex_lite::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

const PATTERN_AT_MOST: usize = 512;
/// The click waits for the answer, so a pattern that would take long to try is refused.
const COMPILED_AT_MOST: usize = 64 * 1024;
const LINK_AT_MOST: usize = 8 * 1024;

/// Which links of an app the person added go to TaBear.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "pattern", rename_all = "snake_case")]
pub enum Links {
    #[default]
    All,
    /// The whole address, `*` standing for any text and `https://` left out at will.
    Wildcard(String),
    /// Any part of the address, in any case.
    Regex(String),
}

/// `Links` made ready to try, so that no click pays for reading the pattern.
#[derive(Debug, Clone)]
pub(super) struct Matcher {
    said: Links,
    made: Option<Regex>,
}

impl PartialEq for Matcher {
    fn eq(&self, other: &Self) -> bool {
        self.said == other.said
    }
}

impl Eq for Matcher {}

impl Links {
    /// Whether a link is among them, for someone trying a pattern; nothing when it is not one.
    #[must_use]
    pub fn take(&self, link: &str) -> Option<bool> {
        let link = link.trim();
        let clicked = unwrapped(link);
        self.matcher()
            .map(|made| made.takes(clicked.as_deref().unwrap_or(link)))
    }

    pub(super) fn is_blank(&self) -> bool {
        match self {
            Self::All => false,
            Self::Wildcard(said) | Self::Regex(said) => said.trim().is_empty(),
        }
    }

    /// Nothing when the pattern is empty, too long, or not one.
    pub(super) fn matcher(&self) -> Option<Matcher> {
        let pattern = match self {
            Self::All => None,
            Self::Wildcard(said) => {
                let said = usable(said)?;
                let pieces: Vec<String> = said.split('*').map(regex_lite::escape).collect();
                Some(format!("^(?:https?://)?{}$", pieces.join(".*")))
            }
            Self::Regex(said) => Some(usable(said)?.to_owned()),
        };
        let made = match pattern {
            None => None,
            Some(pattern) => Some(
                RegexBuilder::new(&folded(&pattern))
                    .case_insensitive(true)
                    .size_limit(COMPILED_AT_MOST)
                    .build()
                    .ok()?,
            ),
        };
        Some(Matcher {
            said: self.clone(),
            made,
        })
    }
}

impl Matcher {
    pub(super) fn takes_all(&self) -> bool {
        self.said == Links::All
    }

    /// Tried as it was sent and as a person reads it, `%C3%B3` being an «ó».
    pub(super) fn takes(&self, link: &str) -> bool {
        self.made.as_ref().is_none_or(|made| {
            if link.len() > LINK_AT_MOST {
                return false;
            }
            made.is_match(link)
                || made.is_match(&percent_decode_str(link).decode_utf8_lossy().to_lowercase())
        })
    }
}

/// The engine only folds the case of ASCII. The rest is written small here, and in the link; ASCII
/// is left alone, since `\S` and `\s` are not the same.
fn folded(pattern: &str) -> String {
    pattern
        .chars()
        .flat_map(|c| {
            let small = (!c.is_ascii()).then(|| c.to_lowercase());
            small.into_iter().flatten().chain(c.is_ascii().then_some(c))
        })
        .collect()
}

/// A web link as TaBear would open it. Asked first whether it is one: `normalise` looks at the disk
/// for anything that names a file.
pub(super) fn unwrapped(link: &str) -> Option<String> {
    let is_web = |link: &str| {
        url::Url::parse(link).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    };
    is_web(link)
        .then(|| crate::normalise(link))
        .flatten()
        .filter(|link| is_web(link))
}

fn usable(said: &str) -> Option<&str> {
    let said = said.trim();
    (!said.is_empty() && said.len() <= PATTERN_AT_MOST).then_some(said)
}
