use super::{F, boxed, list, merge, name, node, pair, text, with_args, without};

fn tooltip(rule: &F, mut args: F, child: F) -> F {
    args.put(rule.string("shown").unwrap_or_default(), F::Bool(true));
    args.put("child", child);
    node(rule.string("holder").unwrap_or_default(), args)
}

fn message(rule: &F, word: Option<&F>, default: &F) -> F {
    let key = if word.is_some() { "message" } else { "of" };
    F::object([(
        rule.at("names").string(key).unwrap_or_default(),
        word.unwrap_or(default).clone(),
    )])
}

pub fn apply(view: &F, rule: &F) -> F {
    let Some(shown) = rule.string("shown") else {
        return view.clone();
    };
    let given = view.at("arguments");
    let mut args = without(given, &[shown]);
    let middle = || F::object([("type", text("middle"))]);
    if let Some(k) = rule.string("part")
        && let Some(part) = args.string(k)
    {
        let Some(info) = rule.at("parts").field(part) else {
            return view.clone();
        };
        let words = info.string("words").unwrap_or_default();
        let word = args.field(words).filter(|v| **v != F::Null);
        let mut rest = without(&args, &[k, words]);
        if word.and_then(F::text) != Some("")
            && let Some(key) = info.string("argument")
        {
            rest.put(
                key,
                tooltip(rule, message(rule, word, args.at(k)), middle()),
            )
        }
        return with_args(view, rest);
    }
    let class = name(view);
    let key = rule.string("text").unwrap_or_default();
    let visible = given.at(shown) == &F::Bool(true);
    let word = given.field(key).filter(|v| **v != F::Null);
    if let Some(entry) = rule.at("entries").field(class) {
        if !given.has(shown) {
            return view.clone();
        }
        args.assign(key, None);
        if visible
            && let Some(label) = word.or_else(|| entry.string("label").and_then(|k| args.field(k)))
            && label.text() != Some("")
        {
            let content = merge(
                &message(rule, Some(label), &F::Null),
                &without(entry, &["label"]),
            );
            args.put("entryTooltip", tooltip(rule, content, middle()))
        }
        return with_args(view, args);
    }
    if rule.at("holders").has(class) {
        if visible || !args.has("child") {
            return view.clone();
        }
        let mut child = args.at("child").clone();
        if child.string("type").is_some() {
            child.put(
                "environment",
                merge(view.at("environment"), child.at("environment")),
            )
        }
        return child;
    }
    if !given.has(shown) {
        return view.clone();
    }
    args.assign(key, None);
    let bare = with_args(view, args);
    if !visible || (word.is_none() && !rule.at("worded").has(class)) {
        return bare;
    }
    let mut result = tooltip(rule, message(rule, word, view.at("type")), bare);
    for k in ["location", "environment"] {
        result.assign(k, view.field(k))
    }
    result
}

pub fn beside(view: &F, rules: &F) -> F {
    let Some(rule) = rules.at("holders").field(name(view)) else {
        return view.clone();
    };
    let args = view.at("arguments");
    let Some(child) = args.field("child") else {
        return view.clone();
    };
    let key = |name| rules.at("names").string(name).unwrap_or_default();
    if args.at(key("enabled")) == &F::Bool(false) {
        return child.clone();
    }
    let below = args.at(key("below")) != &F::Bool(false);
    let gap = args.field(key("offset")).unwrap_or(rule.at("offset"));
    let rest = without(
        args,
        &[
            "child",
            rules.string("shown").unwrap_or_default(),
            key("offset"),
            key("enabled"),
            key("below"),
        ],
    );
    let mut target = without(view, &["facts"]);
    let mut children = vec![child.clone()];
    let mut open = F::object([]);
    let made = if let Some(builder) = rule.string("builder") {
        open = without(&rest, &[builder]);
        if !rest.has(builder) {
            open.put(builder, F::Null)
        }
        target.assign("facts", view.field("facts"));
        rest.at(builder).clone()
    } else {
        target.put("type", text("tooltip target"));
        with_args(view, rest)
    };
    if made != F::Null {
        let style = vec![
            pair("position", text("absolute")),
            pair(if below { "top" } else { "bottom" }, text("50%")),
            pair(
                if below { "marginTop" } else { "marginBottom" },
                gap.clone(),
            ),
            pair("left", text("50%")),
            pair("width", F::numeric(0.)),
            pair("display", text("flex")),
            pair("justifyContent", text("center")),
            pair("topLayer", text("painted")),
        ];
        let content = boxed(
            "content",
            vec![pair("shrink", F::numeric(0.))],
            list(&made).to_vec(),
        );
        children.push(boxed("overlay", style, vec![content]))
    }
    target.put("arguments", open);
    target.put(
        "declares",
        F::List(vec![pair("position", text("relative"))]),
    );
    target.put("children", F::List(children));
    target
}
