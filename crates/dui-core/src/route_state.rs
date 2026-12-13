//! A concrete path is a single observed tuple, not a product of its parameter domains.
use crate::state_domain::FiniteDomain;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub struct RouteState {
    pub template: String,
    pub path: String,
    pub parameters: BTreeMap<String, String>,
}

fn segment(value: &str) -> bool {
    !matches!(value, "" | "." | "..")
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
}

/// A bounded, unescaped local pathname, never a pattern or a URL.
pub fn concrete_path(path: &str) -> bool {
    path == "/"
        || (path.len() <= 2048
            && path
                .strip_prefix('/')
                .is_some_and(|rest| rest.split('/').all(segment)))
}

impl RouteState {
    /// The caller supplies a witnessed path and its owning template. Never
    /// synthesize values or decode separators while matching a path.
    pub fn bind(template: &str, path: &str) -> Option<Self> {
        if path.len() > 2048 || template.len() > 2048 {
            return None;
        }
        let mut parameters = BTreeMap::new();
        let mut parts = path.strip_prefix('/')?.split('/');
        for part in template.strip_prefix('/')?.split('/') {
            let actual = parts.next()?;
            if !segment(actual) {
                return None;
            }
            if let Some(name) = part.strip_prefix(':') {
                if !segment(name) || parameters.insert(name.into(), actual.into()).is_some() {
                    return None;
                }
            } else if part != actual {
                return None;
            }
        }
        if parameters.is_empty() || parts.next().is_some() {
            return None;
        }
        Some(Self {
            template: template.into(),
            path: path.into(),
            parameters,
        })
    }

    /// Associate an axis only when a single parameter supplies a member of
    /// its known domain. An unrelated ID may happen to have the same value.
    pub fn axis<'a>(&'a self, names: &[&str], domain: &FiniteDomain) -> Option<&'a str> {
        let mut values = names.iter().filter_map(|key| self.parameters.get(*key));
        let value = values.next()?;
        (values.next().is_none() && domain.contains(&Value::String(value.clone()))).then_some(value)
    }
}

/// Reject ambiguous ownership even when independent producers disagree. An
/// explicit static path takes precedence over any parameterized match.
pub fn unique_routes<'a>(
    declared: impl IntoIterator<Item = &'a str>,
    witnesses: Vec<RouteState>,
) -> Vec<RouteState> {
    let mut declarations = BTreeMap::<_, usize>::new();
    for path in declared {
        *declarations.entry(path).or_default() += 1;
    }
    let mut owners = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for row in &witnesses {
        if let Some(previous) = owners.insert(&row.path, &row.template)
            && previous != &row.template
        {
            conflicts.insert(row.path.clone());
        }
    }
    let mut rows = witnesses;
    rows.retain(|row| {
        declarations.get(row.template.as_str()) == Some(&1)
            && !declarations.contains_key(row.path.as_str())
            && !conflicts.contains(&row.path)
    });
    rows.sort();
    rows.dedup();
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_joint_evidence_and_only_binds_a_named_axis() {
        let template = "/:language/items/:item";
        let tea = RouteState::bind(template, "/en/items/tea").expect("tea");
        let rice = RouteState::bind(template, "/ko/items/rice").expect("rice");
        let rows = unique_routes([template], vec![rice.clone(), tea.clone(), rice.clone()]);
        assert_eq!(rows, vec![tea, rice]);
        let languages = FiniteDomain::from_strings(["en".into(), "ko".into()]).expect("domain");
        assert_eq!(rows[1].axis(&["language"], &languages), Some("ko"));
        assert_eq!(rows[0].axis(&["item"], &languages), None);
        assert_eq!(rows[0].axis(&["language", "item"], &languages), None);
        let roles =
            FiniteDomain::from_shape(&serde_json::json!({"kind":"literal","value":"owner"}))
                .expect("role");
        let admin = RouteState::bind("/team/:role", "/team/owner").expect("team");
        assert_eq!(admin.axis(&["role"], &roles), Some("owner"));
    }

    #[test]
    fn rejects_unsafe_partial_and_ambiguous_rows() {
        for path in [
            "/",
            "/team/",
            "/team/a/b",
            "/team/..",
            "/team/%2f",
            "/team/x?a",
            "/team/\\a",
            "/other/a",
        ] {
            assert!(RouteState::bind("/team/:id", path).is_none());
        }
        assert!(RouteState::bind("/:id/:id", "/a/b").is_none());
        let a = RouteState::bind("/:a/b", "/a/b").expect("a");
        let b = RouteState::bind("/a/:b", "/a/b").expect("b");
        assert!(unique_routes(["/:a/b", "/a/:b"], vec![a.clone(), b]).is_empty());
        assert!(unique_routes(["/:a/b", "/a/b"], vec![a.clone()]).is_empty());
        assert!(unique_routes(["/:a/b", "/:a/b"], vec![a]).is_empty());
    }
}
