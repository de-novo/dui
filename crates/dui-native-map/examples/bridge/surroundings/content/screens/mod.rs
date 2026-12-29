//! Assemble the source-model tree, retaining each live widget reference
//! until its children, constraints and selection have been resolved.
use super::*;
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
        let mut item = pair(port("layout"), platform, written)?;
        if is_string(item) {
            item = triple(
                port("asCall"),
                single(port("changeRules"), platform)?.field("contentColors"),
                item,
                parent.field("texts"),
            )?
        }
        if !is_string(item) {
            let pair = triple(
                port("windowAt"),
                item,
                parent,
                boolean(equal(id, self.root)),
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
fn run() -> Outcome {
    let root = Js(2);
    if equal(Js(1), text("binding-kind")) {
        let binding = pair(port("bindingFor"), Js(3), strict_get(root, text("type")))?;
        return Ok(binding.field("kind"));
    }
    if equal(Js(1), text("compose")) {
        let platform = Js(3);
        let inner = triple(
            port("factsOfInner"),
            platform,
            root.field("type"),
            root.field("facts"),
        )?;
        return pair(
            port("composedArguments"),
            write(root, "platform", platform),
            inner,
        );
    }
    if !root.yes("location") {
        return single(port("fail"), text("A widget tree needs a source location"));
    }
    let platform = root.field("platform");
    let id = fallback(root.field("id"), || text("root"));
    let mut tree = Tree {
        root: id,
        screen: fresh(),
        convert: Js(3),
    };
    let source = single(port("settled"), root)?;
    let rules = single(port("themeRules"), platform)?;
    let context = object([
        ("compose", single(port("composer"), platform)?),
        ("nameOf", single(port("names"), platform)?),
        ("colors", single(port("colorReaders"), platform)?),
    ]);
    let ready = triple(port("themed"), source, rules, context)?;
    let icons = single(
        port("usualIcons"),
        single(port("changeRules"), platform)?.field("icons"),
    )?;
    let node = tree.build(
        single(port("withOwnConstraints"), ready)?,
        id,
        write(root, "icons", icons),
    )?;
    Ok(spread(object([("node", node)]), tree.screen))
}
#[unsafe(no_mangle)]
pub extern "C" fn control_screen() -> u32 {
    reply(run())
}
