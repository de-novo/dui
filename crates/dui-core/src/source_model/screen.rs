//! Screens.

use super::source::{Location, Origin};
use crate::action_replay::{ActionKind, Departure};
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::Value;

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
    /// The steps of replays that left the screen, by state, replay and step.
    #[serde(
        default,
        deserialize_with = "not_empty",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub departures: Vec<ScreenDeparture>,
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

/// Where one step of a replay led from this screen. The combined model of all screens keeps no
/// steps, so this names the one that left.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenDeparture {
    /// The name of the state that the replay ran in, also for the default one. The names are in
    /// the source inputs and not in the model, so nothing here proves that the state exists.
    pub state: String,
    /// The name that the user gave the replay.
    pub replay: String,
    pub action: ActionKind,
    /// The node of the screen's component that the step acted on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    /// Why there is no `element`. Exactly one of the two is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_reason: Option<NoElement>,
    #[serde(flatten)]
    pub departure: Departure,
}

/// Why a step belongs to no node of the screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoElement {
    /// The step names its target by the place in the tree of the page.
    TreeAddress,
    /// The step went through the history of the page.
    History,
    /// No node of the screen has the ID that the step names.
    Missing,
    /// Several nodes have it.
    Several,
}

impl ScreenDeparture {
    pub(crate) fn key(&self) -> (&str, &str, usize) {
        (&self.state, &self.replay, self.departure.step)
    }
}

/// `flatten` would accept any other field.
impl<'de> Deserialize<'de> for ScreenDeparture {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Own {
            state: String,
            replay: String,
            action: ActionKind,
            element: Option<String>,
            element_reason: Option<NoElement>,
        }
        const OWN: [&str; 5] = ["state", "replay", "action", "element", "elementReason"];
        let all = serde_json::Map::deserialize(deserializer)?;
        let (own, departure) = all
            .into_iter()
            .partition(|(name, _)| OWN.contains(&name.as_str()));
        let own = Own::deserialize(Value::Object(own)).map_err(D::Error::custom)?;
        let departure = Departure::deserialize(Value::Object(departure));
        Ok(Self {
            state: own.state,
            replay: own.replay,
            action: own.action,
            element: own.element,
            element_reason: own.element_reason,
            departure: departure.map_err(D::Error::custom)?,
        })
    }
}

/// A screen without any leaves the field out.
fn not_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<ScreenDeparture>, D::Error> {
    let all = Vec::deserialize(deserializer)?;
    if all.is_empty() {
        return Err(D::Error::custom("must not be an empty list"));
    }
    Ok(all)
}
