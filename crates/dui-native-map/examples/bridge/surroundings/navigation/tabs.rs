//! Build entries and present the selected page. Rules decide visibility
//! through the existing Rust control plans, never by serializing live pages.
use super::*;
pub(super) fn items(values: Js) -> impl Iterator<Item = Js> {
    let n = if is_array(values) { length(values) } else { 0 };
    (0..n).map(move |i| at(values, i))
}
pub(super) fn own_value(v: Js, key: Js) -> Js {
    if truth(v) && own(v, key) {
        get(v, key)
    } else {
        NONE
    }
}
pub(super) fn default(v: Js, fallback: Js) -> Js {
    if v == NONE { fallback } else { v }
}
pub(super) fn has_value(values: Js, v: Js) -> bool {
    !absent(values) && includes(values, v)
}
pub(super) fn has_suffix(v: Js, end: &str) -> bool {
    valid_node(v) && string_value(v.field("type")).ends_with(end)
}
pub(super) fn remove(given: Js, names: &[Js]) -> Js {
    let out = fresh();
    if !absent(given) {
        for k in given.fields() {
            if !names.iter().any(|&name| equal(k, name)) {
                set(out, k, get(given, k))
            }
        }
    }
    out
}
pub(super) fn flat(v: Js) -> Js {
    flat_one(list(&[v]))
}
pub(super) fn holds(when: Js, given: Js) -> Checked {
    meets(object([("when", when)]), given)
}
pub(super) fn pages(v: Js) -> bool {
    is_array(v) && items(v).all(valid_node)
}
pub(super) fn entry(page: Js, rule: Js) -> bool {
    equal(page.field("type"), rule.field("type"))
        || has_value(rule.field("same"), page.field("type"))
}
pub(super) fn group(page: Js, rule: Js) -> bool {
    has_value(rule.field("groups"), page.field("type"))
}
pub(super) fn inner(page: Js, rule: Js) -> Js {
    own_value(page.field("arguments"), rule.field("group"))
}
pub(super) fn replace_group(page: Js, rule: Js, children: Js) -> Js {
    let given = copy(page.field("arguments"));
    set(given, rule.field("group"), children);
    spread(page, object([("arguments", given)]))
}
pub(super) fn content_key(rule: Js) -> Js {
    default(rule.field("page"), text("content"))
}
pub(super) fn entry_of(page: Js, rule: Js) -> Js {
    let given = args(page);
    let is_entry = entry(page, rule);
    let named = or(
        get(given, rule.field("entry")),
        if is_entry { NONE } else { given.field("title") },
    );
    let kind = rule.field("type");
    if valid_node(named) {
        return if has_suffix(named, "Label") {
            spread(named, object([("type", kind)]))
        } else {
            named
        };
    }
    if truth(named) {
        return object([("type", kind), ("arguments", object([("label", named)]))]);
    }
    if !is_entry {
        return NONE;
    }
    object([
        ("type", page.field("type")),
        (
            "arguments",
            remove(
                given,
                &[
                    content_key(rule),
                    text("value"),
                    rule.field("group"),
                    text("selectedChild"),
                ],
            ),
        ),
    ])
}
pub(super) fn tab(page: Js, rule: Js, selected: bool) -> Js {
    let entry = entry_of(page, rule);
    if entry == NONE {
        return NONE;
    }
    let args = copy(entry.field("arguments"));
    let badge = page.field("arguments").field("badge");
    if badge != NONE {
        set(args, text("badge"), badge)
    }
    if selected {
        set(args, text("isSelected"), boolean(true))
    }
    spread(entry, object([("arguments", args)]))
}
pub(super) fn choose(pages: Js, wanted: Js, by: Js, stated: Js) -> Outcome {
    if wanted == NONE {
        if !truth(stated) {
            return Ok(numeric(0.));
        }
        let states = items(pages)
            .map(|page| own_value(page.field("arguments"), at(stated, 0)))
            .collect::<Vec<_>>();
        return plan(
            "page",
            object([("stated", list(&states)), ("wanted", at(stated, 1))]),
        );
    }
    if integer(wanted) && length(by) == 0 {
        return Ok(wanted);
    }
    let index = (0..length(pages)).find(|&i| {
        let page = at(pages, i);
        deep_equal(page, wanted)
            || items(by).any(|key| equal(get(page.field("arguments"), key), wanted))
    });
    plan(
        "page",
        object([("match", numeric(index.map_or(-1., f64::from)))]),
    )
}
pub(super) fn chosen(pages: Js, wanted: Js, rule: Js) -> Outcome {
    choose(pages, wanted, rule.field("by"), rule.field("stated"))
}
pub(super) fn leaves(all: Js, rule: Js) -> Js {
    let out = array();
    for page in items(all) {
        if group(page, rule) {
            extend_array(out, leaves(inner(page, rule), rule))
        } else {
            append(out, page)
        }
    }
    out
}
pub(super) fn shown(all: Js, given: Js, rule: Js) -> Outcome {
    let every = leaves(all, rule);
    let wanted = own_value(given, rule.field("selected"));
    let top = get(all, chosen(all, wanted, rule)?);
    if has_value(every, top) {
        return Ok(get(every, chosen(every, wanted, rule)?));
    }
    let sub = leaves(list(&[top]), rule);
    let inside = builtins::required(top, "arguments")?;
    let place = chosen(sub, own_value(inside, text("selectedChild")), rule)?;
    Ok(get(sub, place))
}
pub(super) fn side(rule: Js, given: Js) -> Outcome {
    let sides = rule.field("sides");
    let by = if truth(sides) {
        items(flat(sides.field("by")))
            .find(|&k| get(given, k) != NONE)
            .unwrap_or(NONE)
    } else {
        sides
    };
    let sized = rule.field("sized");
    plan(
        "tabSide",
        object([
            ("of", sides.field("of")),
            ("side", if truth(by) { get(given, by) } else { by }),
            (
                "size",
                if truth(sized) {
                    get(given, sized)
                } else {
                    sized
                },
            ),
        ]),
    )
}
pub(super) fn text_only(entry: Js, bare: Js) -> Js {
    if absent(bare) || length(bare) == 0 {
        return entry;
    }
    let args = remove(entry.field("arguments"), &items(bare).collect::<Vec<_>>());
    for k in args.fields() {
        let v = get(args, k);
        if has_suffix(v, "Label") {
            let values = v.field("arguments");
            set(args, k, or(values.field("_"), or(values.field("title"), v)))
        }
    }
    spread(entry, object([("arguments", args)]))
}
pub(super) fn variant(entry: Js, name: &str) -> Js {
    spread(
        entry,
        object([(
            "control",
            object([("kind", text("tab-bar-item")), ("variant", text(name))]),
        )]),
    )
}
// Remember wrappers by the identity of the entry. The same entry can appear more than once.
#[derive(Default)]
struct Boxes(Vec<(Js, Vec<Js>)>);
impl Boxes {
    fn unwrap_page(&mut self, page: Js, rule: Js) -> Js {
        if page.is("type", "modified") && get(page.field("arguments"), rule.field("entry")) == NONE
        {
            let result = self.unwrap_page(at(page.field("children"), 0), rule);
            if let Some((_, boxes)) = self.0.last_mut() {
                boxes.push(page)
            }
            return result;
        }
        let sub = inner(page, rule);
        let out = if group(page, rule) && pages(sub) {
            replace_group(page, rule, self.unwrap_all(sub, rule))
        } else {
            page
        };
        self.0.push((out, vec![]));
        out
    }
    fn unwrap_all(&mut self, all: Js, rule: Js) -> Js {
        let out = array();
        for page in items(all) {
            append(out, self.unwrap_page(page, rule))
        }
        out
    }
    fn around(&self, page: Js, mut node: Js) -> Js {
        if let Some((_, wrappers)) = self.0.iter().rev().find(|(key, _)| equal(*key, page)) {
            for &wrapper in wrappers {
                let children = list(&[node]);
                for extra in items(wrapper.field("children")).skip(1) {
                    append(children, extra)
                }
                node = spread(wrapper, object([("children", children)]))
            }
        }
        node
    }
}
fn bar(found: Js, all: Js, rule: Js, given: Js, boxes: &Boxes) -> Checked {
    let top = rule.field("top");
    let above = truth(top) && meets(top, given)?;
    let mut pages = all;
    let mut numbers = NONE;
    let pinned = array();
    if above {
        let places = items(all)
            .map(|page| own_value(page.field("arguments"), top.field("place")))
            .collect::<Vec<_>>();
        let layout = plan(
            "top",
            object([
                ("hidden", top.field("hidden")),
                ("places", list(&places)),
                ("opens", boolean(holds(top.field("opens"), given)?)),
            ]),
        )?;
        pages = array();
        for i in items(layout.field("order")) {
            append(pages, get(all, i))
        }
        for i in items(layout.field("pinned")) {
            append(pinned, get(all, i))
        }
        numbers = layout.field("numbers")
    }
    let selected = get(all, chosen(all, get(given, rule.field("selected")), rule)?);
    let search = rule.field("search");
    let entries = array();
    let slots = fresh();
    for page in items(pages) {
        let mut named = tab(page, rule, equal(page, selected));
        if named == NONE {
            return Ok(false);
        }
        named = text_only(named, rule.field("bare"));
        if includes(pinned, page) {
            named = variant(named, "pinned")
        }
        if entry(page, rule) {
            named = boxes.around(page, named)
        }
        if !slots.yes("search")
            && (equal(page.field("type"), search.field("type"))
                || holds(
                    or(search.field("when"), object([("role", text("\0"))])),
                    args(page),
                )?)
        {
            set(slots, text("search"), list(&[variant(named, "search")]))
        } else {
            append(entries, named)
        }
    }
    let accessory = own_value(given, rule.field("accessory"));
    if truth(accessory) && !equal(given.field("isAccessoryEnabled"), boolean(false)) {
        set(slots, text("accessory"), flat(accessory))
    }
    let bar = own_value(given, rule.field("itself")).field("arguments");
    let numbers = spread(operation("tree.tabNumbers", &[bar])?, numbers);
    let control = spread(
        object([("kind", or(rule.field("bar"), text("tab-bar")))]),
        side(rule, given)?.field("look"),
    );
    if numbers.fields().next().is_some() {
        set(control, text("numbers"), numbers)
    }
    put(
        found,
        if above { "top-tabs" } else { "tab-bar" },
        object([("control", control), ("content", entries), ("slots", slots)]),
    );
    Ok(true)
}
pub(super) fn tabs(found: Js, wrapped: Js, rule: Js, given: Js) -> Checked {
    if !pages(wrapped) {
        return Ok(false);
    }
    let mut boxes = Boxes::default();
    let all = boxes.unwrap_all(wrapped, rule);
    let sidebar = rule.field("sidebar");
    let show_sidebar = truth(sidebar) && meets(sidebar, given)?;
    if !show_sidebar && items(all).any(|v| has_value(rule.field("split"), v.field("type"))) {
        return Ok(false);
    }
    let page = if length(all) > 0 {
        shown(all, given, rule)?
    } else {
        NONE
    };
    if show_sidebar {
        sidebar::show(found, all, page, rule, given)?
    } else if dots::swiped(rule, given) {
        dots::show(found, all, rule, given)?
    } else if !side(rule, given)?.yes("isHidden") && !bar(found, all, rule, given, &boxes)? {
        return Ok(false);
    }
    if page != NONE {
        let given = args(page);
        let key = rule.field("entry");
        let target = slot(found, text("content"));
        if entry(page, rule) && !truth(own_value(given, key)) {
            extend_array(target, flat(or(get(given, content_key(rule)), array())))
        } else {
            let mut skip = vec![key, text("badge")];
            skip.extend(items(rule.field("by")));
            let content = spread(page, object([("arguments", remove(given, &skip))]));
            append(
                target,
                if entry(page, rule) {
                    content
                } else {
                    boxes.around(page, content)
                },
            )
        }
    }
    Ok(true)
}
pub(super) fn buttons(found: Js, all: Js, rule: Js, given: Js) -> Checked {
    if !pages(all) {
        return Ok(false);
    }
    let selected = choose(
        all,
        get(given, rule.field("selected")),
        list(&[rule.field("by")]),
        NONE,
    )?;
    let target = slot(found, text("content"));
    let skip = items(rule.field("without")).collect::<Vec<_>>();
    for i in 0..length(all) {
        let values = remove(at(all, i).field("arguments"), &skip);
        if equal(numeric(f64::from(i)), selected) {
            set(values, text("isSelected"), boolean(true))
        }
        append(
            target,
            object([("type", rule.field("buttons")), ("arguments", values)]),
        )
    }
    Ok(true)
}
