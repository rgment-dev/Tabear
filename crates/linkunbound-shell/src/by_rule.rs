use linkunbound_core::{Origin, Rule, RuleSet, Scope, host_for_rules, visible};
use linkunbound_shell::opener;
use linkunbound_shell::platform::{Current, Focus};

use crate::{catalogue, notice, store};

pub struct Fired {
    pub rule_id: String,
    pub browser: String,
    /// The site, or the app when the rule looks at nothing else.
    pub decided_for: String,
}

/// What a rule answered a link with, before the browser it names is started.
pub struct ByRule {
    pub fired: Fired,
    browsers: Vec<linkunbound_core::Browser>,
    browser_id: String,
    profile_id: Option<String>,
    private: bool,
    pub url: String,
    pub source: Option<Origin>,
}

pub fn answered_by_rule(url: &str, source: Option<&Origin>) -> Option<ByRule> {
    let rules = store()
        .rules()
        .map_err(|why| {
            notice::troubled("rules", &why.to_string(), |words| {
                (
                    words.notice_rules_unreadable.into(),
                    words.notice_pick_instead.into(),
                )
            });
        })
        .ok()?;
    answered_by(&rules, url, source, catalogue())
}

fn answered_by(
    rules: &RuleSet,
    url: &str,
    source: Option<&Origin>,
    browsers: Vec<linkunbound_core::Browser>,
) -> Option<ByRule> {
    let host = host_for_rules(url)?;
    let rule = rules.resolve_from(url, &host, source)?;
    let browser = opener::called(&browsers, &rule.target.browser_id, url);
    let decided_for = app_alone(rule, source)
        .unwrap_or_else(|| linkunbound_core::local_file_parts(url).map_or(host, |(name, _)| name));
    Some(ByRule {
        fired: Fired {
            rule_id: rule.id.clone(),
            browser,
            decided_for,
        },
        browsers,
        browser_id: rule.target.browser_id.clone(),
        profile_id: rule.target.profile_id.clone(),
        private: rule.private,
        url: url.to_owned(),
        source: source.cloned(),
    })
}

/// The app of a rule that takes every link from it. One whose name nobody knows is labelled with
/// its key, which would tell a person nothing.
fn app_alone(rule: &Rule, source: Option<&Origin>) -> Option<String> {
    let looks_at_the_app_alone = rule.scope == Scope::Any && rule.source_app.is_some();
    source
        .filter(|app| looks_at_the_app_alone && app.label != app.key)
        .map(|app| visible(&app.label).trim().to_owned())
        .filter(|name| !name.is_empty())
}

/// A rule that cannot be honoured falls through to the picker, never elsewhere.
pub fn fire(by_rule: &ByRule) -> bool {
    Current.let_whoever_opens_next_come_forward();
    let launched = opener::launch(
        &by_rule.browsers,
        &by_rule.browser_id,
        by_rule.profile_id.as_deref(),
        by_rule.private,
        &by_rule.url,
    )
    .map_err(|why| {
        let browser = &by_rule.fired.browser;
        notice::troubled("launch", &format!("{browser}: {why}"), |words| {
            (words.notice_rule_failed(browser), words.on_failure(&why))
        });
    });
    if launched.is_ok() {
        store().note_picked();
    }
    launched.is_ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{ByRule, answered_by, fire};
    use linkunbound_core::{Browser, Origin, Rule, RuleSet, Scope, Target};

    fn browser(id: &str, name: &str) -> Browser {
        Browser {
            id: id.to_owned(),
            name: name.to_owned(),
            exe: format!("/nowhere/{id}"),
            ..Default::default()
        }
    }

    fn rules(scope: Scope, browser_id: &str, profile: Option<&str>, private: bool) -> RuleSet {
        RuleSet {
            rules: vec![Rule {
                id: "r1".to_owned(),
                scope,
                source_app: None,
                target: Target {
                    browser_id: browser_id.to_owned(),
                    profile_id: profile.map(str::to_owned),
                },
                private,
            }],
            ..RuleSet::default()
        }
    }

    /// A rule naming a browser that is not there, so firing it fails without starting anything.
    pub(crate) fn a_rule_for_a_missing_browser(url: &str) -> ByRule {
        let set = rules(Scope::Host("gone.test".to_owned()), "gone", None, false);
        answered_by(&set, url, None, Vec::new()).expect("the rule answers")
    }

    #[test]
    fn the_rule_that_answers_says_where_the_link_goes_and_how() {
        let set = rules(Scope::Host("a.test".to_owned()), "ff", Some("work"), true);
        let origin = Origin::named("Files");
        let by_rule = answered_by(
            &set,
            "https://a.test/page",
            Some(&origin),
            vec![browser("ff", "Firefox")],
        )
        .expect("the rule answers");
        assert_eq!(by_rule.fired.rule_id, "r1");
        assert_eq!(by_rule.fired.browser, "Firefox");
        assert_eq!(by_rule.fired.decided_for, "a.test");
        assert_eq!(by_rule.browser_id, "ff");
        assert_eq!(by_rule.profile_id.as_deref(), Some("work"));
        assert!(by_rule.private);
        assert_eq!(by_rule.url, "https://a.test/page");
        assert_eq!(by_rule.source, Some(origin));
        assert_eq!(by_rule.browsers.len(), 1);
    }

    fn decided_for(scope: Scope, app: Option<&str>, label: &str, url: &str) -> String {
        let mut set = rules(scope, "ff", None, false);
        set.rules[0].source_app = app.map(str::to_owned);
        let origin = Origin {
            key: "slack".to_owned(),
            label: label.to_owned(),
        };
        answered_by(&set, url, Some(&origin), Vec::new())
            .expect("the rule answers")
            .fired
            .decided_for
    }

    #[test]
    fn a_rule_is_told_by_its_app_only_when_it_looks_at_nothing_else() {
        let url = "https://a.test/page.pdf";
        let site = || Scope::Site("a.test".to_owned());
        let rows = [
            (Scope::Any, Some("slack"), "Slack", "Slack"),
            (Scope::Any, Some("slack"), "\u{200E}Slack ", "Slack"),
            (site(), Some("slack"), "Slack", "a.test"),
            (site(), None, "Slack", "a.test"),
            (Scope::Any, None, "Slack", "a.test"),
            (Scope::Any, Some("slack"), "slack", "a.test"),
            (Scope::Any, Some("slack"), "", "a.test"),
            (Scope::Any, Some("slack"), "\u{200E} ", "a.test"),
        ];
        for (scope, app, label, said) in rows {
            let row = format!("{scope:?} {app:?} {label:?}");
            assert_eq!(decided_for(scope, app, label, url), said, "{row}");
        }
    }

    #[test]
    fn a_link_no_rule_answers_is_left_to_the_picker() {
        let set = rules(Scope::Host("a.test".to_owned()), "ff", None, false);
        assert!(answered_by(&set, "https://b.test/", None, Vec::new()).is_none());
        assert!(answered_by(&RuleSet::default(), "https://a.test/", None, Vec::new()).is_none());
        assert!(answered_by(&set, "not a link", None, Vec::new()).is_none());
    }

    #[test]
    fn a_browser_that_will_not_start_is_not_counted_as_fired() {
        assert!(!fire(&a_rule_for_a_missing_browser("https://gone.test/")));
    }
}
