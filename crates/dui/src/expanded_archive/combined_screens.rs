//! Combines separately expanded components into one model.

use super::node_locations::{LocationKey, collect_node_locations};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// The expanded components of a model's screens and everything their expansions brought.
pub(super) struct CombinedScreens<'a> {
    model: &'a sm::SourceModel,
    files: BTreeMap<String, sm::SourceFile>,
    components: BTreeMap<String, sm::Component>,
    /// Where the screens ended that did not stay at their own address.
    ends: BTreeMap<String, String>,
    /// The states of the screens that do not show their default one.
    shown_states: BTreeMap<String, sm::ShownState>,
    /// The steps of replays that left the screens.
    departures: BTreeMap<String, Vec<sm::ScreenDeparture>>,
    /// The expanded nodes of each component by their place in the source.
    locations: BTreeMap<String, BTreeMap<LocationKey, String>>,
    edges: BTreeMap<String, sm::Edge>,
    motions: BTreeMap<String, sm::Motion>,
    animations: BTreeMap<String, sm::animation::Animation>,
    style_evidence: Vec<sm::ScreenStyleEvidence>,
    color_schemes: Vec<Option<sm::ColorScheme>>,
    root_font_sizes: Vec<Option<sm::Length>>,
    environment: Option<sm::ExpansionEnvironment>,
}

impl<'a> CombinedScreens<'a> {
    pub(super) fn new(model: &'a sm::SourceModel) -> Self {
        Self {
            model,
            files: model
                .files
                .iter()
                .map(|file| (file.path.clone(), file.clone()))
                .collect(),
            components: BTreeMap::new(),
            ends: BTreeMap::new(),
            shown_states: BTreeMap::new(),
            departures: BTreeMap::new(),
            locations: BTreeMap::new(),
            edges: BTreeMap::new(),
            motions: BTreeMap::new(),
            animations: BTreeMap::new(),
            style_evidence: Vec::new(),
            color_schemes: Vec::new(),
            root_font_sizes: Vec::new(),
            environment: None,
        }
    }

    /// Adds the expansion of one component. Identifiers that are taken get a number.
    pub(super) fn add(&mut self, expanded: sm::SourceModel) {
        for file in expanded.files {
            self.files.entry(file.path.clone()).or_insert(file);
        }
        let style = expanded.document_style.unwrap_or_default();
        self.style_evidence.extend(style.style_evidence);
        self.color_schemes.push(style.color_scheme);
        self.root_font_sizes.push(style.root_font_size);
        for screen in expanded.screens {
            if let Some(shown) = screen.shown_state {
                self.shown_states.insert(screen.id.clone(), shown);
            }
            if !screen.departures.is_empty() {
                (self.departures).insert(screen.id.clone(), screen.departures);
            }
            if let Some(end) = screen.ends_at {
                self.ends.insert(screen.id, end);
            }
        }
        if self.environment.is_none() {
            self.environment = expanded.environment;
        }
        for edge in expanded.edges {
            self.add_edge(edge);
        }
        for mut motion in expanded.motion {
            motion.id = self.unused_motion_id(&motion.id);
            self.motions.insert(motion.id.clone(), motion);
        }
        for mut animation in expanded.animations {
            animation.id = self.unused_motion_id(&animation.id);
            self.animations.insert(animation.id.clone(), animation);
        }
        if let Some(component) = expanded.components.into_iter().next() {
            let mut locations = BTreeMap::new();
            collect_node_locations(&component.root, &mut locations);
            self.locations.insert(component.id.clone(), locations);
            self.components.insert(component.id.clone(), component);
        }
    }

    fn add_edge(&mut self, mut edge: sm::Edge) {
        edge.id = unused_id(&edge.id, |id| self.edges.contains_key(id));
        self.edges.insert(edge.id.clone(), edge);
    }

    /// Motions and animations share one set of identifiers.
    fn unused_motion_id(&self, base: &str) -> String {
        unused_id(base, |id| {
            self.motions.contains_key(id) || self.animations.contains_key(id)
        })
    }

    /// The combined model, or `None` when nothing was expanded.
    pub(super) fn into_model(mut self) -> Option<sm::SourceModel> {
        if self.components.is_empty() {
            return None;
        }
        let screens = self.screens();
        let screen_ids: BTreeSet<String> = screens.iter().map(|screen| screen.id.clone()).collect();
        self.link_screens(&screens, &screen_ids);
        let document_style = self.document_style(&screen_ids);
        let model = self.model;
        Some(sm::SourceModel {
            schema_version: model.schema_version,
            extractor: model.extractor.clone(),
            files: self.files.into_values().collect(),
            screens,
            components: self.components.into_values().collect(),
            document_style,
            document_ancestry: Vec::new(),
            built_css_cascade: model.built_css_cascade.clone(),
            motion: self.motions.into_values().collect(),
            animations: self.animations.into_values().collect(),
            item_schemas: model.item_schemas.clone(),
            session_reads: model.session_reads.clone(),
            session_writes: model.session_writes.clone(),
            fetch_reads: model.fetch_reads.clone(),
            tokens: model.tokens.clone(),
            edges: self
                .edges
                .into_values()
                .filter(|edge| match &edge.to {
                    sm::EdgeTarget::Screen { screen } => screen_ids.contains(screen),
                    sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => true,
                })
                .collect(),
            redirect_edges: model.redirect_edges.clone(),
            diagnostics: model.diagnostics.clone(),
            mock_values: model.mock_values.clone(),
            viewport_values: model.viewport_values.clone(),
            environment: self.environment,
            executed_document: model.executed_document.clone(),
            text_selection: None,
        })
    }

    /// The model's screens whose component was expanded, by identifier.
    fn screens(&mut self) -> Vec<sm::Screen> {
        let mut screens: Vec<sm::Screen> = self
            .model
            .screens
            .iter()
            .filter(|screen| self.components.contains_key(&screen.component))
            .cloned()
            .collect();
        for screen in &mut screens {
            screen.layout_chain.clear();
            screen.ends_at = self.ends.get(&screen.id).cloned();
            screen.shown_state = self.shown_states.get(&screen.id).cloned();
            screen.departures = self.departures.remove(&screen.id).unwrap_or_default();
        }
        screens.sort_by(|left, right| left.id.cmp(&right.id));
        screens
    }

    /// Preserve cross-screen navigation edges from the source model so standalone
    /// readers of `expanded-model.json` retain the complete screen graph.
    fn link_screens(&mut self, screens: &[sm::Screen], screen_ids: &BTreeSet<String>) {
        let originals: BTreeMap<&str, &sm::Edge> = self
            .model
            .edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        let component_of: BTreeMap<&str, &str> = screens
            .iter()
            .map(|screen| (screen.id.as_str(), screen.component.as_str()))
            .collect();
        let mut linked: BTreeSet<(String, String, Option<String>)> = self
            .edges
            .values()
            .filter_map(|edge| Some(link_key(&edge.from, target_screen(edge)?, edge)))
            .collect();
        for relation in self.model.screen_edges() {
            let Some(original) = originals.get(relation.edge.as_str()).copied() else {
                continue;
            };
            let Some(target) = target_screen(original).filter(|id| screen_ids.contains(*id)) else {
                continue;
            };
            let Some(from) = component_of
                .get(relation.from.as_str())
                .and_then(|component| self.node_at(component, &original.location))
            else {
                continue;
            };
            if linked.insert(link_key(&from, target, original)) {
                self.add_edge(sm::Edge {
                    from,
                    ..original.clone()
                });
            }
        }
    }

    /// The expanded node at a place in the source, or the root of the component.
    fn node_at(&self, component: &str, location: &sm::Location) -> Option<String> {
        let root = self.components.get(component)?.root.id();
        Some(
            self.locations
                .get(component)
                .and_then(|locations| locations.get(&LocationKey::from_location(location)))
                .cloned()
                .unwrap_or_else(|| root.to_owned()),
        )
    }

    fn document_style(&mut self, screen_ids: &BTreeSet<String>) -> Option<sm::DocumentStyle> {
        let mut style = self.model.document_style.clone()?;
        style
            .display_classes
            .retain(|component, _| component == "*" || self.components.contains_key(component));
        let evidence = std::mem::take(&mut self.style_evidence);
        merge_style_evidence(&mut style.style_evidence, evidence, screen_ids);
        if style.color_scheme.is_none() {
            style.color_scheme = common_value(&self.color_schemes);
        }
        if style.root_font_size.is_none() {
            style.root_font_size = common_value(&self.root_font_sizes);
        }
        (!style.is_empty()).then_some(style)
    }
}

/// What makes two links to a screen the same one. Two addresses are two links.
fn link_key(from: &str, target: &str, edge: &sm::Edge) -> (String, String, Option<String>) {
    (from.to_owned(), target.to_owned(), edge.address.clone())
}

fn target_screen(edge: &sm::Edge) -> Option<&str> {
    match &edge.to {
        sm::EdgeTarget::Screen { screen } => Some(screen),
        sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => None,
    }
}

/// The value that every expansion decided on.
fn common_value<T: Clone + PartialEq>(values: &[Option<T>]) -> Option<T> {
    let first = values.first()?.as_ref()?;
    values
        .iter()
        .all(|value| value.as_ref() == Some(first))
        .then(|| first.clone())
}

fn unused_id(base: &str, used: impl Fn(&str) -> bool) -> String {
    if !used(base) {
        return base.to_owned();
    }
    let mut index = 1usize;
    loop {
        let candidate = format!("{base}#{index}");
        if !used(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn merge_style_evidence(
    target: &mut Vec<sm::ScreenStyleEvidence>,
    incoming: Vec<sm::ScreenStyleEvidence>,
    valid_screens: &BTreeSet<String>,
) {
    let mut by_screen: BTreeMap<String, sm::ScreenStyleEvidence> = BTreeMap::new();
    for entry in target.drain(..) {
        if valid_screens.contains(&entry.screen) {
            by_screen.insert(entry.screen.clone(), entry);
        }
    }
    for entry in incoming {
        if !valid_screens.contains(&entry.screen) {
            continue;
        }
        let slot =
            by_screen
                .entry(entry.screen.clone())
                .or_insert_with(|| sm::ScreenStyleEvidence {
                    screen: entry.screen.clone(),
                    observed: Vec::new(),
                    readable_stylesheets: Vec::new(),
                    unreadable_stylesheets: Vec::new(),
                });
        for kind in entry.observed {
            if !slot.observed.contains(&kind) {
                slot.observed.push(kind);
            }
        }
        for sheet in entry.readable_stylesheets {
            if !slot.readable_stylesheets.contains(&sheet) {
                slot.readable_stylesheets.push(sheet);
            }
        }
        for sheet in entry.unreadable_stylesheets {
            if !slot.unreadable_stylesheets.contains(&sheet) {
                slot.unreadable_stylesheets.push(sheet);
            }
        }
    }
    *target = by_screen.into_values().collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFERENCE: &str = include_str!("../../../../fixtures/source-model/model.json");

    /// A node can navigate to two items that one screen shows. Both links stay, with their
    /// own address. A third link with a known address says nothing new.
    #[test]
    fn two_addresses_from_one_node_stay_two_links() {
        let mut model = sm::SourceModel::from_json(REFERENCE).expect("valid model");
        let template = model.edges.first().expect("an edge").clone();
        let target = target_screen(&template).expect("a screen").to_owned();
        model.edges = [("a", "/orders/1"), ("b", "/orders/2"), ("c", "/orders/1")]
            .map(|(id, address)| sm::Edge {
                id: id.to_owned(),
                address: Some(address.to_owned()),
                ..template.clone()
            })
            .to_vec();

        let mut combined = CombinedScreens::new(&model);
        for screen in &model.screens {
            let mut expanded = model.clone();
            expanded.edges.clear();
            expanded
                .components
                .retain(|item| item.id == screen.component);
            combined.add(expanded);
        }
        let edges = combined.into_model().expect("an expanded model").edges;

        let links: Vec<_> = edges
            .iter()
            .map(|edge| {
                (
                    edge.from.as_str(),
                    target_screen(edge),
                    edge.address.as_deref(),
                )
            })
            .collect();
        let link = |address| (template.from.as_str(), Some(target.as_str()), Some(address));
        assert_eq!(links, [link("/orders/1"), link("/orders/2")]);
    }
}
