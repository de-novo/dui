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

/// The trimmed text, unless nothing is left.
fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// A navigation that names no declared screen, with the reason.
struct UnresolvedEdge<'a> {
    key: UnresolvedKey,
    navigation_kind: NavigationKind,
    candidates: Vec<Value>,
    condition: Option<&'a str>,
    via: &'a [String],
}

impl UnresolvedEdge<'_> {
    fn into_entry(self) -> (UnresolvedKey, Value) {
        let key = self.key;
        let mut entry = json!({
            "navigationKind": self.navigation_kind,
            "source": key.source,
            "line": key.line,
            "call": key.call,
            "reason": key.reason,
            "detail": key.detail,
        });
        if let Some(id) = &key.from {
            entry["from"] = json!(id);
        }
        if let Some(target) = &key.target {
            entry["target"] = json!(target);
        }
        if !self.candidates.is_empty() {
            entry["candidates"] = json!(self.candidates);
        }
        if let Some(condition) = non_empty(self.condition) {
            entry["condition"] = json!(condition);
        }
        if !self.via.is_empty() {
            entry["via"] = json!(self.via);
        }
        (key, entry)
    }
}

type ScreenIds = BTreeMap<ScreenKey, ScreenId>;

/// The endpoints and the evidence of an edge, or why it has none.
fn resolve_edge<'a>(
    screen_ids: &ScreenIds,
    raw: &'a RawEdge,
) -> Result<((ScreenId, ScreenId), EvidenceRecord), Box<UnresolvedEdge<'a>>> {
    let from = screen_ids.get(&raw.from.key());
    let to = screen_ids.get(&raw.to.key());
    let call = raw.call.trim();
    let target = raw.target.trim();
    let valid_evidence = is_project_relative(&raw.source) && !call.is_empty() && !target.is_empty();
    if let (Some(from), Some(to), true) = (from, to, valid_evidence) {
        let record = EvidenceRecord {
            source: raw.source.clone(),
            line: raw.line.get(),
            call: call.to_owned(),
            navigation_kind: raw.navigation_kind,
            target: target.to_owned(),
            condition: non_empty(raw.condition.as_deref()),
            via: raw.via.clone(),
        };
        return Ok(((from.clone(), to.clone()), record));
    }
    let (reason, detail) = if valid_evidence {
        (
            "unresolved-endpoint",
            format!(
                "Navigation from `{}` to `{}` does not match declared screen endpoints.",
                raw.from.path, raw.to.path
            ),
        )
    } else {
        (
            "invalid-evidence",
            format!(
                "Navigation evidence at `{}:{}` is incomplete or outside the project.",
                raw.source, raw.line
            ),
        )
    };
    Err(Box::new(UnresolvedEdge {
        key: UnresolvedKey {
            source: raw.source.clone(),
            line: raw.line.get(),
            reason: reason.to_owned(),
            from: from.map(|id| id.as_str().to_owned()),
            call: call.to_owned(),
            target: non_empty(Some(target)),
            detail,
        },
        navigation_kind: raw.navigation_kind,
        candidates: Vec::new(),
        condition: raw.condition.as_deref(),
        via: &raw.via,
    }))
}

/// The screens an adapter could not choose between, in order.
fn candidate_screens(screen_ids: &ScreenIds, candidates: &[ScreenRef]) -> Vec<Value> {
    let candidates: BTreeSet<_> = candidates.iter().collect();
    candidates
        .into_iter()
        .map(|candidate| {
            let mut item = json!({
                "path": candidate.path,
                "name": candidate.name,
                "source": candidate.source,
            });
            if let Some(line) = candidate.line {
                item["line"] = json!(line.get());
            }
            if let Some(id) = screen_ids.get(&candidate.key()) {
                item["id"] = json!(id);
            }
            item
        })
        .collect()
}

/// An edge the adapter itself left open; without a reason or a project file it is dropped.
fn reported_unresolved<'a>(
    screen_ids: &ScreenIds,
    raw: &'a RawUnresolvedEdge,
) -> Option<UnresolvedEdge<'a>> {
    if !is_project_relative(&raw.source) {
        return None;
    }
    Some(UnresolvedEdge {
        key: UnresolvedKey {
            source: raw.source.clone(),
            line: raw.line.get(),
            reason: non_empty(Some(&raw.reason))?,
            from: raw
                .from
                .as_ref()
                .and_then(|from| screen_ids.get(&from.key()))
                .map(|id| id.as_str().to_owned()),
            call: raw.call.trim().to_owned(),
            target: non_empty(raw.target.as_deref()),
            detail: raw.detail.trim().to_owned(),
        },
        navigation_kind: raw.navigation_kind,
        candidates: candidate_screens(screen_ids, &raw.candidates),
        condition: raw.condition.as_deref(),
        via: &raw.via,
    })
}

/// Resolve adapter-emitted navigation edges strictly against declared screen IDs.
/// Unmatched endpoints and invalid evidence are demoted to unresolved relations rather than guessed.
pub(crate) fn compile(
    screen_ids: &ScreenIds,
    raw_edges: &[RawEdge],
    raw_unresolved: &[RawUnresolvedEdge],
) -> CompiledRelations {
    let mut grouped: BTreeMap<(ScreenId, ScreenId), BTreeSet<EvidenceRecord>> = BTreeMap::new();
    let mut unresolved = Vec::new();
    for raw in raw_edges {
        match resolve_edge(screen_ids, raw) {
            Ok((endpoints, record)) => {
                grouped.entry(endpoints).or_default().insert(record);
            }
            Err(edge) => unresolved.push(*edge),
        }
    }
    unresolved.extend(
        raw_unresolved
            .iter()
            .filter_map(|raw| reported_unresolved(screen_ids, raw)),
    );
    let mut unresolved_entries: BTreeMap<UnresolvedKey, Value> = BTreeMap::new();
    for (key, entry) in unresolved.into_iter().map(UnresolvedEdge::into_entry) {
        unresolved_entries.entry(key).or_insert(entry);
    }
    let evidence_sources = grouped
        .values()
        .flatten()
        .map(|record| record.source.clone())
        .collect();
    let edges = grouped
        .iter()
        .filter_map(|((source, target), records)| {
            let primary = records.first()?;
            let evidence: Vec<Value> = records.iter().map(EvidenceRecord::to_json).collect();
            Some(json!({
                "source": source,
                "target": target,
                "kind": "linksTo",
                "origin": "syntax",
                "provenance": "extracted",
                "navigationKind": primary.navigation_kind,
                "location": { "file": primary.source, "line": primary.line },
                "selector": format_selector(primary, evidence.len()),
                "evidence": evidence,
            }))
        })
        .collect();
    CompiledRelations {
        edges,
        unresolved: unresolved_entries.into_values().collect(),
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
