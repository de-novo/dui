//! Screens, their origin and their states.

use super::super::{DomainError, NonEmptyText, ScreenId, StateId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Location of a screen declaration, independent of any capture or runtime state.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NativeSource {
    pub name: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<std::num::NonZeroU32>,
    #[serde(
        default,
        rename = "projectScope",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_scope: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dynamic: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ScreenOrigin {
    Entry,
    Native {
        #[serde(flatten)]
        declaration: NativeSource,
    },
    Router {
        file: String,
    },
    Anchor {
        from: String,
        selector: Option<String>,
    },
}

/// Immutable value object representing a discovered screen route.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub(super) id: ScreenId,
    pub(super) path: NonEmptyText,
    origin: ScreenOrigin,
}

impl Screen {
    pub fn new(path: impl Into<String>, origin: ScreenOrigin) -> Result<Self, DomainError> {
        let path = NonEmptyText::parse("screen_path", path)?;
        let id = match &origin {
            ScreenOrigin::Native { .. } => ScreenId::derive(&json!([path.as_str(), &origin])),
            ScreenOrigin::Entry | ScreenOrigin::Router { .. } | ScreenOrigin::Anchor { .. } => {
                Self::derive_id(path.as_str())
            }
        };
        Ok(Self { id, path, origin })
    }

    pub fn derive_id(path: &str) -> ScreenId {
        ScreenId::derive(&json!(path))
    }

    pub fn id(&self) -> &ScreenId {
        &self.id
    }

    pub fn path(&self) -> &str {
        self.path.as_str()
    }

    pub fn origin(&self) -> &ScreenOrigin {
        &self.origin
    }
}

/// Immutable value object representing one deterministic state combination on a screen.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub(super) id: StateId,
    pub(super) screen_id: ScreenId,
    scenario: NonEmptyText,
    pub(super) locale: Option<NonEmptyText>,
    inputs: BTreeMap<String, Value>,
    plan_index: u32,
}

impl State {
    pub fn new(
        screen_id: ScreenId,
        scenario: impl Into<String>,
        locale: Option<String>,
        inputs: BTreeMap<String, Value>,
        plan_index: u32,
    ) -> Result<Self, DomainError> {
        let scenario = NonEmptyText::parse("scenario", scenario)?;
        let locale = locale
            .map(|l| NonEmptyText::parse("locale", l))
            .transpose()?;
        let id = StateId::derive(&json!([
            screen_id,
            scenario.as_str(),
            locale.as_ref().map(NonEmptyText::as_str),
            inputs
        ]));
        Ok(Self {
            id,
            screen_id,
            scenario,
            locale,
            inputs,
            plan_index,
        })
    }

    pub fn with_id(
        id: StateId,
        screen_id: ScreenId,
        scenario: impl Into<String>,
        locale: Option<String>,
        inputs: BTreeMap<String, Value>,
        plan_index: u32,
    ) -> Result<Self, DomainError> {
        Ok(Self {
            id,
            screen_id,
            scenario: NonEmptyText::parse("scenario", scenario)?,
            locale: locale
                .map(|l| NonEmptyText::parse("locale", l))
                .transpose()?,
            inputs,
            plan_index,
        })
    }

    pub fn id(&self) -> &StateId {
        &self.id
    }

    pub fn screen_id(&self) -> &ScreenId {
        &self.screen_id
    }

    pub fn scenario(&self) -> &str {
        self.scenario.as_str()
    }

    pub fn locale(&self) -> Option<&str> {
        self.locale.as_ref().map(NonEmptyText::as_str)
    }

    pub fn inputs(&self) -> &BTreeMap<String, Value> {
        &self.inputs
    }

    pub fn plan_index(&self) -> u32 {
        self.plan_index
    }
}
