//! A local viewer may switch only between expanded models verified by the
//! same restore operation. No application code runs when opening this file.

use super::{Address, GraphView, SourceProof, VisitKey, digest};
use crate::{
    source_model::SourceModel,
    state_machine::recorded::{Trace, delivery::Event},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

pub const MAX_PREVIEWS: usize = 32;
pub const MAX_ARCHIVE_BYTES: usize = 64 * 1024 * 1024;
const INVALID: &str = "invalid replay archive";
const STALE: &str = "replay archive changed since verification";

/// Derived from the checked trace, never a second editable event log.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverySummary {
    pub time_ms: u64,
    pub delivered: usize,
    pub cancelled: usize,
    pub queued: usize,
    pub unclaimed: usize,
    pub last: Option<Event>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preview {
    pub address: Address,
    /// This is a complete expanded model, including this visit's CSS,
    /// execution facts and resource references.
    pub model: Value,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplayArchive {
    pub schema_version: u32,
    pub initial: VisitKey,
    pub viewport: [u32; 2],
    pub graph: GraphView,
    pub source: SourceProof,
    /// Only included on explicit request. Never resolve a path from this file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_excerpt: Option<String>,
    pub traces: Vec<Trace>,
    pub explicit_steps: usize,
    pub previews: Vec<Preview>,
}

fn checksum(payload: &Value) -> Result<String, &'static str> {
    let bytes = serde_json::to_vec(payload).map_err(|_| INVALID)?;
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err("replay archive exceeds 64 MiB");
    }
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

impl ReplayArchive {
    /// GraphView::project emits one configuration per page in trace order.
    /// A schedule with no arrivals is distinct from an unscheduled execution.
    pub fn deliveries(&self) -> Vec<Option<DeliverySummary>> {
        self.traces
            .iter()
            .flat_map(|trace| &trace.pages)
            .map(|page| {
                let batch = page.deliveries.as_ref()?;
                let cancelled = batch.events.iter().filter(|e| e.cancelled).count();
                let queued = batch.pending.iter().filter(|r| r.due_ms.is_some()).count();
                Some(DeliverySummary {
                    time_ms: page.time_ms,
                    delivered: batch.events.len() - cancelled,
                    cancelled,
                    queued,
                    unclaimed: batch.pending.len() - queued,
                    last: batch.events.iter().rev().find(|e| !e.cancelled).cloned(),
                })
            })
            .collect()
    }

    fn validate(&self) -> Result<(), &'static str> {
        if self.schema_version != 1 || self.graph.schema_version != 1 {
            return Err("unsupported replay archive version");
        }
        if self.viewport.contains(&0)
            || !digest(&self.initial.revision)
            || !(1..=MAX_PREVIEWS).contains(&self.previews.len())
            || self.graph.configurations.len() != self.previews.len()
        {
            return Err(INVALID);
        }
        self.graph.visit(&self.initial)?;
        let graph = GraphView::project(
            &self.graph.component,
            &self.graph.revision,
            self.graph.candidates.clone(),
            &self.traces.iter().collect::<Vec<_>>(),
            self.explicit_steps,
            self.graph.failed.clone(),
            self.graph.unvisited.clone(),
        )?;
        if graph != self.graph {
            return Err(STALE);
        }
        match &self.source {
            SourceProof::Verified { location, sha256 } => {
                if !digest(sha256)
                    || location.line == 0
                    || location.column == 0
                    || location.start >= location.end
                    || location.file.contains([':', '\\'])
                    || location.file.chars().any(char::is_control)
                    || location
                        .file
                        .split('/')
                        .any(|part| matches!(part, "" | "." | ".."))
                    || self.source_excerpt.as_ref().is_some_and(|line| {
                        line.len() > 1024 || line.chars().any(|c| c.is_control() && c != '\t')
                    })
                {
                    return Err("unsupported replay source");
                }
            }
            SourceProof::Missing | SourceProof::Unsupported | SourceProof::Stale => {
                if self.source_excerpt.is_some() {
                    return Err(INVALID);
                }
            }
        }
        for (visit, preview) in graph.configurations.iter().zip(&self.previews) {
            if visit.id != preview.address {
                return Err(STALE);
            }
            let model = SourceModel::from_document(&preview.model)
                .map_err(|_| "unreadable replay preview")?;
            if !model
                .screens
                .iter()
                .any(|screen| screen.component == graph.component)
            {
                return Err("missing component in replay preview");
            }
            let executed = model.executed_document.ok_or("unexecuted replay preview")?;
            let path = visit
                .id
                .replay
                .strip_prefix('r')
                .and_then(|id| id.parse::<usize>().ok())
                .and_then(|id| self.traces.get(id))
                .ok_or(INVALID)?;
            if executed.replay != path.through_visit(visit.id.visit)?.replay {
                return Err(STALE);
            }
        }
        Ok(())
    }

    /// The checksum detects changes to a local recording. It makes no
    /// authenticity claim about archives supplied by someone else.
    pub fn document(self) -> Result<Value, &'static str> {
        self.validate()?;
        let payload = serde_json::to_value(self).map_err(|_| INVALID)?;
        let sha256 = checksum(&payload)?;
        Ok(json!({"replayView":payload,"replaySha256":sha256}))
    }

    pub fn open(mut document: Value) -> Result<Self, &'static str> {
        let payload = document
            .get_mut("replayView")
            .map(Value::take)
            .ok_or(INVALID)?;
        if document["replaySha256"] != checksum(&payload)? {
            return Err(STALE);
        }
        let recorded: Self = serde_json::from_value(payload).map_err(|_| INVALID)?;
        recorded.validate()?;
        Ok(recorded)
    }
}
