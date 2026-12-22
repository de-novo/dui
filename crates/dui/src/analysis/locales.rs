//! Owns which languages a run captures: catalogs, route bindings and the audit of one screen.

use crate::failure;
use dui_core::locale::{
    flatten_message_keys, is_rtl_locale, missing_translation_keys, summarize_by_locale,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(super) fn route_without_query_or_fragment(path: &str) -> &str {
    path.split(['?', '#']).next().unwrap_or(path)
}

pub(crate) type LocaleEvidence = (Vec<String>, BTreeMap<String, Vec<String>>);

pub(crate) fn resolve_locales(spec: &Value, base_dir: Option<&Path>) -> LocaleEvidence {
    resolve_catalogs(spec, base_dir, true)
}

// Automatic evidence for a selected app must come from its own catalogs.
// Existing manifest-based hosts may deliberately reference a shared directory.
fn scoped_catalog(path: &Path, stem: &str, explicit: bool) -> Option<Value> {
    use std::io::Read;
    const MAX_BYTES: u64 = 2 * 1024 * 1024;
    // A generic name such as common.json or schema.json is not language evidence.
    if !explicit
        && (!dui_expand::valid_bcp47_language_tag(stem) || stem.split('-').next()?.len() > 3)
    {
        return None;
    }
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    serde_json::from_slice::<Value>(&bytes)
        .ok()
        .filter(Value::is_object)
}

pub(super) fn resolve_catalogs(
    spec: &Value,
    base_dir: Option<&Path>,
    scoped: bool,
) -> LocaleEvidence {
    let mut configured: Vec<String> = spec["locales"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();

    let mut catalogs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    if let Some(dir) = base_dir {
        let candidate_dirs: Vec<std::path::PathBuf> = if let Some(rel) = spec["localesDir"].as_str()
        {
            vec![dir.join(rel)]
        } else {
            vec![dir.join("locales"), dir.join("messages")]
        };
        for messages_dir in candidate_dirs {
            if scoped
                && !matches!((dir.canonicalize(), messages_dir.canonicalize()),
                (Ok(root), Ok(actual)) if actual.starts_with(&root))
            {
                continue;
            }
            if !messages_dir.is_dir() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(&messages_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("json") {
                        continue;
                    }
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if !configured.is_empty() && !configured.iter().any(|l| l == stem) {
                        continue;
                    }
                    let parsed = if scoped {
                        scoped_catalog(&path, stem, !configured.is_empty())
                    } else {
                        fs::read(&path)
                            .ok()
                            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                    };
                    if let Some(parsed) = parsed {
                        catalogs.insert(stem.to_owned(), flatten_message_keys(&parsed));
                    }
                }
            }
            if !catalogs.is_empty() {
                break;
            }
        }
    }

    if configured.is_empty() {
        configured = catalogs.keys().cloned().collect();
    } else {
        for loc in &configured {
            catalogs.entry(loc.clone()).or_default();
        }
    }

    let missing = if catalogs.len() > 1 {
        missing_translation_keys(&catalogs)
    } else {
        configured.iter().map(|l| (l.clone(), Vec::new())).collect()
    };
    (configured, missing)
}

/// The languages each path of a run is captured in, and what their catalogs miss.
pub(super) struct Languages<'a> {
    configured: &'a [String],
    missing_keys: &'a BTreeMap<String, Vec<String>>,
    bindings: BTreeMap<&'a str, &'a str>,
}

impl<'a> Languages<'a> {
    pub fn new(
        spec: &'a Value,
        (configured, missing_keys): &'a LocaleEvidence,
    ) -> Result<Self, (u8, Value)> {
        Ok(Self {
            configured,
            missing_keys,
            bindings: route_locale_bindings(spec)?,
        })
    }

    /// The only language of a path that the manifest binds to one.
    pub fn bound(&self, path: &str) -> Option<&'a str> {
        self.bindings
            .get(route_without_query_or_fragment(path))
            .copied()
    }

    /// The languages to capture a path in; `None` leaves the choice to the app.
    pub fn of(&self, path: &str) -> Vec<Option<&'a str>> {
        if let Some(locale) = self.bound(path) {
            vec![Some(locale)]
        } else if self.configured.is_empty() {
            vec![None]
        } else {
            self.configured
                .iter()
                .map(|locale| Some(locale.as_str()))
                .collect()
        }
    }

    /// The report's summary by language, when the run chooses languages at all.
    pub fn summary(&self, cells: &[Value]) -> Option<Value> {
        (!self.configured.is_empty() || !self.bindings.is_empty())
            .then(|| summarize_by_locale(cells, self.missing_keys))
    }

    /// What one capture shows about its language: missing keys, overflowing text, direction.
    pub fn audit(&self, locale: &str, observation: &Value) -> Value {
        let raw = &observation["localeAudit"];
        let missing: BTreeSet<&str> = self
            .missing_keys
            .get(locale)
            .into_iter()
            .flatten()
            .map(String::as_str)
            .chain(
                raw["runtimeMissingKeys"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            )
            .collect();
        let rtl_expected = is_rtl_locale(locale);
        let document_dir = raw["documentDir"].as_str().unwrap_or("ltr");
        let rtl_mismatch = if rtl_expected && document_dir != "rtl" {
            json!({"expected": "rtl", "observed": document_dir})
        } else {
            Value::Null
        };
        json!({
            "locale": locale,
            "missingKeys": missing,
            "overflows": raw["overflows"].as_array().cloned().unwrap_or_default(),
            "rtlExpected": rtl_expected,
            "documentDir": document_dir,
            "rtlMismatch": rtl_mismatch,
        })
    }
}

/// A binding narrows a pathname's locale dimension. It never creates a route
/// or adds a locale to another path's choices.
fn route_locale_bindings(spec: &Value) -> Result<BTreeMap<&str, &str>, (u8, Value)> {
    let mut bindings = BTreeMap::new();
    if spec["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|case| case.get("routeLocales").is_some())
    {
        return Err(failure(
            2,
            "routeLocales must be declared at the manifest root",
        ));
    }
    let Some(raw) = spec.get("routeLocales") else {
        return Ok(bindings);
    };
    let entries = raw
        .as_object()
        .ok_or_else(|| failure(2, "routeLocales must map pathnames to language tags"))?;
    let configured = spec
        .get("locales")
        .map(|raw| {
            raw.as_array()
                .ok_or_else(|| failure(2, "routeLocales requires locales to be a list"))
        })
        .transpose()?
        .filter(|list| !list.is_empty());
    for (path, value) in entries {
        if !dui_core::route_state::concrete_path(path) {
            return Err(failure(
                2,
                "routeLocales requires concrete same-origin pathnames",
            ));
        }
        let locale = value
            .as_str()
            .filter(|tag| dui_expand::valid_bcp47_language_tag(tag))
            .ok_or_else(|| failure(2, "routeLocales values must be language tags"))?;
        if configured.is_some_and(|list| {
            !list
                .iter()
                .any(|item| item.as_str().map(str::trim) == Some(locale))
        }) {
            return Err(failure(
                2,
                "routeLocales value is outside the configured locales",
            ));
        }
        bindings.insert(path.as_str(), locale);
    }
    Ok(bindings)
}

#[cfg(test)]
mod tests {
    use super::{resolve_catalogs, resolve_locales, route_locale_bindings};
    use serde_json::json;
    use std::fs;

    #[test]
    fn route_locales_scope_discovered_catalogs_to_the_selected_app() {
        let app = tempfile::tempdir().expect("locale fixture");
        let external = tempfile::tempdir().expect("locale fixture");
        let messages = app.path().join("messages");
        fs::create_dir(&messages).expect("locale fixture");
        fs::write(external.path().join("de.json"), b"{}").expect("locale fixture");
        for tag in ["common", "schema", "en-US"] {
            fs::write(messages.join(format!("{tag}.json")), b"{}").expect("locale fixture");
        }
        fs::write(messages.join("zh.json"), b"[]").expect("locale fixture");
        let mut huge = b"{}".to_vec();
        huge.resize(2 * 1024 * 1024 + 1, b' ');
        fs::write(messages.join("pt.json"), huge).expect("locale fixture");
        std::os::unix::fs::symlink(external.path().join("de.json"), messages.join("de.json"))
            .expect("locale fixture");
        std::os::unix::fs::symlink(external.path(), app.path().join("locales"))
            .expect("locale fixture");
        let root = Some(app.path());
        assert_eq!(resolve_locales(&json!({}), root).0, ["en-US"]);
        let spec = json!({"localesDir":external.path()});
        assert!(resolve_locales(&spec, root).0.is_empty());
        assert_eq!(resolve_catalogs(&spec, root, false).0, ["de"]);
    }

    #[test]
    fn route_locales_reject_invalid_or_contradictory_declarations() {
        for value in [
            json!([]),
            json!({"//remote":"en"}),
            json!({"/x/../y":"en"}),
            json!({"/:lang":"en"}),
            json!({"/test\r":"en"}),
            json!({"/x":3}),
            json!({"/x":"en\n"}),
            json!({"/x":"ko"}),
        ] {
            let (code, error) =
                route_locale_bindings(&json!({"locales":["en"],"routeLocales":value}))
                    .expect_err("invalid route locale");
            assert_eq!(code, 2);
            assert!(
                error["reason"]
                    .as_str()
                    .expect("locale fixture")
                    .contains("routeLocales")
            );
        }
    }
}
