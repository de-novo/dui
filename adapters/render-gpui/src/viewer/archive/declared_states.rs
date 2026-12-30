//! Gives each card its slot states and, on a local build, its execution states.

use super::{
    Archive, Card,
    controls::DeclaredState,
    source_inputs::{OmittedVariant, SourceInputState, SourceInputTruncation, SourceInputs},
};
use std::collections::{BTreeMap, BTreeSet};

impl Archive {
    /// A local build can run named environments even on screens without slots.
    pub(in crate::viewer) fn enable_local_build(&mut self) {
        if self.local_build {
            // Reopening a cached project starts a new live session. No
            // picture or first-paint marker belongs to the new selection.
            self.restore_previews();
            return;
        }
        self.local_build = true;
        if let Some(inputs) = &self.unread.inputs {
            for card in &mut self.cards {
                card.attach_source_inputs(inputs, true);
            }
        }
    }

    pub fn attach_source_inputs(&mut self, inputs: &SourceInputs) {
        self.source_inputs_truncation = inputs.truncation.clone();
        for card in &mut self.cards {
            card.attach_source_inputs(inputs, self.local_build);
        }
        self.unread.inputs = Some(inputs.clone());
    }
}

impl Card {
    pub(super) fn attach_source_inputs(&mut self, inputs: &SourceInputs, local_build: bool) {
        self.state_truncation = None;
        self.default_state.clone_from(&inputs.default_state);
        if self.slot_ids.is_empty() && !local_build {
            return;
        }
        self.state_truncation = inputs
            .truncation
            .as_ref()
            .and_then(|truncation| card_truncation(truncation, &self.slot_ids));
        if let Some(states) = card_states(inputs, &self.slot_ids, local_build) {
            self.states = states;
            self.select_state(0);
        }
    }
}

/// The part of a truncation that concerns the slots of one card.
fn card_truncation(
    truncation: &SourceInputTruncation,
    slot_ids: &BTreeSet<String>,
) -> Option<SourceInputTruncation> {
    let omitted: Vec<OmittedVariant> = truncation
        .omitted
        .iter()
        .filter(|entry| slot_ids.contains(&entry.slot))
        .cloned()
        .collect();
    (!omitted.is_empty()).then(|| SourceInputTruncation {
        message: truncation.message.clone(),
        kept_count: truncation.kept_count,
        omitted_count: omitted.len(),
        omitted_unlisted_count: truncation.omitted_unlisted_count,
        omitted,
    })
}

/// The states that touch one card's slots: the default one first, then the declared, measured and
/// mock ones. `None` when there is nothing to switch to.
fn card_states(
    inputs: &SourceInputs,
    slot_ids: &BTreeSet<String>,
    local_build: bool,
) -> Option<Vec<DeclaredState>> {
    let default_name = inputs.default_state.as_deref().unwrap_or("default");
    let mut default = None;
    let mut declared = Vec::new();
    let mut measured = Vec::new();
    let mut mocks = Vec::new();
    for (name, state) in &inputs.states {
        let Some(entry) = card_state(inputs, name, state, slot_ids, local_build) else {
            continue;
        };
        if name == default_name {
            default = Some(entry);
        } else if entry.is_measured {
            measured.push(entry);
        } else if entry.is_mock {
            mocks.push(entry);
        } else if name != "default" {
            declared.push(entry);
        }
    }
    if declared.is_empty() && measured.is_empty() && mocks.is_empty() {
        return None;
    }
    if default.is_none() && declared.is_empty() {
        default = Some(DeclaredState {
            id: default_name.to_owned(),
            label: default_name.to_owned(),
            is_measured: false,
            is_mock: false,
            slots: BTreeMap::new(),
            provenance: Vec::new(),
        });
    }
    let states = default.into_iter().chain(declared).chain(measured);
    Some(states.chain(mocks).collect())
}

/// One state with only the card's slots. A state that touches none of them does not concern the
/// card, unless it is the default.
fn card_state(
    inputs: &SourceInputs,
    name: &str,
    state: &SourceInputState,
    slot_ids: &BTreeSet<String>,
    local_build: bool,
) -> Option<DeclaredState> {
    let is_default = name == "default" || Some(name) == inputs.default_state.as_deref();
    let touches = state.slots.keys().any(|slot| slot_ids.contains(slot));
    if !(touches || is_default || (local_build && state.has_execution)) {
        return None;
    }
    let mut slots = inputs.resolve_slots(name);
    slots.retain(|slot, _| slot_ids.contains(slot));
    let provenance: Vec<String> = state
        .slot_provenance
        .iter()
        .filter(|(slot, _)| slot_ids.contains(*slot))
        .map(|(_, source)| source.clone())
        .collect();
    let is_mock = name.starts_with("mock:");
    let is_measured = is_mock
        && !name.starts_with("mock:combined-")
        && !provenance.is_empty()
        && provenance.iter().all(|p| p.starts_with("measured: "));
    Some(DeclaredState {
        id: name.to_owned(),
        label: name.strip_prefix("mock:").unwrap_or(name).replace('-', " "),
        is_measured,
        is_mock,
        slots,
        provenance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderEnv;
    use serde_json::json;

    #[test]
    fn reopening_a_cached_project_never_starts_with_the_previous_execution() {
        let text = include_str!("../../../fixtures/basic.json");
        let mut archive = Archive::read(text).expect("saved");
        archive.enable_local_build();
        let id = archive.cards[0].id().to_owned();
        let mut result = Archive::read(text).expect("executed");
        result.cards[0].ends_at = Some("/previous".to_owned());
        archive.replace_picture(&id, result).expect("swap");
        assert_eq!(archive.cards[0].ends_at(), Some("/previous"));

        // switch_project reactivates small archives without reloading them.
        archive.enable_local_build();
        assert_eq!(archive.cards[0].ends_at(), None);
    }

    #[test]
    fn only_local_builds_offer_slotless_environments_and_restore_the_preview() {
        let text = include_str!("../../../fixtures/basic.json");
        let mut archive = Archive::read(text).expect("saved");
        let id = archive.cards[0].id().to_owned();
        archive.cards[0].slot_ids.clear();
        let inputs = SourceInputs::from_value(&json!({
            "defaultState":"guest",
            "states":{
                "member":{"execution":{"storage":{"account":"Member"}}},
                "guest":{"execution":{"storage":{"account":"Guest"}}},
                "other":{"slots":{"elsewhere":true}},
                "empty":{}
            }
        }))
        .expect("inputs");
        archive.attach_source_inputs(&inputs);
        assert!(archive.cards[0].states.is_empty());
        archive.enable_local_build();
        assert_eq!(archive.cards[0].active_state_id(), Some("guest"));
        assert_eq!(archive.cards[0].states.len(), 2);
        let mut result = Archive::read(text).expect("result");
        result.cards[0].ends_at = Some("/member".to_owned());
        archive.replace_picture(&id, result).expect("swap");
        assert_eq!(archive.cards[0].ends_at(), Some("/member"));
        archive.restore_preview(0);
        let card = &mut archive.cards[0];
        assert_eq!(card.ends_at(), None);
        card.edited_inputs = true;
        assert!(!card.accepts_built_picture());
        card.select_state(1);
        assert_eq!(card.active_state_id(), Some("member"));
        assert!(card.accepts_built_picture());
        card.active_overlay = Some(0);
        assert!(!card.accepts_built_picture());
    }

    #[test]
    fn declared_states_and_branches_switch_and_never_invent_states() {
        let loc = json!({"file":"App.tsx","line":1,"column":1,"start":0,"end":1});
        let model = json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0.1.0"},
            "files": [{"path": "App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [
                {"id": "screen:about", "name": "About", "route": "/about", "component": "comp:about", "origin": "syntax", "location": loc},
                {"id": "screen:modal", "name": "Filter modal", "route": "/orders#overlay:filter", "component": "comp:modal", "origin": "syntax", "location": loc},
                {"id": "screen:orders", "name": "Orders", "route": "/orders", "component": "comp:orders", "origin": "syntax", "location": loc}
            ],
            "components": [
                {
                    "id": "comp:about",
                    "name": "About",
                    "location": loc,
                    "root": {"kind": "element", "id": "node:about", "tag": "div", "role": "container", "location": loc}
                },
                {
                    "id": "comp:modal",
                    "name": "Filter modal",
                    "location": loc,
                    "root": {"kind": "element", "id": "node:modal", "tag": "dialog", "role": "container", "location": loc}
                },
                {
                    "id": "comp:orders",
                    "name": "Orders",
                    "location": loc,
                    "slots": [
                        {
                            "id": "slot:status",
                            "name": "status",
                            "kind": "local",
                            "type": {"kind": "unknown", "text": "\"ready\" | \"empty\""},
                            "initial": {"kind": "literal", "value": "ready"},
                            "origin": "syntax",
                            "location": loc
                        }
                    ],
                    "root": {
                        "kind": "element",
                        "id": "node:root",
                        "tag": "div",
                        "role": "container",
                        "location": loc,
                        "children": [
                            {
                                "kind": "branch",
                                "id": "node:branch",
                                "on": {"kind": "slot", "slot": "slot:status"},
                                "location": loc,
                                "arms": [
                                    {"when": {"equals": "ready"}, "children": [{"kind": "text", "id": "t:ready", "parts": [{"kind": "literal", "value": "Ready list"}], "location": loc}]},
                                    {"when": {"equals": "empty"}, "children": [{"kind": "text", "id": "t:empty", "parts": [{"kind": "literal", "value": "Empty list"}], "location": loc}]}
                                ]
                            }
                        ]
                    }
                }
            ],
            "edges": [
                {"id": "edge:present", "from": "node:root", "kind": "present", "to": {"kind": "screen", "screen": "screen:modal"}, "origin": "syntax", "location": loc}
            ]
        });
        let mut archive = Archive::read(&model.to_string()).expect("archive");
        let inputs = SourceInputs::parse(
            r#"{
              "defaultState": "default",
              "states": {
                "default": {"slots": {"slot:status": "ready"}},
                "empty": {"slots": {"slot:status": "empty"}}
              }
            }"#,
        )
        .expect("inputs");
        archive.attach_source_inputs(&inputs);
        let env = RenderEnv::default();

        // About (index 0) has no declared states, slots, or overlays — none invented!
        assert!(!archive.cards[0].has_controls());
        assert!(archive.cards[0].states.is_empty());
        assert!(archive.cards[0].overlays.is_empty());

        // Orders (index 2) has declared states, slot choices, and declared overlay.
        assert_eq!(archive.cards[2].states.len(), 2);
        assert_eq!(archive.cards[2].choices.len(), 1);
        assert_eq!(archive.cards[2].overlays.len(), 1);
        assert_eq!(archive.cards[2].overlays[0].name, "Filter modal");

        // Switching declared state rewrites the branch arm deterministically.
        let before = archive.cards[2].model(&env);
        assert_eq!(
            before.pointer("/components/0/root/children/0/children/0/parts/0/value"),
            Some(&json!("Ready list"))
        );
        archive.cards[2].cycle_state();
        assert_eq!(archive.cards[2].active_state_label(), Some("empty"));
        let after = archive.cards[2].model(&env);
        assert_eq!(
            after.pointer("/components/0/root/children/0/children/0/parts/0/value"),
            Some(&json!("Empty list"))
        );

        // Activating declared overlay composites the declared modal over the screen.
        archive.cards[2].cycle_overlay();
        assert_eq!(archive.cards[2].active_overlay_name(), Some("Filter modal"));
        let overlaid = archive.cards[2].model(&env);
        assert_eq!(
            overlaid.pointer("/components/0/root/id"),
            Some(&json!("dui:overlay-host"))
        );
        assert_eq!(
            overlaid.pointer("/components/0/root/children/1/children/0/id"),
            Some(&json!("node:modal"))
        );
    }

    #[test]
    fn source_inputs_orders_declared_measured_mocks_and_surfaces_truncation() {
        let loc = json!({"file":"App.tsx","line":1,"column":1,"start":0,"end":1});
        let model = json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0.1.0"},
            "files": [{"path": "App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [
                {"id": "screen:list", "name": "List", "route": "/list", "component": "comp:list", "origin": "syntax", "location": loc}
            ],
            "components": [
                {
                    "id": "comp:list",
                    "name": "List",
                    "location": loc,
                    "slots": [
                        {
                            "id": "slot:alpha",
                            "name": "alpha",
                            "kind": "external",
                            "type": {"kind": "boolean"},
                            "origin": "syntax",
                            "location": loc
                        },
                        {
                            "id": "slot:zetaWidth",
                            "name": "zetaWidth",
                            "kind": "external",
                            "type": {"kind": "enum", "values": ["wide", "mobile"]},
                            "origin": "syntax",
                            "location": loc
                        },
                        {
                            "id": "slot:status",
                            "name": "status",
                            "kind": "local",
                            "type": {"kind": "string"},
                            "origin": "syntax",
                            "location": loc
                        }
                    ],
                    "root": {"kind": "element", "id": "node:root", "tag": "div", "role": "container", "location": loc}
                }
            ]
        });
        let mut archive = Archive::read(&model.to_string()).expect("archive");
        let inputs = SourceInputs::parse(
            r#"{
              "defaultState": "review",
              "states": {
                "default": {"slots": {"slot:status": "init"}},
                "review": {"slots": {"slot:status": "reviewed"}},
                "empty": {"slots": {"slot:status": "empty"}},
                "mock:List.alpha-true": {
                  "slots": {"slot:alpha": true},
                  "provenance": {"slots": {"slot:alpha": "mock: type boolean at App.tsx:1"}}
                },
                "mock:List.zetaWidth-mobile": {
                  "slots": {"slot:zetaWidth": "mobile"},
                  "provenance": {"slots": {"slot:zetaWidth": "measured: type PanelWidth at App.tsx:1"}}
                }
              },
              "diagnostics": {
                "truncated": true,
                "code": "generated-state-budget-exceeded",
                "message": "2 generated state variants omitted due to bounded state budget (2/4 kept)",
                "counts": {
                  "generatedKept": 2,
                  "generatedOmitted": 2
                },
                "omitted": [
                  {
                    "state": "mock:List.alpha-false",
                    "slot": "slot:alpha",
                    "component": "comp:list",
                    "category": "mock-legacy",
                    "reason": "mock-budget-exceeded"
                  },
                  {
                    "state": "mock:Other.hidden-value",
                    "slot": "slot:other",
                    "component": "comp:other",
                    "category": "mock-legacy",
                    "reason": "mock-budget-exceeded"
                  }
                ],
                "omittedUnlistedCount": 0
              }
            }"#,
        )
        .expect("inputs");
        archive.attach_source_inputs(&inputs);

        let card = &archive.cards[0];
        let ids: Vec<&str> = card.states.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "review",
                "empty",
                "mock:List.zetaWidth-mobile",
                "mock:List.alpha-true"
            ],
            "state picker must order declared -> measured controls -> ordinary mocks"
        );
        assert!(card.states[2].is_measured);
        assert!(!card.states[3].is_measured);
        assert!(card.states[3].is_mock);

        let card_trunc = card
            .state_truncation
            .as_ref()
            .expect("card-scoped truncation notice");
        assert_eq!(card_trunc.omitted_count, 1);
        assert_eq!(card_trunc.omitted[0].state, "mock:List.alpha-false");

        let archive_trunc = archive
            .source_inputs_truncation
            .as_ref()
            .expect("archive truncation notice");
        assert_eq!(archive_trunc.omitted_count, 2);
    }
}
