//! Reads the source model of an archive into one card per screen.

use super::{
    Archive,
    card::{Card, place},
    controls::Choice,
    kept_model::KeptModel,
    node_facts::NodeFacts,
};
use dui_core::source_model::{
    Component, EdgeKind, EdgeTarget, ItemSchema, ModelError, Screen, SourceModel, shares_styles,
    unshare_styles,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, rc::Rc};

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
        crate::stages::work(|| {
            crate::stages::begin();
            let (model, layout) = crate::server_layout::parted(text);
            let layout = layout.and_then(|text| {
                serde_json::from_str(text)
                    .map_err(|error| {
                        crate::server_layout::say(&format!("GEOMETRY unread: {error}"))
                    })
                    .ok()
            });
            crate::stages::mark("read the sent layout");
            let mut archive = Self::read_model(model)?;
            if let (Some(layout), [card]) = (layout, &mut archive.cards[..]) {
                card.sent = Some((card.chosen(), Rc::new(layout)));
            }
            crate::stages::mark("read the model");
            crate::stages::say("read");
            Ok(archive)
        })
    }

    fn read_model(text: &str) -> Result<Self, String> {
        // What dui wrote with shared styles is the canonical form of the model already.
        let mut shared = shares_styles(text)
            .then(|| serde_json::from_str(text).map_err(|error| error.to_string()))
            .transpose()?
            .map(unshare_styles)
            .transpose()?;
        let mut model = match &shared {
            Some(document) => SourceModel::from_document(document),
            None => SourceModel::from_json(text),
        }
        .map_err(first_error)?;
        let (edges, present_edges) = screen_links(&model);
        let item_schemas = Rc::new(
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
        let values = shared
            .as_mut()
            .map(|document| component_values(document["components"].take()))
            .unwrap_or_default();
        let document = Document {
            metadata: Rc::new(match shared {
                Some(document) => without_screens(document),
                None => shared_metadata(model)?,
            }),
            item_schemas,
            kept: (!values.is_empty())
                .then(|| KeptModel::new(text).map(Rc::new))
                .flatten(),
            values,
        };
        let mut archive = Self {
            cards: document.cards(&screens, components)?,
            edges,
            present_edges,
            ..Self::default()
        };
        archive.link_declared_overlays();
        Ok(archive)
    }
}

/// Links between screens, as pairs of card positions.
type Links = Vec<(usize, usize)>;

/// All links between the screens of a model, and those that present a screen.
fn screen_links(model: &SourceModel) -> (Links, Links) {
    let position = |id: &str| model.screens.iter().position(|screen| screen.id == id);
    let mut links = Vec::new();
    let mut presented = Vec::new();
    for entry in model.screen_edges() {
        let Some(edge) = model.edges.iter().find(|e| e.id == entry.edge) else {
            continue;
        };
        let EdgeTarget::Screen { screen } = &edge.to else {
            continue;
        };
        let (Some(from), Some(to)) = (position(&entry.from), position(screen)) else {
            continue;
        };
        links.push((from, to));
        match edge.kind {
            EdgeKind::Present => presented.push((from, to)),
            EdgeKind::Link | EdgeKind::Navigate => {}
        }
    }
    (links, presented)
}

/// A model without its screens, which every card of the model shares.
fn shared_metadata(mut model: SourceModel) -> Result<Value, String> {
    model.edges.clear();
    let metadata = serde_json::to_value(&model).map_err(|e| e.to_string())?;
    Ok(without_screens(metadata))
}

pub(super) fn without_screens(mut document: Value) -> Value {
    for key in ["components", "screens", "edges"] {
        document[key] = json!([]);
    }
    document
}

fn component_values(components: Value) -> BTreeMap<String, Rc<Value>> {
    let Value::Array(components) = components else {
        return BTreeMap::new();
    };
    components
        .into_iter()
        .filter_map(|component| Some((component["id"].as_str()?.to_owned(), Rc::new(component))))
        .collect()
}

fn first_error(errors: Vec<ModelError>) -> String {
    errors
        .first()
        .map(|e| format!("{} {}", e.pointer, e.message))
        .unwrap_or_else(|| "Invalid archive".into())
}

/// What every card of one model shares.
struct Document {
    metadata: Rc<Value>,
    item_schemas: Rc<BTreeMap<String, ItemSchema>>,
    /// The components as the text had them, when it was canonical.
    values: BTreeMap<String, Rc<Value>>,
    /// The whole model again, for cards that give theirs up once they are drawn.
    kept: Option<Rc<KeptModel>>,
}

impl Document {
    fn cards(&self, screens: &[Screen], components: Vec<Component>) -> Result<Vec<Card>, String> {
        // Release each typed tree after its last screen has been converted.
        let mut remaining = BTreeMap::new();
        for screen in screens {
            *remaining.entry(&screen.component).or_insert(0usize) += 1;
        }
        let mut components: BTreeMap<String, Component> =
            components.into_iter().map(|c| (c.id.clone(), c)).collect();
        let mut cards = Vec::with_capacity(screens.len());
        for screen in screens {
            let component = components
                .get(&screen.component)
                .ok_or("Missing screen component")?;
            cards.push(self.card(screen, component)?);
            if let Some(count) = remaining.get_mut(&screen.component) {
                *count -= 1;
                if *count == 0 {
                    components.remove(&screen.component);
                }
            }
        }
        Ok(cards)
    }

    fn card(&self, screen: &Screen, component: &Component) -> Result<Card, String> {
        let facts = NodeFacts::of(component, &self.item_schemas);
        let slots = &component.slots;
        let choices = slots
            .iter()
            .filter_map(|slot| {
                let values = facts
                    .branch_values
                    .get(&slot.id)
                    .map_or(&[][..], Vec::as_slice);
                Choice::new(slot, values, &facts.outlet_slots)
            })
            .collect();
        let route = screen.route.as_ref().or(screen.route_template.as_ref());
        // The file of the page itself says more than the route that names it.
        let source = [&component.location, &screen.location]
            .into_iter()
            .find_map(|at| place(&at.file, at.line.into(), at.column.into()));
        Ok(Card {
            metadata: self.metadata.clone(),
            item_schemas: self.item_schemas.clone(),
            choices,
            lists: facts.lists,
            component: match self.values.get(&component.id) {
                Some(value) => Rc::clone(value),
                None => Rc::new(serde_json::to_value(component).map_err(|e| e.to_string())?),
            },
            kept: self.kept.clone(),
            slot_ids: slots.iter().map(|s| s.id.clone()).collect(),
            slot_names: slots
                .iter()
                .map(|s| (s.id.clone(), s.name.clone()))
                .collect(),
            ends_at: screen.ends_at.clone(),
            shown_state: screen.shown_state.clone(),
            ..Card::undrawn(
                screen.id.clone(),
                screen.name.clone(),
                route.unwrap_or(&screen.name).clone(),
                source,
                "Awaiting layout".into(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_that_ends_elsewhere_points_to_the_screen_there() {
        let mut model: Value =
            serde_json::from_str(include_str!("../../../fixtures/basic.json")).expect("model");
        let screen = model["screens"][0].clone();
        let named = |id: &str, route: &str| {
            let mut screen = screen.clone();
            screen["id"] = json!(id);
            screen["route"] = json!(route);
            screen
        };
        let mut start = named("route:/a", "/a");
        start["endsAt"] = json!("/b");
        let mut lost = named("route:/c", "/c");
        lost["endsAt"] = json!("/errors/404");
        model["screens"] = json!([start, named("route:/b", "/b"), lost]);
        model["edges"] = json!([]);
        let mut archive = Archive::read(&model.to_string()).expect("archive");
        assert_eq!(archive.ends(), [(0, 1)]);
        assert_eq!(archive.cards[2].ends_at(), Some("/errors/404"));
        // The next picture of the screen decides.
        model["screens"][0]
            .as_object_mut()
            .expect("screen")
            .remove("endsAt");
        let stays = Archive::read(&model.to_string());
        archive
            .replace_picture("route:/a", stays.expect("archive"))
            .expect("picture");
        assert!(archive.ends().is_empty());
    }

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

    #[test]
    fn a_screen_names_the_developers_file_or_none() {
        let text = include_str!("../../../fixtures/basic.json");
        let mut model: Value = serde_json::from_str(text).expect("a model");
        let known = Archive::read(text).expect("cards").cards[0].source.clone();
        assert!(known.is_some_and(|place| place.contains(':')));
        // Regression: the inspector named the record of the executed page, which is dui's own.
        let record = "browserless-dom.json";
        let mut file = model["files"][0].clone();
        file["path"] = json!(record);
        model["files"] = json!([file]);
        let renamed = |at: &mut Value| at["file"] = json!(record);
        fn places(value: &mut Value, change: &impl Fn(&mut Value)) {
            match value {
                Value::Object(fields) => {
                    for (name, field) in fields {
                        if name == "location" && field.is_object() {
                            change(field);
                        }
                        places(field, change);
                    }
                }
                Value::Array(items) => items.iter_mut().for_each(|item| places(item, change)),
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
            }
        }
        places(&mut model, &renamed);
        let cards = Archive::read(&model.to_string()).expect("cards").cards;
        assert_eq!(cards[0].source, None);
    }
}
