//! One screen of the archive: its model, the state a reviewer selected and its layout.

use super::{
    Surface,
    controls::{Choice, ChoiceKind, DeclaredOverlay, DeclaredState, ListControl},
    executed_models::{Variant, ViewportCard},
    expressions::ProjectionContext,
    kept_model::{KeptModel, facts_beside_the_picture},
    mock_values::generate_mock_value,
    overlay::composite_overlay,
    projection::project_node,
    source_inputs::SourceInputTruncation,
};
use crate::{
    RenderEnv, Unfinished,
    viewer::{
        images::Images,
        links::{Departure, ModelLinks},
        value_sets::{ListCount, SavedValueSet, slugify},
    },
};
use dui_core::source_model::{ItemSchema, ShownState};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// A card of the archive, laid out.
pub type Frame = crate::Card;

#[derive(Clone)]
pub struct Card {
    pub(super) id: String,
    pub(super) metadata: Rc<Value>,
    pub(super) images: Images,
    pub(super) item_schemas: Rc<BTreeMap<String, ItemSchema>>,
    pub name: String,
    pub route: String,
    /// The place of the screen in the developer's files, when one is known.
    pub source: Option<String>,
    pub states: Vec<DeclaredState>,
    pub active_state: usize,
    pub state_truncation: Option<SourceInputTruncation>,
    pub overlays: Vec<DeclaredOverlay>,
    pub active_overlay: Option<usize>,
    /// Slot and list overrides are local to the preview. Execution cannot reproduce them.
    pub(in crate::viewer) edited_inputs: bool,
    pub choices: Vec<Choice>,
    pub lists: Vec<ListControl>,
    pub frame: Result<Rc<Frame>, String>,
    /// Whether the picture is missing or old until it is this screen's turn.
    pub(in crate::viewer) waits: bool,
    pub(super) variants: BTreeMap<String, Variant>,
    pub(super) component: Rc<Value>,
    /// The links of the model that `component` is from.
    pub(super) links: Rc<ModelLinks>,
    /// Where `metadata` and `component` come from again once they are given up.
    pub(in crate::viewer) local_faces: crate::page_fonts::local::LocalFaces,
    pub(super) kept: Option<Rc<KeptModel>>,
    pub(super) slot_ids: BTreeSet<String>,
    pub(super) slot_names: BTreeMap<String, String>,
    /// The route where the application went from this screen's address, as its execution found.
    pub(super) ends_at: Option<String>,
    /// The state that the picture shows because the default one draws nothing.
    pub(super) shown_state: Option<ShownState>,
    /// The name of the default state in the source inputs.
    pub(super) default_state: Option<String>,
    /// The departures that earlier pictures of this screen had in other states.
    pub(super) earlier_departures: Vec<Departure>,
}

pub fn location(loc: &Value) -> Option<String> {
    place(
        loc["file"].as_str()?,
        loc["line"].as_u64()?,
        loc["column"].as_u64()?,
    )
}

/// A place in the developer's files. The record of an executed page, which stands where nobody
/// knows who wrote an element, is none.
pub(super) fn place(file: &str, line: u64, column: u64) -> Option<String> {
    (!file.starts_with("browserless-dom")).then(|| format!("{file}:{line}:{column}"))
}

type ProjectionValues = (
    BTreeMap<String, Value>,
    BTreeMap<String, bool>,
    BTreeMap<String, Vec<Option<Value>>>,
);

impl Card {
    /// A card without a model, which shows `reason` instead of a frame.
    pub(super) fn undrawn(
        id: String,
        name: String,
        route: String,
        source: Option<String>,
        reason: String,
    ) -> Self {
        Self {
            id,
            metadata: Rc::default(),
            images: Images::default(),
            item_schemas: Rc::default(),
            name,
            route,
            source,
            states: Vec::new(),
            active_state: 0,
            state_truncation: None,
            overlays: Vec::new(),
            active_overlay: None,
            edited_inputs: false,
            choices: Vec::new(),
            lists: Vec::new(),
            frame: Err(reason),
            waits: false,
            variants: BTreeMap::new(),
            component: Rc::new(Value::Null),
            links: Rc::default(),
            local_faces: Default::default(),
            kept: None,
            slot_ids: BTreeSet::new(),
            slot_names: BTreeMap::new(),
            ends_at: None,
            shown_state: None,
            default_state: None,
            earlier_departures: Vec::new(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn ends_at(&self) -> Option<&str> {
        self.ends_at.as_deref()
    }

    pub fn shown_state(&self) -> Option<&ShownState> {
        self.shown_state.as_ref()
    }

    /// Takes over what `executed` draws; the screen's name, states and selection stay.
    pub(super) fn replace_picture(&mut self, executed: Card) {
        let mut earlier: Vec<_> = self.departures().into_iter().cloned().collect();
        self.component = executed.component;
        self.links = executed.links;
        self.metadata = executed.metadata;
        self.local_faces = executed.local_faces;
        self.kept = executed.kept;
        self.images = executed.images;
        self.item_schemas = executed.item_schemas;
        self.choices = executed.choices;
        self.lists = executed.lists;
        self.slot_ids = executed.slot_ids;
        self.slot_names = executed.slot_names;
        self.ends_at = executed.ends_at;
        self.shown_state = executed.shown_state;
        // The new picture says itself where a run of its own state led.
        let shown = self.shown_state_name();
        earlier.retain(|one| one.state != shown);
        self.earlier_departures = earlier;
    }

    /// The name of the state that the picture shows.
    pub(in crate::viewer) fn shown_state_name(&self) -> &str {
        let instead = self.shown_state.as_ref().filter(|_| self.active_state == 0);
        instead
            .map(|state| state.name.as_str())
            .or_else(|| self.active_state_id())
            .or(self.default_state.as_deref())
            .unwrap_or("default")
    }

    /// Where replays left the screen, whatever state they ran in.
    pub(in crate::viewer) fn departures(&self) -> Vec<&Departure> {
        let mut all: Vec<&Departure> = Vec::new();
        let saved = self.links.departures(&self.id);
        for one in (self.links().departures(&self.id))
            .chain(saved)
            .chain(&self.earlier_departures)
        {
            if !all.contains(&one) {
                all.push(one);
            }
        }
        all
    }

    /// What the sources call the screen by now.
    pub(super) fn rename(&mut self, name: Option<&str>, route: &str) {
        if let Some(name) = name {
            name.clone_into(&mut self.name);
        }
        route.clone_into(&mut self.route);
    }

    /// Leaves `reason` in place of the picture and of all it was made from.
    pub(super) fn remove_picture(&mut self, reason: &str) {
        let (id, name, route) = (self.id.clone(), self.name.clone(), self.route.clone());
        *self = Self::undrawn(id, name, route, None, reason.to_owned());
    }

    pub fn has_controls(&self) -> bool {
        !self.states.is_empty()
            || !self.overlays.is_empty()
            || !self.choices.is_empty()
            || !self.lists.is_empty()
            || self.state_truncation.is_some()
    }

    pub fn has_interactive_controls(&self) -> bool {
        !self.states.is_empty()
            || !self.overlays.is_empty()
            || !self.choices.is_empty()
            || !self.lists.is_empty()
    }

    pub fn active_state_label(&self) -> Option<&str> {
        self.states.get(self.active_state).map(|s| s.label.as_str())
    }

    pub fn active_state_id(&self) -> Option<&str> {
        self.states.get(self.active_state).map(|s| s.id.as_str())
    }

    pub fn active_overlay_name(&self) -> Option<&str> {
        self.active_overlay
            .and_then(|i| self.overlays.get(i))
            .map(|o| o.name.as_str())
    }

    pub fn active_overlay_id(&self) -> Option<&str> {
        self.active_overlay
            .and_then(|i| self.overlays.get(i))
            .map(|o| o.id.as_str())
    }

    pub fn select_state(&mut self, index: usize) {
        if index < self.states.len() {
            self.edited_inputs = false;
            self.active_state = index;
            let state_slots = self.states[index].slots.clone();
            for choice in &mut self.choices {
                if let Some(val) = state_slots.get(&choice.id) {
                    choice.set_if_valid(val);
                }
            }
            for list in &mut self.lists {
                list.restore_source(Some(&self.states[index]));
            }
        }
    }

    pub(in crate::viewer) fn accepts_built_picture(&self) -> bool {
        !self.edited_inputs && self.active_overlay.is_none() && self.executed_state().is_none()
    }

    pub fn cycle_state(&mut self) {
        if !self.states.is_empty() {
            let next = (self.active_state + 1) % self.states.len();
            self.select_state(next);
        }
    }

    pub fn select_overlay(&mut self, overlay: Option<usize>) {
        self.active_overlay = overlay.filter(|&i| i < self.overlays.len());
    }

    pub fn cycle_overlay(&mut self) {
        if self.overlays.is_empty() {
            self.active_overlay = None;
            return;
        }
        self.active_overlay = match self.active_overlay {
            None => Some(0),
            Some(i) if i + 1 < self.overlays.len() => Some(i + 1),
            Some(_) => None,
        };
    }

    pub fn set_list_count(&mut self, index: usize, count: ListCount) -> bool {
        if let Some(list) = self.lists.get_mut(index) {
            list.set_count(count);
            true
        } else {
            false
        }
    }

    pub fn capture_value_set(
        &self,
        custom_name: Option<&str>,
        fallback_index: usize,
    ) -> SavedValueSet {
        let mut slots = BTreeMap::new();
        for choice in &self.choices {
            if let Some(val) = &choice.current {
                slots.insert(choice.id.clone(), val.clone());
            }
        }
        let mut list_counts = BTreeMap::new();
        for list in &self.lists {
            if list.user_override {
                list_counts.insert(list.id.clone(), list.count);
            }
        }
        let name = custom_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Set {fallback_index}"));
        let id = slugify(&name, fallback_index);
        SavedValueSet {
            id,
            name,
            state: self.active_state_id().map(str::to_owned),
            overlay: self.active_overlay_id().map(str::to_owned),
            slots,
            list_counts,
        }
    }

    pub fn apply_value_set(&mut self, set: &SavedValueSet) {
        if let Some(state_id) = &set.state
            && let Some(idx) = self.states.iter().position(|s| &s.id == state_id)
        {
            self.select_state(idx);
        }
        if let Some(overlay_id) = &set.overlay {
            let idx = self.overlays.iter().position(|o| &o.id == overlay_id);
            self.select_overlay(idx);
        } else {
            self.select_overlay(None);
        }
        for choice in &mut self.choices {
            if let Some(val) = set.slots.get(&choice.id) {
                choice.set_if_valid(val);
            }
        }
        for list in &mut self.lists {
            if let Some(&count) = set.list_counts.get(&list.id) {
                list.set_count(count);
            } else {
                list.restore_source(self.states.get(self.active_state));
            }
        }
        self.edited_inputs = true;
    }

    pub fn matches_value_set(&self, set: &SavedValueSet) -> bool {
        if set.state.as_deref() != self.active_state_id() {
            return false;
        }
        if set.overlay.as_deref() != self.active_overlay_id() {
            return false;
        }
        for choice in &self.choices {
            if set.slots.get(&choice.id) != choice.current.as_ref() {
                return false;
            }
        }
        if set.list_counts.len() != self.lists.iter().filter(|list| list.user_override).count() {
            return false;
        }
        for list in &self.lists {
            if set.list_counts.get(&list.id).copied() != list.user_override.then_some(list.count) {
                return false;
            }
        }
        true
    }

    fn effective_projection(&self) -> ProjectionValues {
        let mut bindings = BTreeMap::new();
        let mut slot_presence = BTreeMap::new();
        if let Some(state) = self.states.get(self.active_state) {
            for (k, v) in &state.slots {
                bindings.insert(k.clone(), v.clone());
            }
        }
        for choice in &self.choices {
            if let Some(val) = &choice.current {
                match choice.kind {
                    ChoiceKind::SlotPresence => {
                        let present = val.as_str() != Some("empty");
                        slot_presence.insert(choice.id.clone(), present);
                    }
                    ChoiceKind::Boolean | ChoiceKind::Enum => {
                        bindings.insert(choice.id.clone(), val.clone());
                    }
                }
            }
        }
        let mut list_items = BTreeMap::new();
        for list in &self.lists {
            let bound_arr = list.source_items(self.states.get(self.active_state));
            let items: Vec<Option<Value>> = if !list.user_override
                && let Some(arr) = bound_arr
            {
                arr.iter().cloned().map(Some).collect()
            } else {
                let target = list.count.count();
                (0..target)
                    .map(|idx| {
                        if let Some(existing) = bound_arr.and_then(|arr| arr.get(idx)) {
                            Some(existing.clone())
                        } else {
                            generate_mock_value(
                                &list.item_type,
                                &self.item_schemas,
                                &list.item_name,
                                idx + 1,
                                0,
                            )
                        }
                    })
                    .collect()
            };
            if let Some(slot_id) = &list.source_slot {
                let arr: Vec<Value> = items
                    .iter()
                    .map(|entry| entry.clone().unwrap_or(Value::Null))
                    .collect();
                bindings.insert(slot_id.clone(), Value::Array(arr));
            }
            list_items.insert(list.id.clone(), items);
        }
        (bindings, slot_presence, list_items)
    }

    pub(super) fn executed_state(&self) -> Option<&ViewportCard> {
        self.variants
            .get(self.active_state_id()?)?
            .loaded
            .as_deref()
    }

    /// The shared part of the model that the picture is drawn from.
    pub(super) fn drawn_metadata(&self) -> &Value {
        self.executed_state()
            .map_or(&self.metadata, |state| &state.metadata)
    }

    /// The links of the model that the picture is drawn from.
    pub(in crate::viewer) fn links(&self) -> &ModelLinks {
        self.executed_state()
            .map_or(&self.links, |state| &state.links)
    }

    /// Whether there is anything to draw the screen from.
    pub(super) fn has_model(&self) -> bool {
        !self.component.is_null()
    }

    /// Has no picture until it is this screen's turn, and says why.
    pub(super) fn wait(&mut self, reason: &str) {
        self.frame = Err(reason.to_owned());
        self.waits = true;
    }

    /// Keeps the picture it has until it is this screen's turn. Without one it says that it waits.
    pub(super) fn wait_with_picture(&mut self) {
        if self.frame.is_err() {
            self.wait(super::WAITING);
        }
        self.waits = true;
    }

    /// Gives up the model of a drawn card that can read it again; its id stays.
    pub(super) fn put_model_away(&mut self) {
        if self.kept.is_some() {
            self.component = Rc::new(json!({"id": self.component["id"]}));
            self.metadata = Rc::new(facts_beside_the_picture(&self.metadata));
        }
    }

    /// Takes over what the file of the screen has. A picture that the server gave before stays.
    pub(super) fn take_in(&mut self, read: Card) {
        let before = std::mem::replace(self, read);
        if before.has_model() {
            self.frame = before.frame.clone();
            self.waits = before.waits;
            self.replace_picture(before);
        } else if self.has_model() {
            self.wait(super::WAITING);
        }
    }

    /// The component with its root, also when the card gave it up.
    pub(super) fn opened_component(&self) -> Result<Rc<Value>, String> {
        if self.component["root"].is_null() {
            return self.opened().map(|(_, component)| Rc::new(component));
        }
        Ok(self.component.clone())
    }

    /// The shared part of the shown state's model and the component, read again when they were
    /// given up.
    fn opened(&self) -> Result<(Value, Value), String> {
        if let Some(state) = self.executed_state() {
            return Ok(((*state.metadata).clone(), (*state.component).clone()));
        }
        let put_away = self.component["root"].is_null();
        match &self.kept {
            Some(kept) if put_away => kept.open(&self.component["id"]),
            Some(_) | None => Ok(((*self.metadata).clone(), (*self.component).clone())),
        }
    }

    #[cfg(test)]
    pub(crate) fn model(&self, env: &RenderEnv) -> Value {
        self.projected(env).expect("the card has a model")
    }

    /// The model of the screen with the values that the card has now.
    pub(super) fn projected(&self, env: &RenderEnv) -> Result<Value, String> {
        Ok(self.project(self.opened()?, env))
    }

    fn project(&self, (mut model, mut component): (Value, Value), env: &RenderEnv) -> Value {
        let (bindings, slot_presence, list_items) = self.effective_projection();
        let ctx = ProjectionContext {
            bindings: &bindings,
            slot_presence: &slot_presence,
            slot_names: &self.slot_names,
            list_items: &list_items,
            item_env: BTreeMap::new(),
        };
        project_node(&mut component["root"], &ctx);
        if let Some(ov_idx) = self.active_overlay
            && let Some(overlay) = self.overlays.get(ov_idx)
        {
            let mut overlay_root = overlay.component["root"].clone();
            project_node(&mut overlay_root, &ctx);
            let base_root = component["root"].take();
            component["root"] = composite_overlay(base_root, overlay_root, env);
        }
        model["components"] = Value::Array(vec![component]);
        model
    }

    /// The model to draw the screen from. A card that can read its own again gives it up for
    /// that, so that nothing is copied.
    fn take_model(&mut self) -> Result<(Value, Value), String> {
        let gives_up = self.kept.is_some()
            && self.executed_state().is_none()
            && !self.component["root"].is_null();
        if !gives_up {
            let opened = self.opened();
            self.put_model_away();
            return opened;
        }
        let (metadata, component) = (Rc::clone(&self.metadata), Rc::clone(&self.component));
        self.put_model_away();
        Ok((
            Rc::unwrap_or_clone(metadata),
            Rc::unwrap_or_clone(component),
        ))
    }

    /// Begins to lay the screen out with the values that the card has now.
    pub(super) fn begin_layout(
        &mut self,
        env: RenderEnv,
        surface: &Surface,
    ) -> Result<Unfinished, String> {
        let model = self.take_model()?;
        let model = Rc::new(self.project(model, &env));
        let images = self.executed_state().map_or(&self.images, |s| &s.images);
        let (files, text) = (images.assets.clone(), surface.text.clone());
        Ok(Unfinished::new(model, env, Some(files), text))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{Archive, WAITING, test_support::interactive_fixture_json},
        *,
    };
    use dui_core::source_model::SourceModel;

    #[test]
    fn the_record_of_an_executed_page_is_no_place_in_the_source() {
        let place = |file: &str| location(&json!({"file": file, "line": 4, "column": 8}));
        assert_eq!(place("src/a.tsx").as_deref(), Some("src/a.tsx:4:8"));
        assert_eq!(place("browserless-dom.json"), None);
        assert_eq!(place("browserless-dom-0123.json"), None);
    }

    #[test]
    fn switch_rebinds_one_screen_without_mutating_archive() {
        let env = RenderEnv::default();
        let mut archive = Archive::read(&crate::viewer::demo()).expect("valid demo");
        let card = &mut archive.cards[3];
        let before = card.model(&env);
        card.choices[0].cycle();
        let after = card.model(&env);
        let part = "/components/0/root/children/4/children/0/parts/0/value";
        assert_eq!(before.pointer(part), Some(&json!("Day pass")));
        assert_eq!(after.pointer(part), Some(&json!("Weekend pass")));
        assert_eq!(archive.cards[0].choices[0].current, Some(json!("Day pass")));
        assert_eq!(archive.edges.len(), 32);
        assert!(archive.edges.contains(&(3, 4)));
        assert!(!archive.edges.contains(&(4, 5)));
    }

    #[test]
    fn a_card_without_a_picture_says_that_it_waits_for_one() {
        let mut archive = Archive::read(&crate::viewer::demo()).expect("valid demo");
        let card = &mut archive.cards[3];
        let reason = card.frame.as_ref().err().cloned();
        assert_ne!(reason.as_deref(), Some(WAITING));
        card.wait_with_picture();
        assert!(card.waits);
        let reason = card.frame.as_ref().err().cloned();
        assert_eq!(reason.as_deref(), Some(WAITING));
    }

    #[test]
    fn a_card_that_gave_its_model_up_shows_the_same() {
        let env = RenderEnv::default();
        let plain = SourceModel::from_json(&crate::viewer::demo()).expect("valid demo");
        let document = serde_json::to_value(plain).expect("document");
        let sent = dui_core::source_model::share_styles(document.clone()).to_string();
        let mut whole = Archive::read(&document.to_string()).expect("whole");
        let mut kept = Archive::read(&sent).expect("sent");
        assert_eq!(whole.cards.len(), kept.cards.len());
        for (whole, kept) in whole.cards.iter_mut().zip(&mut kept.cards).skip(2).take(3) {
            assert_eq!(whole.model(&env), kept.model(&env));
            whole.put_model_away();
            kept.put_model_away();
            assert!(kept.component["root"].is_null() && !whole.component["root"].is_null());
            assert_eq!(whole.model(&env), kept.model(&env));
            for card in [&mut *whole, &mut *kept] {
                card.choices[0].cycle();
            }
            assert_eq!(whole.model(&env), kept.model(&env));
        }
    }

    fn layout_card(card: &Card, env: &RenderEnv) -> dui_layout::BoxTree {
        let model_val = card.model(env);
        let source: SourceModel =
            serde_json::from_value(model_val).expect("projected model is valid SourceModel");
        let component = source.components[0].id.clone();
        let input = dui_layout::LayoutInput {
            component,
            width: env.width as f64,
            height: env.height as f64,
            root_font_size: Some(env.root_font_size as f64),
            font_scale: Some(env.font_scale as f64),
            zoom: None,
            color_scheme: Some(env.color_scheme.clone()),
        };
        let mut measurer = dui_layout::DeterministicTextMeasurer::default();
        dui_layout::layout_model(&source, &input, &mut measurer).expect("layout succeeds")
    }

    fn find_box<'a>(node: &'a dui_layout::BoxNode, id: &str) -> Option<&'a dui_layout::BoxNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|c| find_box(c, id))
    }

    fn collect_placeholders<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
        if node.get("kind").and_then(Value::as_str) == Some("placeholder") {
            out.push(node);
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                collect_placeholders(child, out);
            }
        }
        if let Some(child) = node.get("child") {
            collect_placeholders(child, out);
        }
    }

    #[test]
    fn toggling_is_open_and_slot_presence_updates_tree_and_geometry() {
        let env = RenderEnv::default();
        let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
        let card = &mut archive.cards[0];

        // Unknown slot `unproven` must never become a toggleable choice.
        assert!(!card.choices.iter().any(|c| c.id == "slot:unproven"));
        let open_idx = card
            .choices
            .iter()
            .position(|c| c.id == "slot:isOpen")
            .expect("isOpen boolean toggle");
        let header_idx = card
            .choices
            .iter()
            .position(|c| c.id == "slot:header")
            .expect("header node slot toggle");
        assert_eq!(card.choices[open_idx].kind, ChoiceKind::Boolean);
        assert_eq!(card.choices[header_idx].kind, ChoiceKind::SlotPresence);

        // Initially isOpen=false => drawer absent from projected model and layout geometry.
        let closed_tree = layout_card(card, &env);
        assert!(find_box(&closed_tree.root, "el:drawer").is_none());
        let closed_model = card.model(&env).to_string();
        assert!(!closed_model.contains("Drawer open"));

        // Toggle isOpen=true => drawer appears with deterministic 64px height in dui-layout.
        assert!(card.choices[open_idx].set_str("true"));
        let open_tree = layout_card(card, &env);
        let drawer_box = find_box(&open_tree.root, "el:drawer").expect("drawer painted");
        assert!((drawer_box.height - 64.0).abs() < 0.5);
        assert!(card.model(&env).to_string().contains("Drawer open"));

        // Toggle header slot from present (explicit placeholder) to empty (removed).
        let present_model = card.model(&env);
        let mut present_placeholders = Vec::new();
        collect_placeholders(
            &present_model["components"][0]["root"],
            &mut present_placeholders,
        );
        assert!(
            present_placeholders
                .iter()
                .any(|p| p["id"] == "outlet:header" && p["subject"] == "header"),
            "present node slot renders explicit placeholder, never invented UI"
        );

        assert!(card.choices[header_idx].set_str("empty"));
        let empty_model = card.model(&env);
        let mut empty_placeholders = Vec::new();
        collect_placeholders(
            &empty_model["components"][0]["root"],
            &mut empty_placeholders,
        );
        assert!(
            !empty_placeholders
                .iter()
                .any(|p| p["id"] == "outlet:header"),
            "empty node slot removes placeholder cleanly"
        );
    }

    #[test]
    fn presets_preserve_source_rows_and_explicit_many_independently() {
        for len in [2, 4] {
            let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
            let card = &mut archive.cards[0];
            let index = card
                .lists
                .iter()
                .position(|l| l.id == "list:orders")
                .expect("orders");
            let slot = card.lists[index].source_slot.clone().expect("slot");
            let rows: Vec<_> = (0..len)
                .map(|n| json!({"title":format!("real-{n}"), "id":100+n}))
                .collect();
            card.states = vec![DeclaredState {
                id: "bound".into(),
                label: "bound".into(),
                is_measured: false,
                is_mock: false,
                slots: BTreeMap::from([(slot, Value::Array(rows.clone()))]),
                provenance: vec![],
            }];
            card.select_state(0);
            let original = card.capture_value_set(None, 1);
            let source: SavedValueSet = serde_json::from_value(json!(original)).expect("reload");
            assert!(source.list_counts.is_empty());
            card.set_list_count(index, ListCount::Many);
            let many = card.capture_value_set(None, 2);
            assert!(!card.matches_value_set(&source));
            card.set_list_count(index, ListCount::Zero);
            card.apply_value_set(&source);
            assert!(card.matches_value_set(&source));
            assert!(!card.matches_value_set(&many));
            assert_eq!(
                card.effective_projection().2["list:orders"],
                rows.into_iter().map(Some).collect::<Vec<_>>()
            );
            card.apply_value_set(&many);
            assert!(card.matches_value_set(&many));
            assert_eq!(card.effective_projection().2["list:orders"].len(), 3);
        }
    }

    #[test]
    fn toggling_list_counts_generates_schema_mocks_and_keeps_unknowns_placeholders() {
        let env = RenderEnv::default();
        let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
        let card = &mut archive.cards[0];

        let known_idx = card
            .lists
            .iter()
            .position(|l| l.id == "list:orders")
            .expect("known schema list");
        let opaque_idx = card
            .lists
            .iter()
            .position(|l| l.id == "list:opaque")
            .expect("opaque list");
        assert!(card.lists[known_idx].schema_known);
        assert!(!card.lists[opaque_idx].schema_known);

        // Count = 0 -> orders.length === 0 branch switches to empty state, 0 rows painted.
        assert!(card.set_list_count(known_idx, ListCount::Zero));
        let model_zero = card.model(&env);
        assert!(model_zero.to_string().contains("No orders"));
        let tree_zero = layout_card(card, &env);
        let wrap_zero = find_box(&tree_zero.root, "el:known-list-wrap").expect("wrap 0");
        assert!(find_box(&tree_zero.root, "el:row#0").is_none());

        // Count = 1 -> 1 schema-backed mock item ("mock title 1", "open"), secret stays placeholder.
        assert!(card.set_list_count(known_idx, ListCount::One));
        let model_one = card.model(&env);
        let one_str = model_one.to_string();
        assert!(one_str.contains("mock title 1"));
        assert!(one_str.contains("open"));
        assert!(!one_str.contains("mock title 2"));
        let tree_one = layout_card(card, &env);
        let wrap_one = find_box(&tree_one.root, "el:known-list-wrap").expect("wrap 1");
        assert!(find_box(&tree_one.root, "el:row#0").is_some());
        assert!(find_box(&tree_one.root, "el:row#1").is_none());

        // Unknown field `secret`, unknown list item `opaque`, and unknown slot `unproven` stay placeholders!
        let mut placeholders = Vec::new();
        collect_placeholders(&model_one["components"][0]["root"], &mut placeholders);
        assert!(
            placeholders.iter().any(|p| p["subject"] == "item.secret"),
            "unknown field on known schema must remain an explicit placeholder"
        );
        assert!(
            placeholders.iter().any(|p| p["subject"] == "item.label"),
            "unknown list item type must remain an explicit placeholder"
        );
        assert!(
            placeholders.iter().any(|p| p["subject"] == "unproven"),
            "unknown slot must remain an explicit placeholder"
        );

        // Count = many -> 3 deterministic mock items, painted wrapper height grows strictly (3 * 40 = 120px).
        assert!(card.set_list_count(known_idx, ListCount::Many));
        let model_many = card.model(&env);
        let many_str = model_many.to_string();
        assert!(many_str.contains("mock title 1"));
        assert!(many_str.contains("mock title 2"));
        assert!(many_str.contains("mock title 3"));
        assert!(many_str.contains("shipped"));
        let tree_many = layout_card(card, &env);
        let wrap_many = find_box(&tree_many.root, "el:known-list-wrap").expect("wrap many");
        assert!(find_box(&tree_many.root, "el:row#0").is_some());
        assert!(find_box(&tree_many.root, "el:row#1").is_some());
        assert!(find_box(&tree_many.root, "el:row#2").is_some());
        assert!(wrap_many.height > wrap_one.height);
        assert!(wrap_one.height > wrap_zero.height);
        assert!((wrap_many.height - 120.0).abs() < 0.5);
    }

    #[test]
    fn card_value_sets_capture_persist_reload_and_reapply_deterministically() {
        use crate::viewer::value_sets::ValueSetStore;

        let env = RenderEnv::default();
        let mut archive = Archive::read(&interactive_fixture_json()).expect("fixture");
        let card = &mut archive.cards[0];

        let open_idx = card
            .choices
            .iter()
            .position(|c| c.id == "slot:isOpen")
            .expect("isOpen");
        let known_idx = card
            .lists
            .iter()
            .position(|l| l.id == "list:orders")
            .expect("orders list");

        assert!(card.choices[open_idx].set_str("true"));
        assert!(card.set_list_count(known_idx, ListCount::Many));
        let captured = card.capture_value_set(Some("Drawer Open · Many Orders"), 1);
        assert!(card.matches_value_set(&captured));

        let mut store = ValueSetStore::default();
        let id = store.save("demo", &card.route, captured);
        let json = store.to_json().expect("serialize");
        let reloaded = ValueSetStore::from_json(&json).expect("deserialize");
        let saved = reloaded
            .get("demo", &card.route, &id)
            .expect("reloaded value set");

        // Mutate card back to closed + empty, verify geometry changed, then reapply saved set.
        assert!(card.choices[open_idx].set_str("false"));
        assert!(card.set_list_count(known_idx, ListCount::Zero));
        assert!(!card.matches_value_set(saved));
        let closed_tree = layout_card(card, &env);
        assert!(find_box(&closed_tree.root, "el:drawer").is_none());
        assert!(find_box(&closed_tree.root, "el:row#2").is_none());

        card.apply_value_set(saved);
        assert!(card.matches_value_set(saved));
        let restored_tree = layout_card(card, &env);
        assert!(find_box(&restored_tree.root, "el:drawer").is_some());
        assert!(find_box(&restored_tree.root, "el:row#2").is_some());
    }
}
