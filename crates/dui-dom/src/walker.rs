//! `TreeWalker` and `NodeIterator` (DOM standard, section 6).
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, free::Names, host, illegal};

pub struct Walker {
    pub interface: &'static str,
    root: u32,
    show: u32,
    filter: Value,
    /// The current node, or the reference of an iterator.
    at: u32,
    before: bool,
    active: bool,
}
impl Walker {
    pub fn names(&self, names: &mut Names) {
        let Self {
            root,
            filter,
            at,
            interface: _,
            show: _,
            before: _,
            active: _,
        } = self;
        names.objects.extend([root, at]);
        names.value(filter);
    }
}
const ACCEPT: u32 = 1;
const REJECT: u32 = 2;
const SKIP: u32 = 3;

fn create(a: &[Value], interface: &'static str) -> Answer {
    let root = a[0].object().unwrap_or_default();
    dom(|dom| {
        dom.node(root)?;
        let show = if a[1] == Value::Undefined {
            u32::MAX
        } else {
            a[1].number() as u32
        };
        let filter = if matches!(a[2], Value::Held(_)) {
            a[2].clone()
        } else {
            Value::Null
        };
        Ok(Value::Object(dom.add(Object::Walker(Walker {
            interface,
            root,
            show,
            filter,
            at: root,
            before: true,
            active: false,
        }))))
    })
}
impl Dom {
    fn walker(&mut self, id: u32) -> Answer<&mut Walker> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Walker(walker)) => Ok(walker),
            _ => illegal(),
        }
    }
    /// An iterator moves off a node that goes away (DOM standard, "pre-remove").
    pub fn leave(&mut self, node: u32) {
        self.ranges_leave(node);
        for at in self.iterators.clone() {
            let Ok(walker) = self.walker(at) else {
                continue;
            };
            let (root, own, before) = (walker.root, walker.at, walker.before);
            if node == root || !self.ancestors(own).any(|id| id == node) {
                continue;
            }
            let next = self.following_all(root, node).filter(|_| before);
            let (new, before) = match (next, self.previous(node)) {
                (Some(next), _) => (Some(next), true),
                (None, Some(previous)) => (Some(self.deepest(previous)), false),
                (None, None) => (self.parent(node), false),
            };
            if let (Some(new), Ok(walker)) = (new, self.walker(at)) {
                (walker.at, walker.before) = (new, before);
            }
        }
    }
    fn deepest(&self, id: u32) -> u32 {
        std::iter::successors(Some(id), |id| self.last(*id))
            .last()
            .unwrap_or(id)
    }
}
fn judge(this: u32, node: u32) -> Answer<u32> {
    let filter = dom(|dom| {
        let number = dom.node(node)?.number();
        let walker = dom.walker(this)?;
        if walker.active {
            return Err("InvalidStateError: The filter is running already.".into());
        }
        if walker.show & (1 << (number - 1)) == 0 {
            return Ok(Err(SKIP));
        }
        let Value::Held(filter) = walker.filter else {
            return Ok(Err(ACCEPT));
        };
        walker.active = true;
        Ok::<_, String>(Ok(filter))
    })?;
    let filter = match filter {
        Ok(filter) => filter,
        Err(answer) => return Ok(answer),
    };
    let answer = host()?.call(filter, Value::Undefined, &[Value::Object(node)]);
    dom(|dom| dom.walker(this).map(|walker| walker.active = false))?;
    Ok(match answer? {
        Value::Bool(answer) => u32::from(answer),
        other => other.number() as u32,
    })
}
fn state(this: u32) -> Answer<(u32, u32, bool)> {
    dom(|dom| {
        dom.walker(this)
            .map(|walker| (walker.root, walker.at, walker.before))
    })
}
fn go(this: u32, node: u32) -> Answer {
    dom(|dom| dom.walker(this).map(|walker| walker.at = node))?;
    Ok(Value::Object(node))
}
fn see<T>(read: impl FnOnce(&Dom) -> T) -> T {
    dom(|dom| read(dom))
}

fn parent(this: u32) -> Answer {
    let (root, mut at, _) = state(this)?;
    while at != root {
        let Some(up) = see(|dom| dom.parent(at)) else {
            break;
        };
        at = up;
        if judge(this, at)? == ACCEPT {
            return go(this, at);
        }
    }
    Ok(Value::Null)
}
fn child(this: u32, first: bool) -> Answer {
    let (root, start, _) = state(this)?;
    let down = |id| see(|dom| if first { dom.first(id) } else { dom.last(id) });
    let side = |id| {
        see(|dom| {
            if first {
                dom.next(id)
            } else {
                dom.previous(id)
            }
        })
    };
    let mut node = down(start);
    while let Some(at) = node {
        let answer = judge(this, at)?;
        if answer == ACCEPT {
            return go(this, at);
        }
        if answer == SKIP
            && let Some(below) = down(at)
        {
            node = Some(below);
            continue;
        }
        let mut up = at;
        node = loop {
            if let Some(next) = side(up) {
                break Some(next);
            }
            match see(|dom| dom.parent(up)) {
                Some(parent) if parent != root && parent != start => up = parent,
                _ => return Ok(Value::Null),
            }
        };
    }
    Ok(Value::Null)
}
fn sibling(this: u32, next: bool) -> Answer {
    let (root, mut node, _) = state(this)?;
    if node == root {
        return Ok(Value::Null);
    }
    let down = |id| see(|dom| if next { dom.first(id) } else { dom.last(id) });
    let side = |id| see(|dom| if next { dom.next(id) } else { dom.previous(id) });
    loop {
        let mut other = side(node);
        while let Some(at) = other {
            node = at;
            let answer = judge(this, at)?;
            if answer == ACCEPT {
                return go(this, at);
            }
            other = down(at).filter(|_| answer != REJECT).or_else(|| side(at));
        }
        match see(|dom| dom.parent(node)) {
            Some(up) if up != root => {
                node = up;
                if judge(this, up)? == ACCEPT {
                    return Ok(Value::Null);
                }
            }
            _ => return Ok(Value::Null),
        }
    }
}
fn walk_on(this: u32) -> Answer {
    let (root, mut node, _) = state(this)?;
    let mut answer = ACCEPT;
    loop {
        let next = see(|dom| {
            if answer == REJECT {
                dom.following_all(root, node)
            } else {
                dom.following(root, node)
            }
        });
        let Some(next) = next else {
            return Ok(Value::Null);
        };
        node = next;
        answer = judge(this, node)?;
        if answer == ACCEPT {
            return go(this, node);
        }
    }
}
fn walk_back(this: u32) -> Answer {
    let (root, mut node, _) = state(this)?;
    while node != root {
        let mut before = see(|dom| dom.previous(node));
        while let Some(at) = before {
            node = at;
            let mut answer = judge(this, node)?;
            while answer != REJECT
                && let Some(last) = see(|dom| dom.last(node))
            {
                node = last;
                answer = judge(this, node)?;
            }
            if answer == ACCEPT {
                return go(this, node);
            }
            before = see(|dom| dom.previous(node));
        }
        let Some(up) = see(|dom| dom.parent(node)).filter(|_| node != root) else {
            break;
        };
        node = up;
        if judge(this, node)? == ACCEPT {
            return go(this, node);
        }
    }
    Ok(Value::Null)
}
fn iterate(this: u32, next: bool) -> Answer {
    let (root, mut node, mut before) = state(this)?;
    loop {
        if before == next {
            before = !next;
        } else {
            let other = see(|dom| {
                if next {
                    dom.following(root, node)
                } else if node == root {
                    None
                } else {
                    dom.previous(node)
                        .map(|id| dom.deepest(id))
                        .or_else(|| dom.parent(node))
                }
            });
            let Some(other) = other else {
                return Ok(Value::Null);
            };
            node = other;
        }
        if judge(this, node)? == ACCEPT {
            dom(|dom| {
                dom.walker(this)
                    .map(|walker| (walker.at, walker.before) = (node, before))
            })?;
            return Ok(Value::Object(node));
        }
    }
}
fn read(this: u32, read: fn(&Walker) -> Value) -> Answer {
    dom(|dom| dom.walker(this).map(|walker| read(walker)))
}

const BOTH: &str = "TreeWalker|NodeIterator";
#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("Document", "createTreeWalker", "oUF", Call, |_, a| create(a, "TreeWalker")),
    Member("Document", "createNodeIterator", "oUF", Call, |_, a| { let new = create(a, "NodeIterator")?; dom(|dom| dom.iterators.extend(new.object())); Ok(new) }),
    Member(BOTH, "root", "", Get, |this, _| read(this, |w| Value::Object(w.root))),
    Member(BOTH, "whatToShow", "", Get, |this, _| read(this, |w| f64::from(w.show).into())),
    Member(BOTH, "filter", "", Get, |this, _| read(this, |w| w.filter.clone())),
    Member("TreeWalker", "currentNode", "", Get, |this, _| read(this, |w| Value::Object(w.at))),
    Member("TreeWalker", "currentNode", "o", Set, |this, a| go(this, a[0].object().unwrap_or_default())),
    Member("TreeWalker", "parentNode", "", Call, |this, _| parent(this)),
    Member("TreeWalker", "firstChild", "", Call, |this, _| child(this, true)),
    Member("TreeWalker", "lastChild", "", Call, |this, _| child(this, false)),
    Member("TreeWalker", "nextSibling", "", Call, |this, _| sibling(this, true)),
    Member("TreeWalker", "previousSibling", "", Call, |this, _| sibling(this, false)),
    Member("TreeWalker", "nextNode", "", Call, |this, _| walk_on(this)),
    Member("TreeWalker", "previousNode", "", Call, |this, _| walk_back(this)),
    Member("NodeIterator", "referenceNode", "", Get, |this, _| read(this, |w| Value::Object(w.at))),
    Member("NodeIterator", "pointerBeforeReferenceNode", "", Get, |this, _| read(this, |w| w.before.into())),
    Member("NodeIterator", "nextNode", "", Call, |this, _| iterate(this, true)),
    Member("NodeIterator", "previousNode", "", Call, |this, _| iterate(this, false)),
    Member("NodeIterator", "detach", "", Call, |_, _| Ok(Value::Undefined)),
];
