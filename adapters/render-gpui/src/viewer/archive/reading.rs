//! Reads the source model of an archive into one card per screen.

use super::{Archive, card::Card, controls::Choice, node_facts::collect_node_facts};
use crate::viewer::evidence::CommentList;
use dui_core::source_model::{EdgeKind, EdgeTarget, ItemSchema, SourceModel};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

impl Archive {
    pub(in crate::viewer) fn read_member(text: &str, path: &str) -> Result<Self, String> {
        let mut archive = Self::read(text)?;
        if let Some((dir, _)) = path.rsplit_once('/') {
            for card in &mut archive.cards {
                card.images.base = format!("{dir}/");
            }
        }
        Ok(archive)
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let mut model = SourceModel::from_json(text).map_err(|errors| {
            errors
                .first()
                .map(|e| format!("{} {}", e.pointer, e.message))
                .unwrap_or_else(|| "Invalid archive".into())
        })?;
        let mut edges = Vec::new();
        let mut present_edges = Vec::new();
        for entry in model.screen_edges() {
            let Some(edge) = model.edges.iter().find(|e| e.id == entry.edge) else {
                continue;
            };
            let Some(from) = model.screens.iter().position(|s| s.id == entry.from) else {
                continue;
            };
            let EdgeTarget::Screen { screen } = &edge.to else {
                continue;
            };
            let Some(to) = model.screens.iter().position(|s| s.id == *screen) else {
                continue;
            };
            edges.push((from, to));
            match edge.kind {
                EdgeKind::Present => present_edges.push((from, to)),
                EdgeKind::Link | EdgeKind::Navigate => {}
            }
        }
        let item_schemas: Rc<BTreeMap<String, ItemSchema>> = Rc::new(
            model
                .item_schemas
                .iter()
                .map(|schema| (schema.id.clone(), schema.clone()))
                .collect(),
        );
        // The adapter layout and style APIs both resolve the first component.
        // Share document facts and project only the current screen into that position.
        let screens = std::mem::take(&mut model.screens);
        let components = std::mem::take(&mut model.components);
        model.edges.clear();
        let mut metadata = serde_json::to_value(&model).map_err(|e| e.to_string())?;
        for key in ["components", "screens", "edges"] {
            metadata[key] = json!([]);
        }
        let metadata = Rc::new(metadata);
        drop(model);
        // Release each typed tree after its last screen has been converted.
        let mut remaining = BTreeMap::new();
        for screen in &screens {
            *remaining.entry(&screen.component).or_insert(0usize) += 1;
        }
        let mut components_by_id: BTreeMap<String, dui_core::source_model::Component> =
            components.into_iter().map(|c| (c.id.clone(), c)).collect();
        let mut cards = Vec::with_capacity(screens.len());
        for screen in &screens {
            let component = components_by_id
                .get(&screen.component)
                .ok_or("Missing screen component")?;
            let loc = &screen.location;
            let mut branch_vals = BTreeMap::new();
            let mut outlet_slots = BTreeSet::new();
            let mut lists = Vec::new();
            collect_node_facts(
                &component.root,
                &component.slots,
                &item_schemas,
                &mut branch_vals,
                &mut outlet_slots,
                &mut lists,
            );
            let slot_ids = component.slots.iter().map(|s| s.id.clone()).collect();
            let slot_names = component
                .slots
                .iter()
                .map(|s| (s.id.clone(), s.name.clone()))
                .collect();
            let choices = component
                .slots
                .iter()
                .filter_map(|slot| {
                    let vals = branch_vals.get(&slot.id).map_or(&[][..], Vec::as_slice);
                    Choice::new(slot, vals, &outlet_slots)
                })
                .collect();
            cards.push(Card {
                id: screen.id.clone(),
                metadata: metadata.clone(),
                images: Default::default(),
                item_schemas: item_schemas.clone(),
                name: screen.name.clone(),
                route: screen
                    .route
                    .clone()
                    .or_else(|| screen.route_template.clone())
                    .unwrap_or_else(|| screen.name.clone()),
                source: format!("{}:{}:{}", loc.file, loc.line, loc.column),
                states: vec![],
                active_state: 0,
                variants: BTreeMap::new(),
                state_truncation: None,
                overlays: vec![],
                active_overlay: None,
                choices,
                lists,
                component: Rc::new(serde_json::to_value(component).map_err(|e| e.to_string())?),
                frame: Err("Awaiting layout".into()),
                slot_ids,
                slot_names,
            });
            if let Some(count) = remaining.get_mut(&screen.component) {
                *count -= 1;
                if *count == 0 {
                    components_by_id.remove(&screen.component);
                }
            }
        }
        let mut archive = Self {
            cards,
            edges,
            present_edges,
            diff: None,
            comments: CommentList::default(),
            source_inputs_truncation: None,
            active_viewport: None,
            other_viewports: BTreeMap::new(),
            deferred: BTreeSet::new(),
        };
        archive.link_declared_overlays();
        Ok(archive)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_version_is_rejected() {
        assert!(
            Archive::read(
                &include_str!("../../../fixtures/basic.json")
                    .replace("\"schemaVersion\": 1", "\"schemaVersion\": 2")
            )
            .is_err()
        );
    }
}
