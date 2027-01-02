//! A wrapped inline block aligns its last line by default. The adjacent
//! text makes the change to the first baseline visible.
use super::{Value, color, json, keyword, px};

pub(super) fn table() -> Value {
    json!({"rows":{"baselineSource":{"scene":"lines","sample":keyword("first"),"contrast":keyword("last")}},
    "scenes":{"lines":[{"style":{"background":color("#eeeeee")},"children":[
        {"tag":"span","style":{},"text":"A "},
        {"tag":"span","target":true,"style":{"display":keyword("inline-block"),"width":px(50.),"background":color("#ddddff")},"text":"one two"},
        {"tag":"span","style":{},"text":" B"}
    ]}]}})
}

#[test]
fn default_and_last_contrast_with_the_first_line() -> crate::Result<()> {
    for choice in ["auto", "last"] {
        let row = super::draw(
            &json!({"id":format!("style.baselineSource={choice}"),"property":"baselineSource","value":{"kind":"keyword","keyword":choice}}),
        )?;
        let view = &row["spec"]["views"][0];
        let reference = view["referenceHtml"].as_str().expect("reference");
        let baseline = view["baselineHtml"].as_str().expect("baseline");
        assert!(reference.contains(&format!(
            "baseline-source: first; baseline-source: {choice}"
        )));
        assert!(baseline.contains("baseline-source: first"));
        assert!(!baseline.contains(&format!("baseline-source: {choice}")));
    }
    Ok(())
}
