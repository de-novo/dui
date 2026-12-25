//! Owns what the report says about the rounds between an execution and its layout.

use super::{
    super::{
        container_fixed_point::ContainerFixedPointExpansion, evidence_values::record_evidence,
    },
    first_run::RecoveredReads,
};
use serde_json::{Value, json};

/// How often an execution is measured at most.
pub(super) const MAX_ROUNDS: u32 = 4;

#[derive(Default)]
pub(super) struct BridgeReport {
    pub(super) rounds: Vec<Value>,
    pub(super) converged: bool,
    pub(super) stop_reason: Option<String>,
    pub(super) limit_evidence: Option<Value>,
    /// What became of the answers that the first execution started with.
    pub(super) start: Option<String>,
}

impl BridgeReport {
    pub(super) fn attach(self, output: &mut Value, recovered: &RecoveredReads) {
        let archived_fonts = self
            .rounds
            .iter()
            .any(|round| round["fontAdvances"]["archivedRuns"].as_u64().unwrap_or(0) > 0);
        let bundled = self
            .rounds
            .iter()
            .any(|round| round["fontAdvances"]["bundledRuns"].as_u64().unwrap_or(0) > 0);
        let mut bridge = json!({
            "measurer": if bundled && archived_fonts {
                "dui-layout archived and bundled font advances with deterministic fallback"
            } else if bundled {
                "dui-layout bundled font advances with deterministic fallback"
            } else if archived_fonts {
                "dui-layout archived font advances with deterministic fallback"
            } else {
                "dui-layout deterministic text measurer"
            },
            "maxRounds": MAX_ROUNDS,
            "converged": self.converged,
            "stopReason": self.stop_reason,
            "rounds": self.rounds,
        });
        if !recovered.rectangles.is_empty() {
            bridge["recoveredRectangleSites"] = json!(recovered.rectangles.len());
            if !recovered.sizes.is_empty() {
                bridge["recoveredSizeReads"] = json!(recovered.sizes.len());
            }
        }
        if let Some(start) = self.start {
            bridge["startingAnswers"] = json!(start);
        }
        if let Some(evidence) = self.limit_evidence {
            bridge["limitEvidence"] = evidence;
        }
        record_evidence(output, "layoutBridge", bridge);
    }
}

pub(super) fn round_evidence(
    mut evidence: Value,
    feedback: &Value,
    containers: &ContainerFixedPointExpansion,
    fixed_point: bool,
) -> Value {
    let count = |name: &str| {
        feedback
            .get("counts")
            .and_then(|counts| counts.get(name))
            .cloned()
            .unwrap_or(json!(0))
    };
    evidence["knownBoxes"] = count("known");
    evidence["fontAdvances"] = feedback["fontAdvances"].clone();
    evidence["sizeOnlyBoxes"] = feedback["counts"]["sizeOnly"].clone();
    evidence["unresolvedMeasurements"] = count("unresolved");
    evidence["unresolvedMeasurementEvidence"] = feedback
        .get("unresolved")
        .cloned()
        .unwrap_or_else(|| json!([]));
    evidence["containerQueryRounds"] = json!(containers.rounds);
    evidence["containerQueryFixedPoint"] = json!(containers.converged);
    evidence["containerInlineSizes"] = json!(containers.proven_container_inline_sizes);
    evidence["containerLayoutError"] = json!(containers.layout_error);
    evidence["fixedPoint"] = json!(fixed_point);
    evidence
}
