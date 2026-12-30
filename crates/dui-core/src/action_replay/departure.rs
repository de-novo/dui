//! The step of a replay that led away from the screen it started on. Nothing that the replay
//! shows afterwards belongs to that screen, so the evidence names where the step led and stops.
//!
//! Values of the query, the session and the storage stay out. The names say which of them the
//! destination started with, and the steps before the departure give them again.
use super::{ActionOutcome, MAX_MOVES, ReplayStep};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Departure {
    /// The zero-based index of the step.
    pub step: usize,
    /// The address without query and fragment: the path in the application, or of another site
    /// its origin and path.
    pub route: String,
    pub to: Destination,
    /// The addresses that the step passed on its way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<String>,
    pub inputs: DepartureInputs,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Destination {
    Screen { screen: String },
    Unresolved { reason: UnresolvedDestination },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UnresolvedDestination {
    /// No screen of the map has this route.
    Unmapped,
    /// Several screens of the map have it.
    Ambiguous,
    /// It is outside the application, which is never opened.
    External,
}

/// The names of what the page had when the step was over.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DepartureInputs {
    pub query_keys: BTreeSet<String>,
    pub storage: BTreeSet<String>,
    pub session_storage: BTreeSet<String>,
    pub cookies: BTreeSet<String>,
}

impl Departure {
    pub(super) fn validate(&self, steps: &[ReplayStep]) -> Result<(), &'static str> {
        let step = steps
            .get(self.step)
            .ok_or("departure without its replay step")?;
        let refused = matches!(
            step.outcome,
            ActionOutcome::BlockedNavigation | ActionOutcome::DocumentUnavailable
        );
        let moved = step.outcome == ActionOutcome::Changed && !step.navigation.is_empty();
        let is_external = matches!(
            self.to,
            Destination::Unresolved {
                reason: UnresolvedDestination::External
            }
        );
        if !refused && !moved || is_external && !refused {
            return Err("departure without an observed navigation");
        }
        self.validate_addresses()
    }

    /// What can be checked without the steps of the replay.
    pub(crate) fn validate_addresses(&self) -> Result<(), &'static str> {
        let is_external = matches!(
            self.to,
            Destination::Unresolved {
                reason: UnresolvedDestination::External
            }
        );
        let has_name = match &self.to {
            Destination::Screen { screen } => !screen.trim().is_empty(),
            Destination::Unresolved { .. } => true,
        };
        let has_address = if is_external {
            external_address(&self.route)
        } else {
            plain_path(&self.route)
        };
        if !has_name
            || !has_address
            || self.via.len() > MAX_MOVES
            || !self.via.iter().all(|path| plain_path(path))
        {
            return Err("invalid departure address");
        }
        Ok(())
    }
}

/// An absolute path that hides neither another host nor a query, a fragment or a parent folder.
fn plain_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains(['?', '#', '\\'])
        && !path.chars().any(|c| c.is_whitespace() || c.is_control())
        && !path.split('/').any(|part| matches!(part, "." | ".."))
}

/// An origin with a path, or only the scheme of an address that has neither, a mail for example.
fn external_address(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once(':') else {
        return false;
    };
    let is_scheme = scheme.starts_with(|c: char| c.is_ascii_lowercase())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"+-.".contains(&b));
    let Some(place) = rest.strip_prefix("//") else {
        return is_scheme && rest.is_empty();
    };
    let (host, path) = place.split_at(place.find('/').unwrap_or(place.len()));
    is_scheme
        && !host.is_empty()
        && !host.contains(['@', '?', '#', '\\'])
        && !host.chars().any(|c| c.is_whitespace() || c.is_control())
        && plain_path(path)
}
