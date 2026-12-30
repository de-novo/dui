//! Records the screens and links that router elements declare.

use super::{
    Context,
    syntax_values::{attr, tag},
};
use crate::{symbols::literal, syntax::unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    /// `<Route path="/.." element={<Component />}>` declares a screen.
    pub(super) fn record_route(&mut self, open: Ast<'_>, location: &m::Location) {
        let Some((route, target, component)) = self.declared_route(open) else {
            self.model.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: "Route requires a literal absolute path and a statically resolved element component".into(),
                location: Some(location.clone()),
            });
            return;
        };
        if self
            .model
            .screens
            .iter()
            .any(|s| s.route.as_ref() == Some(&route))
        {
            self.model.diagnostics.push(m::Diagnostic {
                code: "duplicate-route".into(),
                message: route,
                location: Some(location.clone()),
            });
            return;
        }
        self.model.screens.push(m::Screen {
            route_template: None,
            id: format!("route:{route}"),
            name: target,
            route: Some(route),
            component,
            layout_chain: Vec::new(),
            ends_at: None,
            shown_state: None,
            departures: Vec::new(),
            origin: m::Origin::Syntax,
            location: location.clone(),
        });
    }

    /// The route, the element's name and the component it resolves to.
    fn declared_route(&self, open: Ast<'_>) -> Option<(String, String, String)> {
        let path = literal(self.file, attr(self.file, open, "path")?)?;
        let route = path.as_str().filter(|s| s.starts_with('/'))?;
        let element = unwrap_expr(attr(self.file, open, "element")?);
        let target = self.file.name(tag(element), "name")?;
        Some((route.into(), target.into(), self.component(target)?))
    }

    /// The target of a link sits in `key`.
    pub(super) fn record_link(
        &mut self,
        open: Ast<'_>,
        key: &str,
        id: &str,
        location: &m::Location,
    ) {
        let Some(value) = attr(self.file, open, key) else {
            return;
        };
        let expr = self.expr(value);
        let to = if let m::Expr::Literal { value } = &expr
            && let Some(route) = value
                .as_str()
                .filter(|s| s.starts_with('/') && !s.starts_with("//"))
        {
            m::EdgeTarget::Route {
                route: route.into(),
            }
        } else {
            m::EdgeTarget::Opaque { expr }
        };
        self.model.edges.push(m::Edge {
            id: format!("{id}:link"),
            from: id.into(),
            kind: m::EdgeKind::Link,
            to,
            address: None,
            origin: m::Origin::Syntax,
            location: location.clone(),
        });
    }
}
