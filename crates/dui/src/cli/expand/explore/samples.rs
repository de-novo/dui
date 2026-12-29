//! Apply one bounded declaration to a fresh copy. Only indices and evidence
//! categories belong in the graph. Reopening uses the checked local inputs.
use super::{
    ExecutionPreparation, PrepareModelRequest, browserless_expand,
    revision::Proof,
    source_inputs::variants::{self, Variant},
};
use dui_app::explorer::Exploration;
use serde::Deserialize;
use serde_json::{Value, json};

const INVALID: &str = "invalid exploration variant";

pub(super) struct Samples {
    name: String,
    samples: Vec<Variant>,
}

impl Samples {
    pub(super) fn read(request: &PrepareModelRequest<'_>) -> Result<Self, &'static str> {
        let name = browserless_expand::selected_state_name(request.inputs, request.state)
            .unwrap_or_default();
        let selected = request
            .inputs
            .and_then(|raw| browserless_expand::layered_values(raw, &name));
        let raw = selected
            .as_ref()
            .and_then(|entry| entry.get("execution")?.get("variants"));
        Ok(Self {
            name,
            samples: variants::parse(raw)?,
        })
    }
    pub(super) fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
    pub(super) fn apply(
        &self,
        base: Option<&Value>,
        index: Option<usize>,
    ) -> Result<Option<Value>, &'static str> {
        let Some(index) = index else { return Ok(None) };
        let sample = self.samples.get(index).ok_or(INVALID)?;
        let mut inputs = base.ok_or(INVALID)?.clone();
        let mut selected =
            Value::Object(browserless_expand::layered_values(&inputs, &self.name).ok_or(INVALID)?);
        sample.apply(&mut selected)?;
        // The selected copy already includes the default layer. Applying it
        // twice would bring explicitly removed keys back.
        if self.name != "default" && inputs["defaultState"] == self.name {
            inputs["states"]
                .as_object_mut()
                .ok_or(INVALID)?
                .remove("default");
        }
        inputs["states"][&self.name] = selected;
        Ok(Some(inputs))
    }
    pub(super) fn matches(
        &self,
        run: &ExecutionPreparation<'_>,
    ) -> Result<Vec<usize>, &'static str> {
        if self.is_empty() {
            return Ok(Vec::new());
        }
        let raw = run
            .evidence
            .as_ref()
            .and_then(|v| v.get("observedVariants"))
            .ok_or(INVALID)?;
        let indices = Vec::<usize>::deserialize(raw).map_err(|_| INVALID)?;
        if indices.windows(2).any(|p| p[0] >= p[1])
            || indices.last().is_some_and(|i| *i >= self.samples.len())
        {
            return Err(INVALID);
        }
        Ok(indices)
    }
    pub(super) fn validate(&self, rows: &[Value]) -> Result<(), &'static str> {
        if self.samples.len() != rows.len() {
            return Err(INVALID);
        }
        for (index, (sample, row)) in self.samples.iter().zip(rows).enumerate() {
            let facts = sample.description();
            if row["index"] != index
                || row["generated"] != false
                || row["source"] != "execution.variants"
                || !matches!(
                    row["status"].as_str(),
                    Some("matched" | "unobserved" | "unvisited" | "failed")
                )
                || facts.as_object().is_none_or(|properties| {
                    properties.iter().any(|(key, value)| &row[key] != value)
                })
            {
                return Err(INVALID);
            }
        }
        Ok(())
    }
    pub(super) fn report(&self, graph: &mut Value, exploration: &Exploration<Proof>) {
        if self.is_empty() {
            return;
        }
        let mut rows: Vec<_> = self
            .samples
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                let mut value = sample.description();
                value["index"] = json!(index);
                value["source"] = json!("execution.variants");
                value["generated"] = json!(false);
                value["status"] = json!("unobserved");
                value
            })
            .collect();
        for (i, run) in exploration.runs.iter().enumerate() {
            if let Some(sample) = run.sample {
                graph["replays"][i]["variant"] = json!(sample.index);
                if run.parent.is_none() {
                    let row = &mut rows[sample.index];
                    row["status"] = json!("matched");
                    row["replay"] = json!(format!("r{i}"));
                    row["observedIn"] = json!(format!("r{}", sample.observed_in));
                }
            }
        }
        for gap in &exploration.skipped_samples {
            let row = &mut rows[gap.sample.index];
            row["status"] = json!(if gap.attempted { "failed" } else { "unvisited" });
            row["reason"] = json!(gap.reason);
            row["observedIn"] = json!(format!("r{}", gap.sample.observed_in));
        }
        graph["variants"] = json!(rows);
    }
}
