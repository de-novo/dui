//! Android device facts govern the available space for action items
//! and the arrangement of the launch icon and brand.
use super::{
    F, Tree, boxed, has, last,
    layout::{present, result},
    name, node, pair, reported, text, with_args, without,
};

fn field<'a>(args: &'a F, names: &F, key: &str) -> &'a F {
    names.string(key).map_or(&F::Null, |k| args.at(k))
}

fn flag(item: &F, names: &F, key: &str) -> bool {
    field(item.at("arguments"), names, "place")
        .text()
        .is_some_and(|flags| flags.split('|').any(|s| last(s.trim()) == key))
}

fn entry(item: &F, rule: &F, shown: bool) -> F {
    let names = rule.at("names");
    let args = item.at("arguments");
    let views = names.at("views").items().iter().filter_map(F::text);
    let mut remove = vec![
        "place",
        "condensed",
        "roomForText",
        "order",
        if shown { "title" } else { "icon" },
    ];
    let mut skip = remove
        .drain(..)
        .filter_map(|key| names.string(key))
        .collect::<Vec<_>>();
    skip.extend(views.clone());
    let mut rest = without(args, &skip);
    if !shown {
        return with_args(item, rest);
    }
    if !flag(item, names, "collapseActionView")
        && let Some(value) = views.filter_map(|key| args.field(key)).find(|v| present(v))
    {
        if let Some(source) = result(value).filter(|v| v.has("type")) {
            let mut out = source.clone();
            if !present(out.at("location")) {
                out.assign("location", item.field("location"))
            }
            return out;
        }
        let mut out = F::object([("type", item.at("type").clone())]);
        out.assign("location", item.field("location"));
        return reported(
            out,
            format!("The view of {} is not among the facts", name(item)),
        );
    }
    let icon = names.string("icon").is_some_and(|k| args.has(k));
    let both = icon && flag(item, names, "withText");
    let room = names.string("roomForText").and_then(|k| args.field(k));
    if (!icon || both && room == Some(&F::Bool(true)))
        && let Some(key) = names.string("title")
    {
        let condensed = field(args, names, "condensed");
        rest.assign(
            key,
            if present(condensed) {
                Some(condensed)
            } else {
                args.field(key)
            },
        )
    }
    let mut out = with_args(item, rest);
    out.put("type", rule.at("action").clone());
    if both && room.is_none() {
        return reported(
            out,
            format!(
                "Whether the bar has room for the text of {} is not known",
                name(item)
            ),
        );
    }
    out
}

fn actions(view: &F, rule: &F) -> Option<F> {
    let bar = rule.at("bars").field(last(name(view)))?;
    let args = view.at("arguments");
    let from = bar.at("fromChildren") == &F::Bool(true);
    let menu = bar.string("menu").unwrap_or_default();
    let value = args
        .field(menu)
        .filter(|v| present(v))
        .or_else(|| from.then(|| view.at("children")))?;
    let source = if value.has("type") {
        value.at("children")
    } else {
        value
    };
    if !source
        .items()
        .iter()
        .any(|v| Some(last(name(v))) == rule.string("itemClass"))
    {
        return None;
    }
    let names = rule.at("names");
    let mut items = source
        .items()
        .iter()
        .filter(|v| v.has("type") && field(v.at("arguments"), names, "visible") != &F::Bool(false))
        .collect::<Vec<_>>();
    let order = |v: &F| {
        field(v.at("arguments"), names, "order")
            .number()
            .unwrap_or_default()
    };
    items.sort_by(|a, b| order(a).total_cmp(&order(b)));
    let count = rule.string("count")?;
    let opened = rule.string("isOpen")?;
    let mut out = with_args(view, without(args, &[menu, count, opened]));
    if from {
        out.put("children", F::List(vec![]))
    }
    let mut room = args
        .at(count)
        .number()
        .filter(|n| n.fract() == 0. && *n >= 0.);
    let mut shown = vec![];
    let mut hidden = vec![];
    for item in items {
        let mut show = flag(item, names, "always");
        if !show && flag(item, names, "ifRoom") {
            let Some(remaining) = room.as_mut() else {
                return Some(reported(
                    out,
                    format!(
                        "How many items {} has room for is not known ({count})",
                        name(view)
                    ),
                ));
            };
            show = *remaining > 0.;
            *remaining -= 1.;
        }
        if show {
            shown.push(entry(item, rule, true))
        } else {
            hidden.push(entry(item, rule, false))
        }
    }
    if !hidden.is_empty() {
        let mut more = F::object([("type", rule.at("more").clone())]);
        more.assign("location", view.field("location"));
        let mut extra = F::object([(rule.string("entries")?, F::List(hidden))]);
        if args.at(opened) == &F::Bool(true) {
            extra.put(opened, F::Bool(true))
        }
        more.put("arguments", extra);
        shown.push(more)
    }
    if from {
        out.put("children", F::List(shown))
    } else {
        let mut values = out.at("arguments").clone();
        values.put(bar.string("gives")?, F::List(shown));
        out.put("arguments", values)
    }
    Some(out)
}

fn clear(value: &F) -> bool {
    if !present(value) {
        return true;
    }
    let s = value.text().unwrap_or_default().to_ascii_lowercase();
    s.rsplit(['.', '/']).next() == Some("transparent")
        || s.strip_prefix('#').is_some_and(|color| {
            color.bytes().all(|c| c.is_ascii_hexdigit())
                && matches!(
                    (color.len(), color.starts_with("00"), color.starts_with('0')),
                    (8, true, _) | (4, _, true)
                )
        })
}

fn px(length: f64) -> F {
    F::object([
        ("kind", text("length")),
        ("value", F::numeric(length)),
        ("unit", text("px")),
    ])
}

fn square(size: f64) -> Vec<F> {
    vec![
        pair("width", px(size)),
        pair("height", px(size)),
        pair("shrink", F::numeric(0.)),
    ]
}

fn center() -> [F; 3] {
    [
        pair("display", text("flex")),
        pair("alignItems", text("center")),
        pair("justifyContent", text("center")),
    ]
}

fn launch(view: &F, rule: &F) -> Option<F> {
    if !has(rule.at("types"), name(view)) {
        return None;
    }
    let names = rule.at("names");
    let args = view.at("arguments");
    let [picture, brand, plate, background] =
        ["icon", "branding", "plate", "background"].map(|key| field(args, names, key));
    let image = |src: &F, declares: Vec<F>| {
        let mut value = node(
            rule.string("image").unwrap_or_default(),
            F::object([("src", src.clone())]),
        );
        value.assign("location", view.field("location"));
        value.put("declares", F::List(declares));
        value
    };
    let mut children = vec![];
    if present(picture) {
        let spec = rule.at("icon");
        let bare = clear(plate) || plate == background;
        let length = spec.at("size").number()? * if bare { spec.at("bare").number()? } else { 1. };
        let mut place = square(length);
        place.extend(center());
        place.extend([
            pair("borderRadius", px(length / 2.)),
            pair("overflowX", text("hidden")),
            pair("overflowY", text("hidden")),
        ]);
        if !bare {
            place.push(pair("background", plate.clone()))
        }
        let picture = image(picture, square(length * spec.at("picture").number()?));
        children.push(boxed("icon", place, vec![picture]))
    }
    if present(brand) {
        let spec = rule.at("branding");
        let mut place = vec![
            pair("position", text("absolute")),
            pair("left", F::numeric(0.)),
            pair("right", F::numeric(0.)),
            pair("bottom", px(spec.at("bottom").number()?)),
        ];
        place.extend(center());
        let brand = image(
            brand,
            vec![
                pair("width", px(spec.at("width").number()?)),
                pair("height", px(spec.at("height").number()?)),
            ],
        );
        children.push(boxed("branding", place, vec![brand]))
    }
    let mut place = view.at("declares").items().to_vec();
    place.extend([
        pair("position", text("relative")),
        pair("width", text("100%")),
        pair("height", text("100%")),
    ]);
    place.extend(center());
    if !clear(background) {
        place.push(pair("background", background.clone()))
    }
    let keys = ["icon", "branding", "plate", "background"]
        .into_iter()
        .filter_map(|k| names.string(k))
        .collect::<Vec<_>>();
    let mut out = with_args(view, without(args, &keys));
    out.put("declares", F::List(place));
    children.extend_from_slice(view.at("children").items());
    out.put("children", F::List(children));
    Some(out)
}

impl Tree<'_> {
    pub fn device(&self, view: F) -> F {
        let bar = actions(&view, self.rules.at("actionItems")).unwrap_or(view);
        launch(&bar, self.rules.at("startWindow")).unwrap_or(bar)
    }
}
