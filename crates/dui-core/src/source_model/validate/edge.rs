//! Checks navigation edges and redirects.

use super::check::Check;
use super::document::concrete_route_path;
use super::scope::Scope;
use crate::source_model::edge::{Edge, EdgeTarget, RedirectEdge, RedirectTarget};

impl<'a> Check<'a> {
    pub(super) fn redirect_edge(&mut self, pointer: &str, edge: &'a RedirectEdge) {
        self.location(&format!("{pointer}/location"), &edge.location);
        self.non_empty(format!("{pointer}/evidence"), &edge.evidence);
        if edge.id != format!("redirect:{}", edge.from) {
            self.error(format!("{pointer}/id"), "must be redirect:<from>");
        }
        if !concrete_route_path(&edge.from) {
            self.error(
                format!("{pointer}/from"),
                "must be a concrete route path starting with /",
            );
        }
        let from = crate::source_model::normalize_route(&edge.from);
        if self.model.screens.iter().any(|screen| {
            screen
                .route
                .as_deref()
                .is_some_and(|route| crate::source_model::normalize_route(route) == from)
        }) {
            self.error(
                format!("{pointer}/from"),
                format!("redirect route {from:?} is also a screen"),
            );
        }
        match &edge.to {
            RedirectTarget::Route { route } => {
                if !route.starts_with('/') {
                    self.error(format!("{pointer}/to/route"), "must start with /");
                }
            }
            RedirectTarget::Unresolved { reason } => {
                self.non_empty(format!("{pointer}/to/reason"), reason);
            }
        }
    }

    pub(super) fn edge(&mut self, pointer: &str, edge: &'a Edge) {
        self.non_empty(format!("{pointer}/id"), &edge.id);
        self.location(&format!("{pointer}/location"), &edge.location);
        let scope = self.nodes.get(edge.from.as_str()).map(|node| Scope {
            component: node.component,
            slots: node
                .component
                .slots
                .iter()
                .map(|slot| (slot.id.as_str(), slot))
                .collect(),
            lists: node.lists.clone(),
            bindings: node.bindings.clone(),
        });
        if scope.is_none() {
            self.error(
                format!("{pointer}/from"),
                format!("unknown node {:?}", edge.from),
            );
        }
        if let Some(address) = &edge.address {
            if !matches!(edge.to, EdgeTarget::Screen { .. }) {
                self.error(format!("{pointer}/address"), "needs a screen target");
            }
            self.non_empty(format!("{pointer}/address"), address);
        }
        match &edge.to {
            EdgeTarget::Screen { screen } => {
                if !self.screens.contains(screen.as_str()) {
                    self.error(
                        format!("{pointer}/to/screen"),
                        format!("unknown screen {screen:?}"),
                    );
                }
            }
            EdgeTarget::Route { route } => {
                if !route.starts_with('/') {
                    self.error(format!("{pointer}/to/route"), "must start with /");
                }
            }
            EdgeTarget::Opaque { expr } => {
                if let Some(scope) = scope {
                    self.expr(&format!("{pointer}/to/expr"), expr, &scope);
                }
            }
        }
    }
}
