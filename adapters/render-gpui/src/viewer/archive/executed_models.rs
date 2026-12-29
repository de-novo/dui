//! The models of a screen at another viewport or in an executed state.

use super::kept_model::KeptModel;
use crate::viewer::{images::Images, links::ModelLinks};
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};

/// What a card draws, with the executed states of that viewport.
#[derive(Default)]
pub(super) struct ViewportCard {
    pub(super) variants: BTreeMap<String, Variant>,
    pub(super) metadata: Rc<Value>,
    pub(super) images: Images,
    pub(super) component: Rc<Value>,
    pub(super) links: Rc<ModelLinks>,
    pub(super) kept: Option<Rc<KeptModel>>,
}

/// Names the model file of one executed state and what the file must contain.
#[derive(Clone, Debug, PartialEq)]
pub struct StateRequest {
    pub path: String,
    pub(super) digest: String,
    pub(super) screen: String,
    pub(super) route: String,
    pub(super) component: String,
    pub(super) state: String,
}

#[derive(Clone)]
pub(super) struct Variant {
    pub(super) request: StateRequest,
    pub(super) loaded: Option<Rc<ViewportCard>>,
}
