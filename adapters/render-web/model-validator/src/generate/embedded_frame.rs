//! Chrome 161 keeps the default object size of an iframe even when its
//! document is smaller. Only the comparison baseline fits the document.
use super::{Value, color, json, keyword, px};

pub(super) fn table() -> Value {
    json!({"rows":{"embeddedContentSizing":{"scene":"frame","sample":keyword("content-height"),
    "contrast":keyword("auto"),"keywords":{"auto":keyword("content-width")}}},
    "scenes":{"frame":[{"target":true,"tag":"iframe","style":{
        "display":keyword("block"),"width":keyword("auto"),"height":keyword("auto"),
        "borderWidth":px(4.),"borderStyle":keyword("solid"),"borderColor":color("#0000aa")
    }}]}})
}

// The reference document contains no scripts, resources or visible ink.
pub(super) const DOCUMENT: &str = concat!(
    " srcdoc=\"&lt;!doctype html&gt;&lt;html style=&quot;overflow:hidden&quot;&gt;",
    "&lt;body style=&quot;margin:0&quot;&gt;&lt;div style=&quot;width:120px;height:70px&quot;&gt;",
    "&lt;/div&gt;&lt;/body&gt;&lt;/html&gt;\""
);

#[test]
fn only_the_baseline_fits_the_small_document() -> crate::Result<()> {
    for choice in [
        "auto",
        "content-width",
        "content-height",
        "content-block-size",
        "content-inline-size",
    ] {
        let row = super::draw(
            &json!({"id":format!("style.embeddedContentSizing={choice}"),
            "property":"embeddedContentSizing","value":{"kind":"keyword","keyword":choice}}),
        )?;
        let views = row["spec"]["views"].as_array().expect("views");
        assert_eq!(views.len(), 2);
        for view in views {
            let reference = view["referenceHtml"].as_str().expect("reference");
            let baseline = view["baselineHtml"].as_str().expect("baseline");
            for html in [reference, baseline] {
                assert!(html.contains(&format!("<iframe{DOCUMENT}")));
                assert!(html.contains("width: auto; height: auto"));
            }
            assert!(reference.contains(&format!("frame-sizing: {choice}")));
            assert!(!reference.contains("width: 120px; height: 70px"));
            assert!(baseline.contains("width: 120px; height: 70px"));
        }
    }
    Ok(())
}
