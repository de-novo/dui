//! Ranges and what is selected (DOM standard, "Ranges", and the Selection API). Nobody selects
//! anything in a run, so nothing is selected until the page does it: an editor puts its caret
//! somewhere, and a copy button selects what it copies. Both ends of a range are in one node.
//! Everything else ends the run.
use super::members::{Kind::*, Member};
use super::tree::Kind;
use super::value::{Answer, Value};
use super::window::Task;
use super::{DOCUMENT, Dom, Object, SELECTION, dom, missing};

/// The host reads the common ancestor for the geometry of a range. No offset is used as geometry.
#[derive(Default)]
pub(super) struct TextRange {
    pub node: Option<u32>,
    start: Option<usize>,
    end: Option<usize>,
}
impl TextRange {
    fn each_end(&mut self, change: impl Fn(usize) -> usize) {
        self.start = self.start.map(&change);
        self.end = self.end.map(&change);
    }
}
/// The range that the page selected.
pub(super) struct Selected {
    pub range: u32,
    /// The focus is at its start.
    is_backwards: bool,
}

/// How a range follows the tree (DOM standard, "live range").
impl Dom {
    fn each_range(&mut self, change: impl Fn(&Self, u32, &mut TextRange)) {
        for at in 0..self.ranges.len() {
            let id = self.ranges[at];
            let Ok(own) = self.text_range(id) else {
                continue;
            };
            let mut range = std::mem::take(own);
            if let Some(node) = range.node {
                change(self, node, &mut range);
            }
            if let Ok(own) = self.text_range(id) {
                *own = range;
            }
        }
    }
    /// Before a node leaves its parent.
    pub fn ranges_leave(&mut self, removed: u32) {
        let Some(parent) = self.parent(removed).filter(|_| !self.ranges.is_empty()) else {
            return;
        };
        let index = self
            .children(parent)
            .take_while(|id| *id != removed)
            .count();
        self.each_range(|dom, node, range| {
            if node == parent {
                range.each_end(|at| at - usize::from(at > index));
            } else if dom.ancestors(node).any(|id| id == removed) {
                range.node = Some(parent);
                range.each_end(|_| index);
            }
        });
    }
    /// Before a node gets more children.
    pub fn ranges_grow(&mut self, parent: u32, before: u32, count: usize) {
        if self.ranges.is_empty() {
            return;
        }
        let index = self.children(parent).take_while(|id| *id != before).count();
        self.each_range(|_, node, range| {
            if node == parent {
                range.each_end(|at| if at > index { at + count } else { at });
            }
        });
    }
    /// The units of a text between `from` and `to` become others.
    pub fn ranges_edit(&mut self, text: u32, from: usize, to: usize, new: &str) {
        self.each_range(|_, node, range| {
            if node == text {
                range.each_end(|at| match at {
                    _ if at <= from => at,
                    _ if at <= to => from,
                    _ => at - (to - from) + new.encode_utf16().count(),
                });
            }
        });
    }
    /// After a split or a join the ends can be in two nodes. No page of ours asks for them then.
    pub fn ranges_forget(&mut self, is_lost: impl Fn(u32) -> bool) {
        self.each_range(|_, node, range| {
            if is_lost(node) {
                *range = TextRange::default();
            }
        });
    }
    fn text_range(&mut self, id: u32) -> Answer<&mut TextRange> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Range(range)) => Ok(range),
            _ => Err("TypeError: Expected a Range".into()),
        }
    }
    /// The node of a range and its two ends there.
    fn ends(&mut self, id: u32) -> Answer<(u32, usize, usize)> {
        match self.text_range(id)? {
            TextRange {
                node: Some(node),
                start: Some(start),
                end: Some(end),
            } => Ok((*node, *start, *end)),
            _ => missing("Range without two boundaries in one node"),
        }
    }
    /// How far an end can be in a node.
    fn last_offset(&self, node: u32) -> Answer<usize> {
        Ok(match &self.node(node)?.kind {
            Kind::Text(data) | Kind::Comment(data) => data.encode_utf16().count(),
            Kind::Doctype(_) => {
                return Err("InvalidNodeTypeError: A doctype has no contents.".into());
            }
            Kind::Document(_) | Kind::Element(_) | Kind::Fragment | Kind::Shadow(_) => {
                self.children(node).count()
            }
        })
    }
    fn boundary(&self, node: &Value, offset: &Value) -> Answer<(u32, usize)> {
        let node = node.object().ok_or("TypeError: Expected a node")?;
        let offset = offset.number() as usize;
        if offset > self.last_offset(node)? {
            return Err("IndexSizeError: The offset is past the end of the node.".into());
        }
        Ok((node, offset))
    }
    /// The page hears of a new selection in a task of its own, once for all changes until then.
    fn tell_selection(&mut self) -> Answer<()> {
        let is_told = |task: &Task| matches!(task, Task::Fire(DOCUMENT, "selectionchange", _));
        if self.tasks.iter().flatten().any(is_told) {
            return Ok(());
        }
        self.later(Task::Fire(DOCUMENT, "selectionchange", false))
    }
    fn deselect(&mut self) -> Answer {
        if self.selected.take().is_some() {
            self.tell_selection()?;
        }
        Ok(Value::Undefined)
    }
    /// The page moved the ends of this range.
    fn tell_range(&mut self, range: u32) -> Answer {
        if self.selected.as_ref().is_some_and(|own| own.range == range) {
            self.tell_selection()?;
        }
        Ok(Value::Undefined)
    }
    fn select(&mut self, range: u32, is_backwards: bool) -> Answer<()> {
        let (node, ..) = self.ends(range)?;
        if self.root(node) == DOCUMENT {
            self.selected = Some(Selected {
                range,
                is_backwards,
            });
            self.tell_selection()?;
        } else if self.is_connected(node) {
            return missing("selection in a shadow tree");
        }
        Ok(())
    }
    /// The anchor and the focus: a node and two offsets.
    fn selection(&mut self) -> Answer<Option<(u32, usize, usize)>> {
        let Some(Selected {
            range,
            is_backwards,
        }) = self.selected
        else {
            return Ok(None);
        };
        let (node, start, end) = self.ends(range)?;
        if self.root(node) != DOCUMENT {
            self.selected = None;
            return Ok(None);
        }
        Ok(Some(if is_backwards {
            (node, end, start)
        } else {
            (node, start, end)
        }))
    }
    fn text_between(&self, node: u32, start: usize, end: usize) -> Answer<String> {
        Ok(match &self.node(node)?.kind {
            Kind::Text(data) => {
                let units: Vec<_> = data.encode_utf16().skip(start).take(end - start).collect();
                String::from_utf16_lossy(&units)
            }
            Kind::Comment(_) => String::new(),
            Kind::Document(_)
            | Kind::Doctype(_)
            | Kind::Element(_)
            | Kind::Fragment
            | Kind::Shadow(_) => self
                .children(node)
                .skip(start)
                .take(end - start)
                .filter(|id| !matches!(self.node(*id).map(|n| &n.kind), Ok(Kind::Comment(_))))
                .map(|id| self.text_of(id))
                .collect(),
        })
    }
}

fn create(node: Option<u32>, start: Option<usize>, end: Option<usize>) -> u32 {
    dom(|d| {
        let new = d.add(Object::Range(TextRange { node, start, end }));
        d.ranges.push(new);
        new
    })
}
fn set_boundary(this: u32, args: &[Value], is_start: bool) -> Answer {
    dom(|d| {
        let (node, at) = d.boundary(&args[0], &args[1])?;
        let range = d.text_range(this)?;
        if range.node.is_some_and(|old| old != node) {
            return missing("Range across different nodes");
        }
        range.node = Some(node);
        if is_start {
            range.start = Some(at);
            range.end = range.end.map(|end| end.max(at));
        } else {
            range.end = Some(at);
            range.start = range.start.map(|start| start.min(at));
        }
        d.tell_range(this)
    })
}
fn select_contents(this: u32, args: &[Value]) -> Answer {
    dom(|d| {
        let (node, _) = d.boundary(&args[0], &0.0.into())?;
        let end = Some(d.last_offset(node)?);
        *d.text_range(this)? = TextRange {
            node: Some(node),
            start: Some(0),
            end,
        };
        d.tell_range(this)
    })
}
fn collapse_range(this: u32, args: &[Value]) -> Answer {
    dom(|d| {
        let (_, start, end) = d.ends(this)?;
        let at = Some(if args[0].is_true() { start } else { end });
        let range = d.text_range(this)?;
        (range.start, range.end) = (at, at);
        d.tell_range(this)
    })
}
fn ancestor(this: u32, _: &[Value]) -> Answer {
    dom(|d| Ok(Value::Object(d.ends(this)?.0)))
}
fn range_text(this: u32, _: &[Value]) -> Answer {
    dom(|d| {
        let (node, start, end) = d.ends(this)?;
        Ok(d.text_between(node, start, end)?.into())
    })
}

/// An answer about the selection, or this one while nothing is selected.
fn selected(none: impl Into<Value>, read: fn(&mut Dom, (u32, usize, usize)) -> Answer) -> Answer {
    dom(|d| match d.selection()? {
        Some(ends) => read(d, ends),
        None => Ok(none.into()),
    })
}
/// What is only built while nothing is selected.
fn unselected(what: &str, answer: Answer) -> Answer {
    match dom(Dom::selection)? {
        Some(_) => missing(&format!("Selection.{what} of a selected range")),
        None => answer,
    }
}
fn none(what: &str) -> Answer {
    unselected(
        what,
        Err(format!(
            "InvalidStateError: Failed to execute '{what}' on 'Selection': This Selection object doesn't have any Ranges."
        )),
    )
}
fn deselect(_: u32, _: &[Value]) -> Answer {
    dom(Dom::deselect)
}
fn set_ends(_: u32, args: &[Value]) -> Answer {
    let (node, from, to) = dom(|d| {
        let (node, from) = d.boundary(&args[0], &args[1])?;
        let (other, to) = d.boundary(&args[2], &args[3])?;
        if node != other {
            return missing("Selection.setBaseAndExtent across different nodes");
        }
        Ok((node, from, to))
    })?;
    let range = create(Some(node), Some(from.min(to)), Some(from.max(to)));
    dom(|d| d.select(range, to < from))?;
    Ok(Value::Undefined)
}
fn add_range(_: u32, args: &[Value]) -> Answer {
    let range = args[0].object().ok_or("TypeError: Expected a Range")?;
    dom(|d| {
        if d.selection()?.is_none() {
            d.select(range, false)?;
        }
        Ok(Value::Undefined)
    })
}
fn remove_range(_: u32, args: &[Value]) -> Answer {
    dom(|d| {
        if d.selected.as_ref().map(|own| own.range) != args[0].object() {
            return Err("NotFoundError: This range is not selected.".into());
        }
        d.deselect()
    })
}
fn range_at(_: u32, args: &[Value]) -> Answer {
    let index = args[0].number();
    dom(|d| match (d.selection()?, &d.selected) {
        (Some(_), Some(own)) if index == 0.0 => Ok(Value::Object(own.range)),
        _ => Err(format!(
            "IndexSizeError: Failed to execute 'getRangeAt' on 'Selection': {index} is not a valid index."
        )),
    })
}
fn collapse(_: u32, arguments: &[Value]) -> Answer {
    match arguments[0] {
        Value::Null => deselect(0, &[]),
        _ => missing("Selection.collapse to a node"),
    }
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
    Member("Document", "createRange", "", Call, |_, _| Ok(Value::Object(create(None, None, None)))),
    Member("Range", "setStart", "ou", Call, |this,a| set_boundary(this, a,true)),
    Member("Range", "setEnd", "ou", Call, |this,a| set_boundary(this, a,false)),
    Member("Range", "commonAncestorContainer", "", Get, ancestor),
    Member("Range", "selectNodeContents", "o", Call, select_contents),
    Member("Range", "collapse", "B", Call, collapse_range),
    Member("Range", "toString", "", Call, range_text),
    // Only the document of the window has one.
    Member("Window|Document", "getSelection", "", Call, |this, _| Ok((this <= DOCUMENT).then_some(SELECTION).into())),
    Member(OWN, "anchorNode", "", Get, |_, _| selected(Value::Null, |_, (node, ..)| Ok(Value::Object(node)))),
    Member(OWN, "anchorOffset", "", Get, |_, _| selected(0.0, |_, (_, from, _)| Ok(from.into()))),
    Member(OWN, "focusNode", "", Get, |_, _| selected(Value::Null, |_, (node, ..)| Ok(Value::Object(node)))),
    Member(OWN, "focusOffset", "", Get, |_, _| selected(0.0, |_, (_, _, to)| Ok(to.into()))),
    Member(OWN, "isCollapsed", "", Get, |_, _| selected(true, |_, (_, from, to)| Ok((from == to).into()))),
    Member(OWN, "rangeCount", "", Get, |_, _| selected(0.0, |_, _| Ok(1.0.into()))),
    Member(OWN, "type", "", Get, |_, _| selected("None", |_, (_, from, to)| Ok(if from == to { "Caret" } else { "Range" }.into()))),
    Member(OWN, "toString", "", Call, |_, _| selected("", |_, (_, from, to)| if from == to { Ok("".into()) } else { missing("Selection.toString of a selected range") })),
    Member(OWN, "containsNode", "*", Call, |_, _| unselected("containsNode", Ok(false.into()))),
    Member(OWN, "getRangeAt", "u", Call, range_at),
    Member(OWN, "setBaseAndExtent", "ouou", Call, set_ends),
    Member(OWN, "addRange", "o", Call, add_range),
    Member(OWN, "removeRange", "o", Call, remove_range),
    Member(OWN, "removeAllRanges", "", Call, deselect),
    Member(OWN, "empty", "", Call, deselect),
    Member(OWN, "deleteFromDocument", "", Call, |_, _| unselected("deleteFromDocument", Ok(Value::Undefined))),
    Member(OWN, "collapse", "*", Call, collapse),
    Member(OWN, "setPosition", "*", Call, collapse),
    Member(OWN, "collapseToStart", "", Call, |_, _| none("collapseToStart")),
    Member(OWN, "collapseToEnd", "", Call, |_, _| none("collapseToEnd")),
    Member(OWN, "extend", "*", Call, |_, _| none("extend")),
];
