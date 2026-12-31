//! Reads the source model of an archive into one card per screen.

use super::{
    Archive,
    card::{Card, place},
    controls::Choice,
    kept_model::KeptModel,
    node_facts::NodeFacts,
};
use crate::viewer::links::ModelLinks;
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

    fn validated(text: &str) -> Result<(SourceModel, Option<Value>), String> {
        // What dui wrote with shared styles is the canonical form of the model already.
        let shared = shares_styles(text)
            .then(|| serde_json::from_str(text).map_err(|error| error.to_string()))
            .transpose()?
            .map(unshare_styles)
            .transpose()?;
        let model = match &shared {
            Some(document) => SourceModel::from_document(document),
            None => SourceModel::from_json(text),
        }
        .map_err(first_error)?;
        Ok((model, shared))
    }

    /// A native live picture draws from the document itself. Load the same siblings as the
    /// map, without building another set of cards or expanding the shared styles twice.
    pub async fn read_live_document(
        text: &str,
        mut read: impl AsyncFnMut(&str, usize) -> Option<Vec<u8>>,
    ) -> Result<(Vec<Screen>, Value), String> {
        // Drop the validated component trees before waiting for any sibling files.
        let (screens, shared) =
            Self::validated(text).map(|(model, shared)| (model.screens, shared))?;
        let mut document = match shared {
            Some(value) => value,
            None => serde_json::from_str(text).map_err(|error| error.to_string())?,
        };
        // Only screen components contribute files. The order also determines which images
        // can fit when the combined file budget is exhausted.
        let components = document.get_mut("components").map(Value::take);
        let by_id: BTreeMap<_, _> = components
            .as_ref()
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|value| Some((value["id"].as_str()?, value)))
            .collect();
        let shown = screens
            .iter()
            .map(|screen| {
                by_id
                    .get(screen.component.as_str())
                    .copied()
                    .ok_or("Missing screen component")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let fonts = Self::fonts_for(shown.iter().map(|&component| (&document, "", component)));
        let mut cache = Self::load_fonts(fonts, &mut read).await;
        for component in shown {
            crate::viewer::images::Images::default()
                .load(component, &mut cache, &mut read)
                .await;
        }
        if let Some(components) = components {
            document["components"] = components;
        }
        Ok((screens, document))
    }

    /// Resolve local face handles only in the transient copy used by this picture.
    pub fn read_with_fonts(
        text: &str,
        index: &Value,
        files: &[std::sync::Arc<[u8]>],
    ) -> Result<Self, String> {
        if files.is_empty() && index["unavailable"] != true {
            return Self::read(text);
        }
        let mut document: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut local = crate::page_fonts::local::LocalFaces::default();
        local.bind(&mut document, index, files);
        let mut archive = Self::read(&document.to_string())?;
        for card in &mut archive.cards {
            card.local_faces = local.clone();
        }
        Ok(archive)
    }

    pub fn read(text: &str) -> Result<Self, String> {
        let (mut model, mut shared) = Self::validated(text)?;
        let (edges, present_edges) = screen_links(&model);
        // A replay is of one screen, which is the only one of its model.
        let replay = (model.executed_document.as_ref())
            .filter(|_| model.components.len() == 1)
            .and_then(|page| page.replay.as_ref());
        let links = ModelLinks::new(&model.edges, &model.screens);
        let links = Rc::new(links.with_replay(replay, &model.screens));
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
            links,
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
    links: Rc<ModelLinks>,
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
            links: self.links.clone(),
            item_schemas: self.item_schemas.clone(),
            choices,
            lists: facts.lists,
            component: match self.values.get(&component.id) {
                Some(value) => Rc::clone(value),
                None => Rc::new(serde_json::to_value(component).map_err(|e| e.to_string())?),
            },
            local_faces: Default::default(),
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
    use dui_core::source_model::share_styles;

    #[test]
    fn a_live_document_reads_the_same_files_in_the_same_order_as_the_map() {
        let mut model: Value =
            serde_json::from_str(include_str!("../../../fixtures/basic.json")).expect("model");
        let font = format!("asset-{}.woff2", "b".repeat(64));
        let image = format!("asset-{}.png", "a".repeat(64));
        let root = &mut model["components"][0]["root"];
        root["tag"] = json!("img");
        root["props"] = json!({"assetSrc": {"kind": "literal", "value": image}});
        model["documentStyle"] = json!({"fontFaces": [{
            "id": "face:brand", "family": "Brand", "origin": "syntax",
            "location": model["components"][0]["location"],
            "screenEvidence": {"status": "applies"},
            "sources": [{"kind": "asset", "asset": font, "path": "brand.woff2",
                         "sha256": "b".repeat(64), "bytes": 100}],
        }]});
        let mut unused = model["components"][0].clone();
        unused["id"] = json!("component:Other");
        unused["name"] = json!("Other");
        unused["root"]["id"] = json!("node:other");
        unused["root"]["children"] = json!([]);
        unused["root"]["props"]["assetSrc"]["value"] =
            json!(format!("asset-{}.png", "c".repeat(64)));
        model["components"]
            .as_array_mut()
            .expect("components")
            .push(unused);
        for text in [model.to_string(), share_styles(model.clone()).to_string()] {
            let mut archive = Archive::read(&text).expect("archive");
            let mut expected = Vec::new();
            gpui::block_on(archive.load_images(async |name, limit| {
                expected.push((name.to_owned(), limit));
                None
            }));
            let mut actual = Vec::new();
            let (screens, document) =
                gpui::block_on(Archive::read_live_document(&text, async |name, limit| {
                    actual.push((name.to_owned(), limit));
                    None
                }))
                .expect("live document");
            assert_eq!(screens[0].id, "screen:app");
            assert_eq!(document, model);
            assert_eq!(actual, expected);
            assert_eq!(
                actual.iter().map(|(file, _)| file).collect::<Vec<_>>(),
                [&font, &image]
            );
        }
    }

    #[test]
    fn invalid_live_documents_do_not_start_file_reads() {
        let text = include_str!("../../../fixtures/basic.json");
        let model: Value = serde_json::from_str(text).expect("model");
        let mut broken = share_styles(model);
        broken["model"]["components"][0]["root"]["styleList"] = json!(99999);
        for invalid in [
            text.replacen('{', r#"{"schemaVersion": 1,"#, 1),
            text.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"),
            broken.to_string(),
        ] {
            let expected = Archive::read(&invalid).err().expect("invalid archive");
            let actual = gpui::block_on(Archive::read_live_document(&invalid, async |_, _| {
                panic!("read before validation")
            }));
            assert_eq!(actual.expect_err("invalid live document"), expected);
        }
    }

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
