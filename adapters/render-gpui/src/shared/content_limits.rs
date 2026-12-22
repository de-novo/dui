//! Element content the shared layout cannot place yet.
//!
//! `dui-layout` has no ruby formatting context (CSS Ruby 1 §2) and no MathML layout
//! (MathML Core §3). Their content is still laid out as ordinary inline text, so the
//! report names the element once instead of hiding that the boxes differ.

use crate::RenderIssue;
use serde_json::Value;

pub(crate) const RUBY_REASON: &str = "ruby annotations are not laid out above or below their base (CSS Ruby 1 §2); <rt> text stays in the line after its base";
pub(crate) const MATH_REASON: &str = "MathML layout is not implemented (MathML Core §3); <math> content is laid out as plain inline text";

/// The issue for a node whose content the shared layout places differently.
pub(crate) fn issue(node: &Value) -> Option<RenderIssue> {
    let tag = node.get("tag").and_then(Value::as_str)?;
    let reason = if tag.eq_ignore_ascii_case("ruby") {
        RUBY_REASON
    } else if tag.eq_ignore_ascii_case("math") {
        MATH_REASON
    } else {
        return None;
    };
    Some(RenderIssue {
        property: "display".to_owned(),
        text: tag.to_ascii_lowercase(),
        reason: reason.to_owned(),
        unrenderable: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ruby_and_math_are_reported_once_per_element() {
        let ruby = issue(&json!({"kind": "element", "tag": "ruby"})).expect("ruby issue");
        assert_eq!(ruby.reason, RUBY_REASON);
        assert!(ruby.unrenderable);
        let math = issue(&json!({"kind": "element", "tag": "MATH"})).expect("math issue");
        assert_eq!(math.text, "math");
        assert!(issue(&json!({"kind": "element", "tag": "rt"})).is_none());
        assert!(issue(&json!({"kind": "element", "tag": "span"})).is_none());
    }
}
