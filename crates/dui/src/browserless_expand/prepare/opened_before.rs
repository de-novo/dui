//! Owns what a followed page asked the storage for when it opened without a session. A save that
//! breaks the page is told from an application that cannot start without a session: it asks for
//! nothing new. The search for a session, which takes several runs, is left out then, so that the
//! error shows at once and the repair is not kept waiting.

use super::{
    super::request::PrepareModelRequest,
    cache_file,
    opening::request_key,
    plan::ExecutionPlan,
    session_search::{Chosen, Session},
};
use serde_json::Value;
use std::{collections::BTreeSet, path::PathBuf};

/// Changes when the meaning of an entry does.
const FOLDER: &str = "plain-openings/v1";

type Reads = BTreeSet<(String, String)>;

/// Keeps what `chosen` asked for, or forgets it when the page needed a session.
pub(super) fn remember(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan, chosen: &Chosen) {
    let Some(place) = place(request, plan) else {
        return;
    };
    if matches!(chosen.session, Session::None) && chosen.offered.is_none() {
        cache_file::write(&place, &stored_reads(&chosen.run.output));
    } else {
        cache_file::remove(&place);
    }
}

/// Whether the page opened before and `output` shows that its own code broke since.
pub(super) fn broke_since(
    request: &PrepareModelRequest<'_>,
    plan: &ExecutionPlan,
    output: &Value,
) -> bool {
    place(request, plan)
        .and_then(|place| cache_file::read::<Reads>(&place))
        .is_some_and(|before| threw(output) && stored_reads(output).is_subset(&before))
}

fn place(request: &PrepareModelRequest<'_>, plan: &ExecutionPlan) -> Option<PathBuf> {
    let is_followed = plan.context.served;
    is_followed.then(|| cache_file::place(FOLDER, &request_key(request, plan)?))?
}

/// Whether an error stopped a part of the page, also one that a library reported in its place.
fn threw(output: &Value) -> bool {
    let raised = output["errors"].as_array();
    output["moduleError"].is_object() || raised.is_some_and(|errors| !errors.is_empty())
}

/// The areas and keys of the storage that a run asked for, whether something was there or not.
fn stored_reads(output: &Value) -> Reads {
    let reads = output["storageReads"].as_array().into_iter().flatten();
    let name = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    reads
        .map(|read| (name(&read["area"]), name(&read["key"])))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{stored_reads, threw};
    use serde_json::json;

    #[test]
    fn an_error_of_the_page_is_told_from_a_page_that_is_missing_something() {
        assert!(threw(&json!({"moduleError": {"message": "a"}})));
        assert!(threw(&json!({"errors": [{"message": "a"}]})));
        let silent = json!({"moduleError": null, "errors": [], "loggedErrors": [{"message": "a"}]});
        assert!(!threw(&silent));
    }

    #[test]
    fn a_page_that_breaks_early_asks_for_less_and_a_new_session_for_more() {
        let asks = |keys: &[&str]| {
            let reads = keys
                .iter()
                .map(|key| json!({"area": "localStorage", "key": key, "present": false}));
            stored_reads(&json!({"storageReads": reads.collect::<Vec<_>>()}))
        };
        let before = asks(&["theme", "sidebar"]);
        assert!(asks(&[]).is_subset(&before));
        assert!(asks(&["theme"]).is_subset(&before));
        assert!(!asks(&["theme", "account"]).is_subset(&before));
    }
}
