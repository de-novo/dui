use crate::expanded::expanded_text_by_id;
use serde_json::Value;
use std::{fs, path::Path};

pub(crate) fn plan() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/choices.json"
    ))
    .expect("choice inputs")
}
pub(crate) fn expected() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/choices-expected.json"
    ))
    .expect("native observations")
}

pub(crate) fn assert_output(path: &Path) {
    let expanded = fs::read_to_string(path).expect("expanded");
    for (id, field) in [("result", "text"), ("events", "events")] {
        assert_eq!(
            expanded_text_by_id(&expanded, "index.html#document", id).expect("app output"),
            expected()[field],
            "{field}"
        );
    }
}
