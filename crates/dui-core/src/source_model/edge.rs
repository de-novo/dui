//! Navigation edges and redirects.

use super::source::{Location, Origin};
use super::tree::Expr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    pub id: String,
    /// The node that triggers the navigation.
    pub from: String,
    pub kind: EdgeKind,
    pub to: EdgeTarget,
    /// The concrete address of the link inside the app, as the source writes it. Web: a path or
    /// a hash route. Only beside a screen, and only when no element keeps the address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    pub origin: Origin,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgeKind {
    /// A declarative link (`<Link>`, `NavigationLink`).
    Link,
    /// An imperative navigation call.
    Navigate,
    /// A sheet, dialog or other presentation over the current screen.
    Present,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum EdgeTarget {
    Screen {
        screen: String,
    },
    /// A route path that matches no screen in the model.
    Route {
        route: String,
    },
    Opaque {
        expr: Expr,
    },
}

/// A route that the router configuration declares as a redirect (`from` → `to`). `from` is
/// a concrete route path, not a node: a redirect route renders nothing of its own. Only a
/// declaration read from compiler-resolved route objects, build artifacts or executed route
/// configuration may produce one; undeclared navigations (guards, imperative calls) never do.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RedirectEdge {
    /// `redirect:<from>`.
    pub id: String,
    /// The concrete route path the declaration redirects.
    pub from: String,
    pub to: RedirectTarget,
    pub origin: Origin,
    /// What declared the redirect, for example the route record field named by a stack
    /// rule and the evidence it was read from.
    pub evidence: String,
    pub location: Location,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum RedirectTarget {
    /// A concrete declared target route.
    Route { route: String },
    /// The declaration exists but its target is computed at run time or otherwise unknown.
    Unresolved { reason: String },
}

/// The outcome of following declared redirects from one requested route.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RedirectResolution {
    /// The route is not the source of a declared redirect.
    NotRedirect,
    /// Following the declared chain reaches the concrete route of a screen.
    Screen {
        /// Every route visited, starting with the requested one and ending at the target.
        chain: Vec<String>,
        screen: String,
    },
    /// The chain is declared but its end is unknown; `reason` says why.
    Unknown { chain: Vec<String>, reason: String },
}

impl RedirectResolution {
    pub fn target_route(&self) -> Option<&str> {
        match self {
            Self::Screen { chain, .. } => chain.last().map(String::as_str),
            Self::NotRedirect | Self::Unknown { .. } => None,
        }
    }
}

/// Removes a trailing slash (except for the root) so `/a/` and `/a` name one route.
pub fn normalize_route(route: &str) -> &str {
    if route.len() > 1 {
        route.trim_end_matches('/')
    } else {
        route
    }
}
