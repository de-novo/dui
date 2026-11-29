//! Validate, deduplicate, and format source-proven native navigation edges and unresolved reasons.
use dui_core::model::ScreenId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};

pub(crate) type ScreenKey = (String, String, String, Option<u32>);

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScreenRef {
    pub(crate) path: String,
    pub(crate) name: String,
    pub(crate) source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) line: Option<NonZeroU32>,
}

impl ScreenRef {
    pub(crate) fn key(&self) -> ScreenKey {
        (
            self.path.clone(),
            self.name.clone(),
            self.source.clone(),
            self.line.map(NonZeroU32::get),
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NavigationKind {
    Link,
    Navigate,
    Present,
    Redirect,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawEdge {
    pub(crate) from: ScreenRef,
    pub(crate) to: ScreenRef,
    pub(crate) navigation_kind: NavigationKind,
    pub(crate) source: String,
    pub(crate) line: NonZeroU32,
    pub(crate) call: String,
    pub(crate) target: String,
    #[serde(default)]
    pub(crate) condition: Option<String>,
    #[serde(default)]
    pub(crate) via: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawUnresolvedEdge {
    #[serde(default)]
    pub(crate) from: Option<ScreenRef>,
    pub(crate) navigation_kind: NavigationKind,
    pub(crate) source: String,
    pub(crate) line: NonZeroU32,
    pub(crate) call: String,
    pub(crate) reason: String,
    pub(crate) detail: String,
    #[serde(default)]
    pub(crate) target: Option<String>,
    #[serde(default)]
    pub(crate) candidates: Vec<ScreenRef>,
    #[serde(default)]
    pub(crate) condition: Option<String>,
    #[serde(default)]
    pub(crate) via: Vec<String>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct EvidenceRecord {
    source: String,
    line: u32,
    call: String,
    navigation_kind: NavigationKind,
    target: String,
    condition: Option<String>,
    via: Vec<String>,
}

impl EvidenceRecord {
    fn to_json(&self) -> Value {
        let mut obj = json!({
            "source": self.source,
            "line": self.line,
            "call": self.call,
            "navigationKind": self.navigation_kind,
            "target": self.target,
        });
        if let Some(condition) = &self.condition {
            obj["condition"] = json!(condition);
        }
        if !self.via.is_empty() {
            obj["via"] = json!(self.via);
        }
        obj
    }
}

pub(crate) struct CompiledRelations {
    pub(crate) edges: Vec<Value>,
    pub(crate) unresolved: Vec<Value>,
    pub(crate) evidence_sources: BTreeSet<String>,
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct UnresolvedKey {
    source: String,
    line: u32,
    reason: String,
    from: Option<String>,
    call: String,
    target: Option<String>,
    detail: String,
}

fn is_project_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn format_selector(primary: &EvidenceRecord, total: usize) -> String {
    if total > 1 {
        format!(
            "{}:{} · {} (+{} more)",
            primary.source,
            primary.line,
            primary.call,
            total - 1
        )
    } else {
        format!("{}:{} · {}", primary.source, primary.line, primary.call)
    }
}

/// Resolve adapter-emitted navigation edges strictly against declared screen IDs.
/// Unmatched endpoints and invalid evidence are demoted to unresolved relations rather than guessed.
pub(crate) fn compile(
    screen_ids: &BTreeMap<ScreenKey, ScreenId>,
    raw_edges: &[RawEdge],
    raw_unresolved: &[RawUnresolvedEdge],
) -> CompiledRelations {
    let mut grouped: BTreeMap<(ScreenId, ScreenId), BTreeSet<EvidenceRecord>> = BTreeMap::new();
    let mut unresolved_map: BTreeMap<UnresolvedKey, Value> = BTreeMap::new();
    let mut evidence_sources = BTreeSet::new();

    for raw in raw_edges {
        let from_id = screen_ids.get(&raw.from.key()).cloned();
        let to_id = screen_ids.get(&raw.to.key()).cloned();
        let call = raw.call.trim();
        let target = raw.target.trim();
        let valid_evidence =
            is_project_relative(&raw.source) && !call.is_empty() && !target.is_empty();
        if let (Some(from_id), Some(to_id), true) = (&from_id, &to_id, valid_evidence) {
            evidence_sources.insert(raw.source.clone());
            let record = EvidenceRecord {
                source: raw.source.clone(),
                line: raw.line.get(),
                call: call.to_owned(),
                navigation_kind: raw.navigation_kind,
                target: target.to_owned(),
                condition: raw
                    .condition
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned),
                via: raw.via.clone(),
            };
            grouped
                .entry((from_id.clone(), to_id.clone()))
                .or_default()
                .insert(record);
        } else {
            let reason = if !valid_evidence {
                "invalid-evidence"
            } else {
                "unresolved-endpoint"
            };
            let detail = if !valid_evidence {
                format!(
                    "Navigation evidence at `{}:{}` is incomplete or outside the project.",
                    raw.source, raw.line
                )
            } else {
                format!(
                    "Navigation from `{}` to `{}` does not match declared screen endpoints.",
                    raw.from.path, raw.to.path
                )
            };
            let from_str = from_id.as_ref().map(|id| id.as_str().to_owned());
            let key = UnresolvedKey {
                source: raw.source.clone(),
                line: raw.line.get(),
                reason: reason.to_owned(),
                from: from_str.clone(),
                call: call.to_owned(),
                target: (!target.is_empty()).then(|| target.to_owned()),
                detail: detail.clone(),
            };
            let mut entry = json!({
                "navigationKind": raw.navigation_kind,
                "source": raw.source,
                "line": raw.line.get(),
                "call": call,
                "reason": reason,
                "detail": detail,
            });
            if let Some(id) = from_str {
                entry["from"] = json!(id);
            }
            if !target.is_empty() {
                entry["target"] = json!(target);
            }
            if let Some(condition) = &raw.condition
                && !condition.trim().is_empty()
            {
                entry["condition"] = json!(condition.trim());
            }
            if !raw.via.is_empty() {
                entry["via"] = json!(raw.via);
            }
            unresolved_map.entry(key).or_insert(entry);
        }
    }

    for raw in raw_unresolved {
        let from_str = raw
            .from
            .as_ref()
            .and_then(|r| screen_ids.get(&r.key()))
            .map(|id| id.as_str().to_owned());
        let call = raw.call.trim().to_owned();
        let reason = raw.reason.trim().to_owned();
        let detail = raw.detail.trim().to_owned();
        if !is_project_relative(&raw.source) || reason.is_empty() {
            continue;
        }
        let target = raw
            .target
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let key = UnresolvedKey {
            source: raw.source.clone(),
            line: raw.line.get(),
            reason: reason.clone(),
            from: from_str.clone(),
            call: call.clone(),
            target: target.clone(),
            detail: detail.clone(),
        };
        let mut entry = json!({
            "navigationKind": raw.navigation_kind,
            "source": raw.source,
            "line": raw.line.get(),
            "call": call,
            "reason": reason,
            "detail": detail,
        });
        if let Some(id) = from_str {
            entry["from"] = json!(id);
        }
        if let Some(target) = target {
            entry["target"] = json!(target);
        }
        if !raw.candidates.is_empty() {
            let mut sorted = raw.candidates.clone();
            sorted.sort();
            sorted.dedup();
            let candidates: Vec<Value> = sorted
                .into_iter()
                .map(|c| {
                    let mut item = json!({
                        "path": c.path,
                        "name": c.name,
                        "source": c.source,
                    });
                    if let Some(line) = c.line {
                        item["line"] = json!(line.get());
                    }
                    if let Some(id) = screen_ids.get(&c.key()) {
                        item["id"] = json!(id);
                    }
                    item
                })
                .collect();
            entry["candidates"] = json!(candidates);
        }
        if let Some(condition) = &raw.condition
            && !condition.trim().is_empty()
        {
            entry["condition"] = json!(condition.trim());
        }
        if !raw.via.is_empty() {
            entry["via"] = json!(raw.via);
        }
        unresolved_map.entry(key).or_insert(entry);
    }

    let mut edges = Vec::with_capacity(grouped.len());
    for ((source, target), records) in grouped {
        let Some(primary) = records.iter().next() else {
            continue;
        };
        let evidence: Vec<Value> = records.iter().map(EvidenceRecord::to_json).collect();
        let selector = format_selector(primary, evidence.len());
        edges.push(json!({
            "source": source,
            "target": target,
            "kind": "linksTo",
            "origin": "syntax",
            "provenance": "extracted",
            "navigationKind": primary.navigation_kind,
            "location": { "file": primary.source, "line": primary.line },
            "selector": selector,
            "evidence": evidence,
        }));
    }

    CompiledRelations {
        edges,
        unresolved: unresolved_map.into_values().collect(),
        evidence_sources,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::model::{Screen, ScreenOrigin, capture::NativeSource};

    fn make_screen(path: &str, name: &str, source: &str, line: u32) -> (ScreenRef, ScreenId) {
        let line = NonZeroU32::new(line).expect("non-zero line");
        let declaration = NativeSource {
            name: name.to_owned(),
            source: source.to_owned(),
            line: Some(line),
            project_scope: None,
            condition: None,
            dynamic: false,
        };
        let screen = Screen::new(path, ScreenOrigin::Native { declaration }).expect("screen");
        (
            ScreenRef {
                path: path.to_owned(),
                name: name.to_owned(),
                source: source.to_owned(),
                line: Some(line),
            },
            screen.id().clone(),
        )
    }

    #[test]
    fn deduplicates_pair_edges_while_retaining_all_evidence_and_unresolved_reasons() {
        let (home_ref, home_id) = make_screen("/", "Home", "src/Stack.tsx", 10);
        let (settings_ref, settings_id) = make_screen("/settings", "Settings", "src/Stack.tsx", 20);
        let (ghost_ref, _) = make_screen("/ghost", "Ghost", "src/Stack.tsx", 99);
        let mut screen_ids = BTreeMap::new();
        screen_ids.insert(home_ref.key(), home_id.clone());
        screen_ids.insert(settings_ref.key(), settings_id.clone());

        let raw_edges = vec![
            RawEdge {
                from: home_ref.clone(),
                to: settings_ref.clone(),
                navigation_kind: NavigationKind::Navigate,
                source: "src/Home.tsx".into(),
                line: NonZeroU32::new(14).expect("line"),
                call: "navigation.navigate(\"Settings\")".into(),
                target: "Settings".into(),
                condition: None,
                via: vec![],
            },
            RawEdge {
                from: home_ref.clone(),
                to: settings_ref.clone(),
                navigation_kind: NavigationKind::Link,
                source: "src/Header.tsx".into(),
                line: NonZeroU32::new(8).expect("line"),
                call: "<Link screen=\"Settings\" />".into(),
                target: "Settings".into(),
                condition: Some("signedIn".into()),
                via: vec!["Header".into()],
            },
            // Unmatched endpoint must be demoted to unresolved rather than emitted.
            RawEdge {
                from: home_ref.clone(),
                to: ghost_ref,
                navigation_kind: NavigationKind::Navigate,
                source: "src/Home.tsx".into(),
                line: NonZeroU32::new(30).expect("line"),
                call: "navigation.navigate(\"Ghost\")".into(),
                target: "Ghost".into(),
                condition: None,
                via: vec![],
            },
        ];
        let raw_unresolved = vec![RawUnresolvedEdge {
            from: Some(home_ref.clone()),
            navigation_kind: NavigationKind::Navigate,
            source: "src/Home.tsx".into(),
            line: NonZeroU32::new(22).expect("line"),
            call: "navigation.navigate(target)".into(),
            reason: "dynamic-target".into(),
            detail: "Navigation target `target` cannot be statically resolved.".into(),
            target: None,
            candidates: vec![],
            condition: None,
            via: vec![],
        }];

        let compiled = compile(&screen_ids, &raw_edges, &raw_unresolved);
        assert_eq!(compiled.edges.len(), 1);
        let edge = &compiled.edges[0];
        assert_eq!(edge["source"], home_id.as_str());
        assert_eq!(edge["target"], settings_id.as_str());
        assert_eq!(edge["kind"], "linksTo");
        assert_eq!(edge["provenance"], "extracted");
        assert_eq!(edge["evidence"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            edge["selector"],
            "src/Header.tsx:8 · <Link screen=\"Settings\" /> (+1 more)"
        );
        assert_eq!(compiled.unresolved.len(), 2);
        assert!(
            compiled
                .unresolved
                .iter()
                .any(|u| u["reason"] == "dynamic-target" && u["from"] == home_id.as_str())
        );
        assert!(
            compiled
                .unresolved
                .iter()
                .any(|u| u["reason"] == "unresolved-endpoint" && u["target"] == "Ghost")
        );
        assert!(compiled.evidence_sources.contains("src/Home.tsx"));
        assert!(compiled.evidence_sources.contains("src/Header.tsx"));
    }
}
