//! The saved model of a run, sent one screen at a time. A run keeps all its screens in one file,
//! which can be hundreds of megabytes, and a card needs one of them.

use super::live::sent_model;
use crate::expanded_archive::ARCHIVE_FILE;
use dui_core::source_model::parts::ModelParts;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Read as _, Seek as _, SeekFrom},
    ops::Range,
    path::{Path, PathBuf},
    sync::OnceLock,
};

pub(super) struct ScreenModels {
    file: PathBuf,
    /// The component of each model that the graph names.
    components: Vec<String>,
    /// Where the components are in the file. The first model that is asked for reads this, once
    /// for the run.
    parts: OnceLock<Result<ModelParts, String>>,
}

fn name(index: usize) -> String {
    format!("screen-model-{index}.json")
}

impl ScreenModels {
    /// Names a model of its own for each screen of `graph` whose model is in the file of all.
    pub(super) fn name_in(graph: &mut Value, root: &Path) -> Self {
        let mut models = Self {
            file: root.join(ARCHIVE_FILE),
            components: Vec::new(),
            parts: OnceLock::new(),
        };
        // The sizes of a run share one expansion, and a replay has its own documents.
        if graph["expandedModel"] != ARCHIVE_FILE
            || graph.get("viewportModels").is_some()
            || graph.get("replayView").is_some()
        {
            return models;
        }
        for node in graph["nodes"].as_array_mut().into_iter().flatten() {
            if node["kind"] != "screen" || node["expandedModel"] != ARCHIVE_FILE {
                continue;
            }
            let Some(component) = node["component"].as_str() else {
                continue;
            };
            let known = models.components.iter().position(|one| one == component);
            let index = known.unwrap_or_else(|| {
                models.components.push(component.to_owned());
                models.components.len() - 1
            });
            if node["sourceModel"] == ARCHIVE_FILE {
                node["sourceModel"] = json!(name(index));
            }
            node["expandedModel"] = json!(name(index));
        }
        models
    }

    /// The model of this name as the viewer gets it, if the graph has the name.
    pub(super) fn get(&self, wanted: &str) -> Option<Result<Vec<u8>, String>> {
        let index: usize = wanted
            .strip_prefix("screen-model-")?
            .strip_suffix(".json")?
            .parse()
            .ok()?;
        let component = self.components.get(index)?;
        (name(index) == wanted).then(|| self.model(component))
    }

    fn model(&self, component: &str) -> Result<Vec<u8>, String> {
        let parts = self.parts.get_or_init(|| {
            let text = std::fs::read_to_string(&self.file).map_err(|error| error.to_string())?;
            ModelParts::read(&text)
        });
        let parts = parts.as_ref().map_err(Clone::clone)?;
        let mut file = File::open(&self.file).map_err(|error| error.to_string())?;
        let model = parts.model_of(component, |place| {
            text_at(&mut file, place).map_err(|error| error.to_string())
        })?;
        sent_model(model)
    }
}

fn text_at(file: &mut File, place: Range<usize>) -> std::io::Result<String> {
    file.seek(SeekFrom::Start(place.start as u64))?;
    let mut text = String::with_capacity(place.len());
    file.take(place.len() as u64).read_to_string(&mut text)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::{SourceModel, unshare_styles};

    const MODEL: &str = include_str!("../../../../fixtures/source-model/model.json");

    fn graph() -> Value {
        let model: Value = serde_json::from_str(MODEL).expect("model");
        let screens = model["screens"].as_array().expect("screens");
        let nodes: Vec<Value> = (screens.iter())
            .map(|screen| {
                json!({"kind": "screen", "id": screen["id"], "component": screen["component"],
                    "expandedModel": ARCHIVE_FILE, "sourceModel": ARCHIVE_FILE})
            })
            .collect();
        json!({"expandedModel": ARCHIVE_FILE, "sourceModel": "source-model.json", "nodes": nodes})
    }

    #[test]
    fn each_screen_has_a_model_of_its_own_in_the_same_file() {
        let dir = tempfile::tempdir().expect("run");
        std::fs::write(dir.path().join(ARCHIVE_FILE), MODEL).expect("model");
        let mut graph = graph();
        let models = ScreenModels::name_in(&mut graph, dir.path());
        assert_eq!(graph["expandedModel"], ARCHIVE_FILE);
        let whole: Value = serde_json::from_str(MODEL).expect("model");
        for (index, node) in (graph["nodes"].as_array().expect("nodes").iter()).enumerate() {
            let name = format!("screen-model-{index}.json");
            assert_eq!(node["expandedModel"], *name);
            assert_eq!(node["sourceModel"], *name);
            let sent = models.get(&name).expect("a name").expect("a model");
            let sent = serde_json::from_slice(&sent).expect("JSON");
            let model = unshare_styles(sent).expect("a plain model");
            SourceModel::from_document(&model).expect("a valid model");
            let find = |model: &Value| {
                let all = model["components"].as_array().expect("components");
                (all.iter().find(|one| one["id"] == node["component"])).cloned()
            };
            assert_eq!(find(&model), find(&whole));
        }
        for other in ["screen-model-9.json", "screen-model-00.json", ARCHIVE_FILE] {
            assert!(models.get(other).is_none(), "{other}");
        }
    }

    #[test]
    fn screens_that_share_a_component_share_its_model() {
        let mut graph = graph();
        graph["nodes"][1]["component"] = graph["nodes"][0]["component"].clone();
        let models = ScreenModels::name_in(&mut graph, Path::new("nowhere"));
        assert_eq!(graph["nodes"][1]["expandedModel"], "screen-model-0.json");
        assert!(models.get("screen-model-1.json").is_none());
        // A file that is gone or broken is an error, and the viewer takes the next one it knows.
        assert!(
            models
                .get("screen-model-0.json")
                .is_some_and(|one| one.is_err())
        );
    }

    #[test]
    fn the_sizes_of_a_run_and_a_replay_keep_their_files() {
        for field in ["viewportModels", "replayView"] {
            let mut graph = graph();
            graph[field] = json!([]);
            let before = graph.clone();
            ScreenModels::name_in(&mut graph, Path::new("nowhere"));
            assert_eq!(graph, before);
        }
    }
}
