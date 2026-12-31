//! Small references to completed jobs. The execution cache alone owns the models.
use crate::viewer::{
    hot_reload::{HotSession, newer_than_pictures},
    http::{JSON, NO_STORE, Request, Response},
    json_file::read_optional_json,
    live::{ScreenSource, sent_model, undrawn},
    run_list::built_project,
    state::{SharedState, lock},
};
use serde_json::Value;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

const MAX_PICTURES: usize = 16;

#[derive(Clone)]
struct Picture {
    number: u64,
    source: HotSession,
    archive: PathBuf,
    pictured: u128,
    result: Weak<Value>,
    /// The elements whose content is missing in it.
    undrawn: Option<String>,
}

#[derive(Default)]
pub(in crate::viewer) struct Pictures {
    next: u64,
    entries: VecDeque<Picture>,
}

impl Pictures {
    /// The number of the picture, and what it does not show of the page.
    pub(super) fn publish(
        &mut self,
        source: &ScreenSource,
        result: &Arc<Value>,
        pictured: u128,
    ) -> (u64, Option<String>) {
        let model = &result["model"];
        let result = Arc::downgrade(result);
        self.entries
            .retain(|entry| entry.result.strong_count() != 0);
        if let Some(entry) = self
            .entries
            .iter()
            .find(|entry| entry.result.ptr_eq(&result))
        {
            return (entry.number, entry.undrawn.clone());
        }
        if self.entries.len() >= MAX_PICTURES {
            self.entries.pop_front();
        }
        self.next = self.next.wrapping_add(1);
        let undrawn = undrawn(model);
        self.entries.push_back(Picture {
            number: self.next,
            source: source.session.clone(),
            archive: source.archive_root.clone(),
            pictured,
            result,
            undrawn: undrawn.clone(),
        });
        (self.next, undrawn)
    }
}

impl Picture {
    fn current(&self, home: Option<&Path>) -> Option<Arc<Value>> {
        let result = self.result.upgrade()?;
        let meta = read_optional_json(&self.archive.join("snapshot.json"))?;
        let project = built_project(&self.archive, &meta, home)?;
        if newer_than_pictures(&project, self.pictured).is_some()
            || !self.source.execution_service().current_picture(&result)
        {
            return None;
        }
        let revision = self.source.execution_snapshot()?.0;
        (result["execution"]["modelRevision"].as_u64()? == revision).then_some(result)
    }
}

pub(in crate::viewer::api) fn model(
    request: &Request,
    state: &SharedState,
) -> Result<Response, Response> {
    let replaced = || Response::error(404, "picture-replaced");
    let number: u64 = request
        .given("number")
        .and_then(|s| s.parse().ok())
        .ok_or_else(replaced)?;
    let (entry, home) = {
        let state = lock(state)?;
        if !state.execution_enabled {
            return Err(replaced());
        }
        let entry = state
            .built_pictures
            .entries
            .iter()
            .find(|entry| entry.number == number)
            .cloned()
            .ok_or_else(replaced)?;
        (entry, state.archive_home.clone())
    };
    let value = entry.current(home.as_deref()).ok_or_else(replaced)?;
    let bytes = sent_model(value["model"].clone())
        .map_err(|_| Response::error(500, "invalid-executed-model"))?;
    Ok(Response::new(200, JSON, NO_STORE, bytes))
}
