//! Ranges and what is selected (DOM standard, "Ranges", and the Selection API). Nobody selects
//! anything in a run, so nothing is selected until the page does it: an editor puts its caret
//! somewhere, and a copy button selects what it copies. The text between two nodes is not built.
//! Everything else that is missing ends the run.
use super::members::{Kind::*, Member};
use super::tree::Kind;
use super::value::{Answer, Value};
use super::window::Task;
use super::{DOCUMENT, Dom, Object, SELECTION, dom, missing};
use std::cmp::Ordering;

/// A node and an offset in it.
type Boundary = (u32, usize);
/// The host reads the common ancestor for the geometry of a range. No offset is used as geometry.
#[derive(Clone, Copy)]
pub(super) struct TextRange {
    start: Boundary,
    end: Boundary,
}
impl TextRange {
    pub fn nodes(&self) -> [u32; 2] {
        [self.start.0, self.end.0]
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
    fn each_end(&mut self, change: impl Fn(&Self, Boundary) -> Boundary) {
        for at in 0..self.ranges.len() {
            let id = self.ranges[at];
            let Ok(&mut TextRange { start, end }) = self.text_range(id) else {
                continue;
            };
            let (start, end) = (change(self, start), change(self, end));
            if let Ok(own) = self.text_range(id) {
                *own = TextRange { start, end };
            }
        }
    }
    fn index_of(&self, node: u32) -> usize {
        std::iter::successors(self.previous(node), |id| self.previous(*id)).count()
    }
    /// Before a node leaves its parent.
    pub fn ranges_leave(&mut self, removed: u32) {
        let Some(parent) = self.parent(removed).filter(|_| !self.ranges.is_empty()) else {
            return;
        };
        let index = self.index_of(removed);
        self.each_end(|dom, (node, at)| {
            if node == parent {
                (node, at - usize::from(at > index))
            } else if dom.ancestors(node).any(|id| id == removed) {
                (parent, index)
            } else {
                (node, at)
            }
        });
    }
    /// Before a node gets more children.
    pub fn ranges_grow(&mut self, parent: u32, before: u32, count: usize) {
        if self.ranges.is_empty() {
            return;
        }
        let index = self.children(parent).take_while(|id| *id != before).count();
        self.each_end(|_, (node, at)| {
            (
                node,
                at + if node == parent && at > index {
                    count
                } else {
                    0
                },
            )
        });
    }
    /// The units of a text between `from` and `to` become others.
    pub fn ranges_edit(&mut self, text: u32, from: usize, to: usize, new: &str) {
        self.each_end(|_, (node, at)| match at {
            _ if node != text || at <= from => (node, at),
            _ if at <= to => (node, from),
            _ => (node, at - (to - from) + new.encode_utf16().count()),
        });
    }
    /// After the rest of a text from `at` on became the text that follows it.
    pub fn ranges_split(&mut self, text: u32, at: usize, rest: u32) {
        let after = self
            .parent(text)
            .map(|parent| (parent, self.index_of(text) + 1));
        self.each_end(|_, end| match end {
            (node, own) if node == text && own > at => (rest, own - at),
            (node, own) if Some(end) == after => (node, own + 1),
            _ => end,
        });
    }
    /// Before a text leaves because its contents now stand in `first`, from `length` on.
    pub fn ranges_join(&mut self, first: u32, length: usize, joined: u32) {
        let place = self
            .parent(joined)
            .map(|parent| (parent, self.index_of(joined)));
        self.each_end(|_, end| match end {
            (node, own) if node == joined => (first, length + own),
            _ if Some(end) == place => (first, length),
            _ => end,
        });
    }
    /// Where the first boundary stands to the second one, in one tree.
    fn position(&self, a: Boundary, b: Boundary) -> Answer<Ordering> {
        let found = self.compare(a.0, b.0)?;
        // An ancestor comes first unless the other one is in a child before its offset.
        let is_past = |(parent, at): Boundary, inner| {
            let mut above = self.ancestors(inner);
            let child = above.find(|id| self.parent(*id) == Some(parent));
            child.is_some_and(|child| self.index_of(child) < at)
        };
        Ok(match found {
            0 => a.1.cmp(&b.1),
            _ if found & 16 != 0 && is_past(a, b.0) => Ordering::Greater,
            _ if found & 8 != 0 && is_past(b, a.0) => Ordering::Less,
            _ if found & 4 != 0 => Ordering::Less,
            _ => Ordering::Greater,
        })
    }
    fn text_range(&mut self, id: u32) -> Answer<&mut TextRange> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Range(range)) => Ok(range),
            _ => Err("TypeError: Expected a Range".into()),
        }
    }
    /// The one node of both ends, for what is only built there.
    fn one_node(&mut self, id: u32, what: &str) -> Answer<(u32, usize, usize)> {
        let TextRange { start, end } = *self.text_range(id)?;
        if start.0 != end.0 {
            return missing(&format!("{what} across different nodes"));
        }
        Ok((start.0, start.1, end.1))
    }
    /// The node where a range starts.
    pub fn range_start(&mut self, id: u32) -> Answer<u32> {
        Ok(self.text_range(id)?.start.0)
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
    fn boundary(&self, node: &Value, offset: &Value) -> Answer<Boundary> {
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
        let node = self.text_range(range)?.start.0;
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
    /// The anchor and the focus.
    fn selection(&mut self) -> Answer<Option<(Boundary, Boundary)>> {
        let Some(Selected {
            range,
            is_backwards,
        }) = self.selected
        else {
            return Ok(None);
        };
        let TextRange { start, end } = *self.text_range(range)?;
        if self.root(start.0) != DOCUMENT {
            self.selected = None;
            return Ok(None);
        }
        Ok(Some(if is_backwards {
            (end, start)
        } else {
            (start, end)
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

fn create(start: Boundary, end: Boundary) -> u32 {
    dom(|d| {
        let new = d.add(Object::Range(TextRange { start, end }));
        d.ranges.push(new);
        new
    })
}
/// The other end comes along when it is in another tree or on the wrong side.
fn move_end(d: &mut Dom, this: u32, to: Boundary, is_start: bool) -> Answer {
    let mut range = *d.text_range(this)?;
    let other = if is_start { range.end } else { range.start };
    let wrong = if is_start {
        Ordering::Greater
    } else {
        Ordering::Less
    };
    let follows = d.root(other.0) != d.root(to.0) || d.position(to, other)? == wrong;
    if is_start || follows {
        range.start = to;
    }
    if !is_start || follows {
        range.end = to;
    }
    *d.text_range(this)? = range;
    d.tell_range(this)
}
fn set_boundary(this: u32, args: &[Value], is_start: bool) -> Answer {
    dom(|d| {
        let to = d.boundary(&args[0], &args[1])?;
        move_end(d, this, to, is_start)
    })
}
fn set_after(this: u32, args: &[Value]) -> Answer {
    dom(|d| {
        let node = args[0].object().ok_or("TypeError: Expected a node")?;
        let parent = d
            .parent(node)
            .ok_or("InvalidNodeTypeError: The node has no parent.")?;
        let at = d.index_of(node) + 1;
        move_end(d, this, (parent, at), true)
    })
}
fn compare_ends(this: u32, args: &[Value]) -> Answer {
    let source = args[1].object().ok_or("TypeError: Expected a Range")?;
    dom(|d| {
        let (own, source) = (*d.text_range(this)?, *d.text_range(source)?);
        let (a, b) = match args[0].number() {
            0.0 => (own.start, source.start),
            1.0 => (own.end, source.start),
            2.0 => (own.end, source.end),
            3.0 => (own.start, source.end),
            _ => return Err("NotSupportedError: This comparison does not exist.".into()),
        };
        if d.root(a.0) != d.root(b.0) {
            return Err("WrongDocumentError: The ranges are in different trees.".into());
        }
        Ok(f64::from(d.position(a, b)? as i8).into())
    })
}
fn select_contents(this: u32, args: &[Value]) -> Answer {
    dom(|d| {
        let (node, _) = d.boundary(&args[0], &0.0.into())?;
        let end = (node, d.last_offset(node)?);
        *d.text_range(this)? = TextRange {
            start: (node, 0),
            end,
        };
        d.tell_range(this)
    })
}
fn collapse_range(this: u32, args: &[Value]) -> Answer {
    dom(|d| {
        let range = d.text_range(this)?;
        let at = if args[0].is_true() {
            range.start
        } else {
            range.end
        };
        (range.start, range.end) = (at, at);
        d.tell_range(this)
    })
}
fn ancestor(this: u32, _: &[Value]) -> Answer {
    dom(|d| {
        let [start, end] = d.text_range(this)?.nodes();
        let common = d
            .ancestors(start)
            .find(|id| d.ancestors(end).any(|other| other == *id));
        Ok(common.into())
    })
}
fn range_text(this: u32, _: &[Value]) -> Answer {
    dom(|d| {
        let (node, start, end) = d.one_node(this, "Range.toString")?;
        Ok(d.text_between(node, start, end)?.into())
    })
}

/// An answer about the selection, or this one while nothing is selected.
fn selected(none: impl Into<Value>, read: fn(Boundary, Boundary) -> Answer) -> Answer {
    dom(|d| match d.selection()? {
        Some((anchor, focus)) => read(anchor, focus),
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
    let (anchor, focus, is_backwards) = dom(|d| {
        let anchor = d.boundary(&args[0], &args[1])?;
        let focus = d.boundary(&args[2], &args[3])?;
        // An end outside of the document selects nothing, and `select` says so for a shadow tree.
        let outside = [anchor, focus]
            .into_iter()
            .find(|end| d.root(end.0) != DOCUMENT);
        if let Some(end) = outside {
            return Ok::<_, String>((end, end, false));
        }
        Ok((anchor, focus, d.position(focus, anchor)? == Ordering::Less))
    })?;
    let range = if is_backwards {
        create(focus, anchor)
    } else {
        create(anchor, focus)
    };
    dom(|d| d.select(range, is_backwards))?;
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
    Member("Document", "createRange", "", Call, |_, _| Ok(Value::Object(create((DOCUMENT, 0), (DOCUMENT, 0))))),
    Member("Range", "setStart", "ou", Call, |this,a| set_boundary(this, a,true)),
    Member("Range", "setEnd", "ou", Call, |this,a| set_boundary(this, a,false)),
    Member("Range", "setStartAfter", "o", Call, set_after),
    Member("Range", "compareBoundaryPoints", "uo", Call, compare_ends),
    Member("Range", "commonAncestorContainer", "", Get, ancestor),
    Member("Range", "selectNodeContents", "o", Call, select_contents),
    Member("Range", "collapse", "B", Call, collapse_range),
    Member("Range", "toString", "", Call, range_text),
    // Only the document of the window has one.
    Member("Window|Document", "getSelection", "", Call, |this, _| Ok((this <= DOCUMENT).then_some(SELECTION).into())),
    Member(OWN, "anchorNode", "", Get, |_, _| selected(Value::Null, |from, _| Ok(Value::Object(from.0)))),
    Member(OWN, "anchorOffset", "", Get, |_, _| selected(0.0, |from, _| Ok(from.1.into()))),
    Member(OWN, "focusNode", "", Get, |_, _| selected(Value::Null, |_, to| Ok(Value::Object(to.0)))),
    Member(OWN, "focusOffset", "", Get, |_, _| selected(0.0, |_, to| Ok(to.1.into()))),
    Member(OWN, "isCollapsed", "", Get, |_, _| selected(true, |from, to| Ok((from == to).into()))),
    Member(OWN, "rangeCount", "", Get, |_, _| selected(0.0, |_, _| Ok(1.0.into()))),
    Member(OWN, "type", "", Get, |_, _| selected("None", |from, to| Ok(if from == to { "Caret" } else { "Range" }.into()))),
    Member(OWN, "toString", "", Call, |_, _| selected("", |from, to| if from == to { Ok("".into()) } else { missing("Selection.toString of a selected range") })),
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
