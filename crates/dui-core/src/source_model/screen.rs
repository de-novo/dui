//! Screens.

use super::source::{Location, Origin};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Screen {
    pub id: String,
    pub name: String,
    /// Route path when a router declares the screen; absent for root views.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// Source-declared path pattern. Parameter values and a concrete destination are unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_template: Option<String>,
    pub component: String,
    /// Enclosing layout, guard and wrapper components proven by route composition,
    /// outermost first. This is evidence about the screen's source composition, not a
    /// synthesized component or a rendering instruction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout_chain: Vec<String>,
    /// The concrete route where the application was when the screen settled, when it is not the
    /// screen's own. Only an execution of the default state records it: it is what happened once,
    /// and not a redirect that the source declares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<String>,
    /// The state that the screen shows instead of its default one, which draws nothing. Only an
    /// execution records it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_state: Option<ShownState>,
    pub origin: Origin,
    pub location: Location,
}

/// A state that a screen shows without having been asked for it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShownState {
    pub name: String,
    /// Why the default state is not shown, for example which request it waits for.
    pub reason: String,
}
