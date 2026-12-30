//! What the user selected (Selection API). Nobody selects anything in a run, so nothing is
//! selected until the page does it, and that is not built: a page that tries ends the run.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{DOCUMENT, Object, SELECTION, dom, missing};

fn none(what: &str) -> Answer {
    Err(format!(
        "InvalidStateError: Failed to execute '{what}' on 'Selection': This Selection object doesn't have any Ranges."
    ))
}
fn nothing(_: u32, _: &[Value]) -> Answer {
    Ok(Value::Undefined)
}

/// The editor measures two endpoints in one text. The host reads only their
/// common ancestor. Offsets themselves are never returned or used as geometry.
#[derive(Default)]
pub(super) struct TextRange {
    pub node: Option<u32>,
    version: u64,
    start: bool,
    end: bool,
}
fn boundary(this: u32, args: &[Value], start: bool) -> Answer {
    let id = args[0].object().ok_or("TypeError: Expected a node")?;
    dom(|d| {
        let super::tree::Kind::Text(text) = &d.node(id)?.kind else {
            return missing("Range boundary outside text");
        };
        if args[1].number() as usize > text.encode_utf16().count() {
            return Err("IndexSizeError: Offset exceeds the text length.".into());
        }
        let Some(Object::Range(range)) = d.objects.get_mut(this as usize) else {
            return Err("TypeError: Expected a Range".into());
        };
        if range.node.is_some_and(|old| old != id) {
            return missing("Range across different nodes");
        }
        if range.version != d.version {
            range.start = false;
            range.end = false;
        }
        range.version = d.version;
        range.node = Some(id);
        range.start |= start;
        range.end |= !start;
        Ok(Value::Undefined)
    })
}
fn ancestor(this: u32, _: &[Value]) -> Answer {
    dom(|d| match d.object(this) {
        Some(Object::Range(r)) if r.version == d.version && r.start && r.end => Ok(r.node.into()),
        _ => missing("Range.commonAncestorContainer without two current text boundaries"),
    })
}

fn set_axis(id: u32, axis: usize, value: f64) -> Answer {
    dom(|d| {
        let Some(Object::Rect(v)) = d.objects.get_mut(id as usize) else {
            return Err("TypeError: Expected a DOMRect".into());
        };
        v[axis] = value;
        Ok(Value::Undefined)
    })
}
fn rect(id: u32, read: fn([f64; 4]) -> f64) -> Answer {
    dom(|d| match d.object(id) {
        Some(Object::Rect(values)) => Ok(read(*values).into()),
        _ => Err("TypeError: Expected a DOMRect".into()),
    })
}

const OWN: &str = "Selection";
#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("DOMRect", "", "EEEE", New, |_, a| Ok(dom(|d| Value::Object(d.add(Object::Rect(std::array::from_fn(|i| a[i].number()))))))),
    Member("DOMRect", "x", "e", Set, |id,a|set_axis(id,0,a[0].number())),
    Member("DOMRect", "x", "", Get, |id,_|rect(id, |v|v[0])),
    Member("DOMRect", "y", "e", Set, |id,a|set_axis(id,1,a[0].number())),
    Member("DOMRect", "y", "", Get, |id,_|rect(id, |v|v[1])),
    Member("DOMRect", "width", "e", Set, |id,a|set_axis(id,2,a[0].number())),
    Member("DOMRect", "width", "", Get, |id,_|rect(id, |v|v[2])),
    Member("DOMRect", "height", "e", Set, |id,a|set_axis(id,3,a[0].number())),
    Member("DOMRect", "height", "", Get, |id,_|rect(id, |v|v[3])),
    Member("DOMRectReadOnly", "left", "", Get, |id,_|rect(id, |[x,_,w,_]|if w<0.0{x+w}else{x})),
    Member("DOMRectReadOnly", "right", "", Get, |id,_|rect(id, |[x,_,w,_]|if w<0.0{x}else{x+w})),
    Member("DOMRectReadOnly", "top", "", Get, |id,_|rect(id, |[_,y,_,h]|if h<0.0{y+h}else{y})),
    Member("DOMRectReadOnly", "bottom", "", Get, |id,_|rect(id, |[_,y,_,h]|if h<0.0{y}else{y+h})),
    Member("Document", "createRange", "", Call, |_, _| Ok(dom(|d| Value::Object(d.add(Object::Range(TextRange::default())))))),
    Member("Range", "setStart", "ou", Call, |this,a| boundary(this,a,true)),
    Member("Range", "setEnd", "ou", Call, |this,a| boundary(this,a,false)),
    Member("Range", "commonAncestorContainer", "", Get, ancestor),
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
