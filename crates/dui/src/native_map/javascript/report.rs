//! Collected screens and edges, and the order and identity that the inventory gives them.
use super::{
    super::{
        Inventory, Route,
        edges::{NavigationKind, RawEdge, RawUnresolvedEdge, ScreenRef},
    },
    component::Component,
    resolve::Decl,
    text::{collapse, compare},
    tree::NodeId,
    values::{Conditions, joined},
};
use dui_core::model::capture::NativeSource;
use std::{collections::BTreeSet, num::NonZeroU32};

/// A declared screen and the component that it shows.
pub(super) struct Entry {
    pub(super) screen: ScreenRef,
    pub(super) root: Option<Decl>,
    /// The React Navigation navigator that owns the screen.
    pub(super) navigator: Option<String>,
}

#[derive(Default)]
pub(super) struct Report {
    pub(super) entries: Vec<Entry>,
    routes: Vec<Route>,
    edges: Vec<RawEdge>,
    unresolved: Vec<RawUnresolvedEdge>,
}

/// One navigation call on the way from a screen.
pub(super) struct Call<'a> {
    pub(super) from: &'a ScreenRef,
    pub(super) component: &'a Component<'a>,
    pub(super) kind: NavigationKind,
    pub(super) node: NodeId,
}

impl Call<'_> {
    pub(super) fn unresolved(
        &self,
        conditions: &Conditions,
        reason: &str,
        detail: String,
    ) -> RawUnresolvedEdge {
        let module = &self.component.module;
        RawUnresolvedEdge {
            from: Some(self.from.clone()),
            navigation_kind: self.kind,
            source: module.source.clone(),
            line: module.tree.line(self.node),
            call: collapse(&module.tree.source(self.node), 160),
            reason: reason.to_owned(),
            detail,
            target: None,
            candidates: Vec::new(),
            condition: joined(conditions),
            via: self.component.via.clone(),
        }
    }

    pub(super) fn dynamic(
        &self,
        conditions: &Conditions,
        reason: &str,
        text: &str,
    ) -> RawUnresolvedEdge {
        let detail = format!("Navigation target `{text}` cannot be statically resolved.");
        self.unresolved(conditions, reason, detail)
    }
}

/// Edges found while the screens are still borrowed.
#[derive(Default)]
pub(super) struct Relations {
    edges: Vec<RawEdge>,
    pub(super) unresolved: Vec<RawUnresolvedEdge>,
}

impl Relations {
    /// An edge for one match, and the reason why there is none otherwise. `noun` names what the
    /// router looks up, and `shown` is how an edge names the screen that it reaches.
    pub(super) fn connect(
        &mut self,
        call: &Call<'_>,
        conditions: &Conditions,
        (noun, target): (&str, String),
        matches: &[&ScreenRef],
        shown: impl Fn(&ScreenRef) -> &String,
    ) {
        let (reason, detail) = match matches {
            [to] => {
                let place = call.unresolved(conditions, "", String::new());
                self.edges.push(RawEdge {
                    from: call.from.clone(),
                    to: (*to).clone(),
                    navigation_kind: call.kind,
                    source: place.source,
                    line: place.line,
                    call: place.call,
                    target: shown(to).clone(),
                    condition: place.condition,
                    via: place.via,
                });
                return;
            }
            [] => (
                "unknown-target",
                format!("{noun} `{target}` does not match any declared screen."),
            ),
            [_, _, ..] => (
                "ambiguous-target",
                format!(
                    "{noun} `{target}` matches {} declared screens.",
                    matches.len()
                ),
            ),
        };
        self.unresolved.push(RawUnresolvedEdge {
            target: Some(target),
            candidates: matches.iter().map(|screen| (*screen).clone()).collect(),
            ..call.unresolved(conditions, reason, detail)
        });
    }
}

fn number(line: Option<NonZeroU32>) -> String {
    line.map_or_else(String::new, |line| line.to_string())
}

/// The identity of a screen as one text. Edges are also ordered by it, so line 10 comes before 9.
fn key(screen: &ScreenRef) -> String {
    [
        screen.path.as_str(),
        &screen.name,
        &screen.source,
        &number(screen.line),
    ]
    .join("\0")
}

impl Report {
    pub(super) fn screen(
        &mut self,
        screen: ScreenRef,
        condition: Option<String>,
        dynamic: bool,
        root: Option<Decl>,
        navigator: Option<String>,
    ) {
        self.routes.push(Route {
            path: screen.path.clone(),
            declaration: NativeSource {
                name: screen.name.clone(),
                source: screen.source.clone(),
                line: screen.line,
                project_scope: None,
                condition,
                dynamic,
            },
        });
        self.entries.push(Entry {
            screen,
            root,
            navigator,
        });
    }

    pub(super) fn relate(&mut self, relations: Relations) {
        self.edges = relations.edges;
        self.unresolved = relations.unresolved;
    }

    pub(super) fn inventory(mut self, mut warnings: BTreeSet<String>) -> Inventory {
        if self.routes.is_empty() {
            warnings.insert("No statically declared native screens found".to_owned());
        }
        self.routes.sort_by(|a, b| {
            let (left, right) = (&a.declaration, &b.declaration);
            compare(&a.path, &b.path)
                .then_with(|| compare(&left.name, &right.name))
                .then_with(|| compare(&left.source, &right.source))
                .then_with(|| left.line.cmp(&right.line))
        });
        let mut seen = BTreeSet::new();
        self.edges.retain(|edge| {
            seen.insert((
                key(&edge.from),
                key(&edge.to),
                edge.source.clone(),
                edge.line,
                edge.call.clone(),
                edge.condition.clone().unwrap_or_default(),
            ))
        });
        self.edges.sort_by(|a, b| {
            compare(&key(&a.from), &key(&b.from))
                .then_with(|| compare(&key(&a.to), &key(&b.to)))
                .then_with(|| compare(&a.source, &b.source))
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| compare(&a.call, &b.call))
        });
        let mut seen = BTreeSet::new();
        self.unresolved.retain(|edge| {
            seen.insert((
                edge.from.as_ref().map(key),
                edge.source.clone(),
                edge.line,
                edge.reason.clone(),
                edge.call.clone(),
                edge.target.clone().unwrap_or_default(),
            ))
        });
        self.unresolved.sort_by(|a, b| {
            compare(&a.source, &b.source)
                .then_with(|| a.line.cmp(&b.line))
                .then_with(|| compare(&a.reason, &b.reason))
                .then_with(|| compare(&a.call, &b.call))
        });
        let mut limitations: Vec<String> = warnings.into_iter().collect();
        limitations.sort_by(|a, b| compare(a, b));
        Inventory {
            screens: self.routes,
            edges: self.edges,
            unresolved_edges: self.unresolved,
            limitations,
        }
    }
}
