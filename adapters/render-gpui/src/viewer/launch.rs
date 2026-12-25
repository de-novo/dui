//! Deep-link launch options shared by the web entry point and the viewer.
//!
//! `?run=<key>` / `?project=<key>` choose the active project. `?view=compare` or
//! `?compare=<beforeKey>` open the first screen on the `Diff` inspector tab. On a
//! `dui open` server the viewer may fetch the live diff for `compare`; static hosts
//! keep the manifest's `diff.json`. `?reports=all` makes the report of every drawn screen,
//! for a check that reads how many issues they have.
use super::InspectorTab;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LaunchOptions {
    pub project: Option<String>,
    pub compare: Option<String>,
    pub view: Option<String>,
    /// `?reports=all`: make the report of every drawn screen, not only of the inspected one.
    pub all_reports: bool,
}

/// Keys come from the URL. Accept only the shapes dui writes (run hashes and
/// manifest keys) so a key never smuggles a path, query or header into a request.
pub fn is_safe_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !key.starts_with('.')
}

impl LaunchOptions {
    /// Build options from a query lookup such as `URLSearchParams::get`.
    pub fn from_params(get: impl Fn(&str) -> Option<String>) -> Self {
        let clean = |name: &str| {
            get(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Self {
            project: clean("project").or_else(|| clean("run")),
            compare: clean("compare").filter(|key| is_safe_key(key)),
            view: clean("view"),
            all_reports: clean("reports").as_deref() == Some("all"),
        }
    }

    /// Compare mode opens on the first screen with the `Diff` tab.
    pub fn compare_mode(&self) -> bool {
        self.compare.is_some() || self.view.as_deref() == Some("compare")
    }

    pub fn initial_tab(&self) -> Option<InspectorTab> {
        self.compare_mode().then_some(InspectorTab::Diff)
    }

    /// The `dui open` diff endpoint for `compare` against the active run, if both
    /// keys are safe and different.
    pub fn live_diff_path(&self, after: &str) -> Option<String> {
        let before = self.compare.as_deref()?;
        (is_safe_key(before) && is_safe_key(after) && before != after)
            .then(|| format!("/api/diff?before={before}&after={after}&pixels=0"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn options(pairs: &[(&str, &str)]) -> LaunchOptions {
        let map: BTreeMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        LaunchOptions::from_params(|key| map.get(key).cloned())
    }

    #[test]
    fn a_check_can_ask_for_every_report() {
        assert!(options(&[("reports", "all")]).all_reports);
        assert!(!options(&[("reports", "1")]).all_reports);
    }

    #[test]
    fn plain_launch_keeps_the_inspect_tab() {
        let plain = options(&[("run", "workspace")]);
        assert_eq!(plain.project.as_deref(), Some("workspace"));
        assert!(!plain.compare_mode());
        assert_eq!(plain.initial_tab(), None);
        assert_eq!(plain.live_diff_path("workspace"), None);
        assert_eq!(options(&[]), LaunchOptions::default());
    }

    #[test]
    fn view_compare_opens_on_the_diff_tab() {
        let view = options(&[("run", "workspace"), ("view", "compare")]);
        assert!(view.compare_mode());
        assert_eq!(view.initial_tab(), Some(InspectorTab::Diff));
        assert_eq!(view.live_diff_path("workspace"), None);
        assert_eq!(options(&[("view", "map")]).initial_tab(), None);
    }

    #[test]
    fn compare_key_builds_the_live_diff_request() {
        let before = "a".repeat(64);
        let after = "b".repeat(64);
        let compare = options(&[("project", &after), ("compare", &before)]);
        assert_eq!(compare.project.as_deref(), Some(after.as_str()));
        assert_eq!(compare.initial_tab(), Some(InspectorTab::Diff));
        assert_eq!(
            compare.live_diff_path(&after),
            Some(format!("/api/diff?before={before}&after={after}&pixels=0"))
        );
        // Comparing a run with itself has nothing to fetch.
        assert_eq!(compare.live_diff_path(&before), None);
    }

    #[test]
    fn project_wins_over_run_and_unsafe_keys_are_dropped() {
        let both = options(&[("project", "dispatch"), ("run", "workspace")]);
        assert_eq!(both.project.as_deref(), Some("dispatch"));
        for bad in [
            "../x",
            "a/b",
            "a?x=1",
            "a&after=b",
            "a\r\nX: y",
            ".hidden",
            "%2e%2e",
        ] {
            let unsafe_compare = options(&[("compare", bad)]);
            assert_eq!(unsafe_compare.compare, None, "{bad}");
            assert!(!unsafe_compare.compare_mode());
        }
        assert!(is_safe_key("dui-site_baseline.v2"));
        assert!(!is_safe_key(&"a".repeat(129)));
        assert_eq!(options(&[("compare", "  ")]).compare, None);
    }
}
