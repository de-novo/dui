//! Join each observed boundary to the existing checked replay and request ledger.
use super::record_evidence;
use dui_core::state_machine::recorded::{RequestOutcome, RequestSource, Trace};
use serde::Deserialize;
use serde_json::Value;

pub(super) fn record(output: &mut Value, schedule: Option<&Value>) -> Result<(), &'static str> {
    let invalid = "missing or inconsistent replay observations";
    let trace = Trace {
        replay: output
            .get("replay")
            .map(dui_core::action_replay::ReplayEvidence::deserialize)
            .transpose()
            .map_err(|_| invalid)?,
        pages: Vec::deserialize(&output["replayPages"]).map_err(|_| invalid)?,
    };
    trace.validate()?;
    crate::source_inputs::schedule::verify(schedule, &trace)?;
    for request in trace.pages.iter().flat_map(|page| &page.requests) {
        let ledger = match request.outcome {
            RequestOutcome::Answered => "answered",
            RequestOutcome::Failed => "failed",
            RequestOutcome::Pending => continue,
        };
        let index = request.ledger_index.ok_or(invalid)?;
        let entry = &output["network"][ledger][index];
        let source = match entry["source"].as_str() {
            Some("declared") => RequestSource::Declared,
            Some("state") => RequestSource::State,
            Some("local-file") => RequestSource::LocalFile,
            _ => RequestSource::Other,
        };
        if !matches!(entry["type"].as_str(), Some("fetch" | "XMLHttpRequest"))
            || source != request.source
            || request.http_status.map(u64::from) != entry["status"].as_u64()
        {
            return Err(invalid);
        }
    }
    let pages = output["replayPages"].take();
    record_evidence(output, "replayPages", pages);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn output() -> Value {
        json!({
            "network":{
                "answered":[{"type":"fetch","source":"state","status":503}],
                "failed":[{"type":"XMLHttpRequest","source":"declared"}]
            },
            "replayPages":[{
                "markupSha256":"b".repeat(64),"timeMs":0,"controls":[],"omittedControls":0,
                "requests":[
                    {"outcome":"failed","source":"declared","ledgerIndex":0},
                    {"outcome":"answered","source":"state","ledgerIndex":0,"httpStatus":503}
                ]
            }],
            "metrics":{}
        })
    }

    #[test]
    fn replay_evidence_requires_the_matching_ledger_entry() {
        let mut valid = output();
        record(&mut valid, None).expect("matches both ledgers");
        assert_eq!(valid["metrics"]["replayPages"], output()["replayPages"]);
        for (field, wrong) in [
            ("source", json!("declared")),
            ("type", json!("script")),
            ("status", json!(200)),
            ("status", Value::Null),
        ] {
            let mut invalid = output();
            invalid["network"]["answered"][0][field] = wrong;
            assert!(record(&mut invalid, None).is_err());
            assert_eq!(invalid["metrics"], json!({}));
        }
        let mut invalid = output();
        invalid["network"]["failed"] = json!([]);
        assert!(record(&mut invalid, None).is_err());
    }
}
