//! Assemble the source-model tree, retaining each live widget reference
//! until its children, constraints and selection have been resolved.
use super::*;
use actions::{call, plan};
mod children;
mod fill;
mod prepare;
mod slots;
mod styles;
use prepare::Prepared;
struct Tree {
    root: Js,
    screen: Js,
    convert: Js,
}
impl Tree {
    fn build(&mut self, written: Js, id: Js, parent: Js) -> Outcome {
        let platform = parent.field("platform");
        let mut item = call("tree.layout", &[platform, written])?;
        if is_string(item) {
            item = call(
                "content.asCall",
                &[
                    call("catalog.changes", &[platform])?.field("contentColors"),
                    item,
                    parent.field("texts"),
                ],
            )?
        }
        if !is_string(item) {
            let pair = call(
                "tree.window",
                &[item, parent, boolean(equal(id, self.root))],
            )?;
            item = at(pair, 0);
            if truth(at(pair, 1)) {
                return self.build(item, id, parent);
            }
        }
        let location = fallback(item.field("location"), || parent.field("location"));
        if is_string(item) {
            let literal = object([("kind", text("literal")), ("value", item)]);
            return Ok(object([
                ("kind", text("text")),
                ("id", id),
                ("parts", list(&[literal])),
                ("location", location),
            ]));
        }
        let p = prepare::prepare(item, parent, self.screen, location)?;
        let style = styles::begin(&p, self.convert, id, location, parent)?;
        let children = array();
        let names = callback(port("map"), &[])?;
        let family = children::Family {
            prepared: &p,
            style: &style,
            children,
            names,
            parent,
        };
        family.populate(self)?;
        styles::finish(&style, &p, children, self.convert, names, self.screen)
    }
}
/// The class of control that a widget is.
fn kind(platform: Js, node: Js) -> Outcome {
    let binding = call(
        "catalog.binding",
        &[platform, strict_get(node, text("type"))],
    )?;
    Ok(binding.field("kind"))
}
fn compose(platform: Js, node: Js) -> Outcome {
    let inner = call(
        "parts.inner",
        &[platform, node.field("type"), node.field("facts")],
    )?;
    call(
        "device.composed",
        &[write(node, "platform", platform), inner],
    )
}
fn screen(root: Js, convert: Js) -> Outcome {
    if !root.yes("location") {
        return single(port("fail"), text("A widget tree needs a source location"));
    }
    let platform = root.field("platform");
    let id = fallback(root.field("id"), || text("root"));
    let mut tree = Tree {
        root: id,
        screen: fresh(),
        convert,
    };
    let source = call("tree.settle", &[root])?;
    let rules = call("catalog.themes", &[platform])?;
    let context = object([
        (
            "compose",
            pair(port("bind"), text("screen.compose"), platform)?,
        ),
        (
            "nameOf",
            pair(port("bind"), text("catalog.name"), platform)?,
        ),
        ("colors", single(port("colorReaders"), platform)?),
    ]);
    let ready = triple(port("themed"), source, rules, context)?;
    let icons = call(
        "icons.usualIcons",
        &[call("catalog.changes", &[platform])?.field("icons")],
    )?;
    let node = tree.build(
        single(port("withOwnConstraints"), ready)?,
        id,
        write(root, "icons", icons),
    )?;
    Ok(spread(object([("node", node)]), tree.screen))
}
pub(super) fn apply(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        "kind" => kind(a, b),
        "compose" => compose(a, b),
        _ => screen(a, b),
    }
}
