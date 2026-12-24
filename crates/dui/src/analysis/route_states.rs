//! Project whole, witnessed parameter tuples into the shared manifest planner.
use crate::failure;
use dui_core::{route_state::RouteState, state_domain::FiniteDomain};
use serde_json::{Value, json};

pub(crate) fn plan_routes<'a>(
    spec: &mut Value,
    static_paths: impl IntoIterator<Item = &'a str>,
    states: &'a [RouteState],
    locales: &[String],
) -> Result<(), (u8, Value)> {
    let mut paths: Vec<_> = static_paths.into_iter().collect();
    let mut bindings = spec
        .get("routeLocales")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let domain = FiniteDomain::from_strings(
        locales
            .iter()
            .filter(|l| dui_expand::valid_bcp47_language_tag(l))
            .cloned(),
    );
    // A supplied entry or scenario list already selects the requested pages.
    // Resolve their languages, but don't add new paths from the build.
    let generate = spec.get("scenarios").is_none() && spec.get("path").is_none();
    let requested: std::collections::BTreeSet<_> = std::iter::once(&spec["path"])
        .chain(
            spec["scenarios"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|case| &case["path"]),
        )
        .filter_map(Value::as_str)
        .map(super::locales::route_without_query_or_fragment)
        .collect();
    let limit = spec["maxRoutes"].as_u64().unwrap_or(u64::MAX);
    for state in states {
        let path = &state.path;
        if let Some(table) = bindings.as_object_mut()
            && !table.contains_key(path)
            && let Some(domain) = &domain
            && state
                .parameters
                .keys()
                .any(|key| matches!(key.as_str(), "locale" | "lang"))
        {
            let Some(locale) = state.axis(&["locale", "lang"], domain) else {
                // Outside the requested domain or ambiguous. Do not run
                // every requested language against a different locale URL.
                if requested.contains(path.as_str()) {
                    return Err(failure(
                        2,
                        &format!(
                            "cannot associate {path} with one configured language; specify routeLocales"
                        ),
                    ));
                }
                continue;
            };
            table.insert(path.clone(), json!(locale));
        }
        if generate && (paths.len() as u64) < limit {
            paths.push(path);
        }
    }
    if bindings.as_object().is_some_and(|table| !table.is_empty()) {
        spec["routeLocales"] = bindings;
    }
    if spec["path"].as_str().is_none() {
        spec["path"] = json!(paths.first().copied().unwrap_or("/"));
    }
    if spec.get("scenarios").is_none() && paths.len() > 1 {
        let primary = spec["path"].as_str().unwrap_or("/");
        let extra: Vec<_> = paths
            .into_iter()
            .filter(|path| *path != primary)
            .map(|path| json!({"path":path}))
            .collect();
        if !extra.is_empty() {
            spec["scenarios"] = json!(extra);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_path_cannot_silently_use_a_different_language() {
        let rows = [RouteState::bind("/:lang/docs", "/ko/docs").expect("route")];
        let languages = ["en".to_owned()];
        for mut spec in [
            json!({"path":"/ko/docs?view=details"}),
            json!({"scenarios":[{"path":"/ko/docs#start"}]}),
        ] {
            assert!(plan_routes(&mut spec, [], &rows, &languages).is_err());
        }
        let mut spec = json!({"path":"/ko/docs", "routeLocales":{"/ko/docs":"en"}});
        plan_routes(&mut spec, [], &rows, &languages).expect("explicit override");
        assert_eq!(spec["routeLocales"]["/ko/docs"], "en");
    }

    #[test]
    fn static_paths_have_priority_and_build_limits_do_not_erase_bindings() {
        let rows = [RouteState::bind("/:lang/docs", "/ko/docs").expect("route")];
        let mut spec = json!({"maxRoutes":1});
        plan_routes(&mut spec, ["/home"], &rows, &["ko".into()]).expect("plan");
        assert_eq!(spec["path"], "/home");
        assert!(spec.get("scenarios").is_none());
        assert_eq!(spec["routeLocales"]["/ko/docs"], "ko");
    }
}
