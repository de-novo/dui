//! What the user selected (Selection API). Nobody selects anything in a run, so nothing is
//! selected until the page does it, and that is not built: a page that tries ends the run.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{DOCUMENT, SELECTION, missing};

fn none(what: &str) -> Answer {
    Err(format!(
        "InvalidStateError: Failed to execute '{what}' on 'Selection': This Selection object doesn't have any Ranges."
    ))
}
fn nothing(_: u32, _: &[Value]) -> Answer {
    Ok(Value::Undefined)
}

const OWN: &str = "Selection";
#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    // Only the document of the window has one.
    Member("Window|Document", "getSelection", "", Call, |this, _| Ok((this <= DOCUMENT).then_some(SELECTION).into())),
    Member(OWN, "anchorNode", "", Get, |_, _| Ok(Value::Null)),
    Member(OWN, "anchorOffset", "", Get, |_, _| Ok(0.0.into())),
    Member(OWN, "focusNode", "", Get, |_, _| Ok(Value::Null)),
    Member(OWN, "focusOffset", "", Get, |_, _| Ok(0.0.into())),
    Member(OWN, "isCollapsed", "", Get, |_, _| Ok(true.into())),
    Member(OWN, "rangeCount", "", Get, |_, _| Ok(0.0.into())),
    Member(OWN, "type", "", Get, |_, _| Ok("None".into())),
    Member(OWN, "toString", "", Call, |_, _| Ok("".into())),
    Member(OWN, "containsNode", "*", Call, |_, _| Ok(false.into())),
    Member(OWN, "getRangeAt", "u", Call, |_, a| Err(format!("IndexSizeError: Failed to execute 'getRangeAt' on 'Selection': {} is not a valid index.", a[0].number()))),
    Member(OWN, "removeAllRanges", "", Call, nothing),
    Member(OWN, "empty", "", Call, nothing),
    Member(OWN, "deleteFromDocument", "", Call, nothing),
    Member(OWN, "collapse", "*", Call, collapse),
    Member(OWN, "setPosition", "*", Call, collapse),
    Member(OWN, "collapseToStart", "", Call, |_, _| none("collapseToStart")),
    Member(OWN, "collapseToEnd", "", Call, |_, _| none("collapseToEnd")),
    Member(OWN, "extend", "*", Call, |_, _| none("extend")),
];
fn collapse(_: u32, arguments: &[Value]) -> Answer {
    match arguments[0] {
        Value::Null => Ok(Value::Undefined),
        _ => missing("Selection.collapse to a node"),
    }
}
