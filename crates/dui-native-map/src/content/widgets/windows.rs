//! Distinguish a view that opens a window, a window already placed on
//! the screen and the in-page remainder of a closed or partial sheet.
use super::{
    F, Tree, boxed, has, last, layout::present, list, merge, name, node, pair, placement, pushed,
    text, with_args, without, word,
};
use crate::foundation::color::color;

pub(super) fn key<'a>(rule: &'a F, field: &str) -> &'a str {
    rule.string(field).unwrap_or_default()
}

pub(super) fn named<'a>(values: &'a F, rule: &F, field: &str) -> &'a F {
    values.at(key(rule, field))
}

pub(super) fn length(n: f64, unit: &str) -> F {
    F::object([
        ("kind", text("length")),
        ("value", F::numeric(n)),
        ("unit", text(unit)),
    ])
}

pub(super) fn wide() -> F {
    pair("width", length(100., "percent"))
}

fn located(mut place: F, item: &F) -> F {
    place.assign("location", item.field("location"));
    place
}

fn hidden(item: &F, unknown: bool) -> F {
    let mut out = F::object([
        ("type", text("closed window")),
        ("declares", F::List(vec![pair("display", text("none"))])),
    ]);
    if unknown {
        out.put(
            "unknown",
            text(&format!("Whether {} is open is not known", name(item))),
        )
    }
    located(out, item)
}

fn arguments(form: &F, given: &F) -> F {
    let mut args = F::object([]);
    for (k, to) in form.at("takes").pairs() {
        let v = given
            .field(k)
            .filter(|v| present(v))
            .unwrap_or(form.at("usual").at(k));
        let v = v.string("like").map_or(v, |name| given.at(name));
        if present(v)
            && let Some(as_key) = to.text()
        {
            args.put(as_key, v.clone())
        }
    }
    if let Some(c) = form.field("chosen")
        && let Some(at) = list(named(given, c, "among"))
            .iter()
            .position(|v| v == named(given, c, "by"))
    {
        args.put(key(c, "as"), F::numeric(at as f64))
    }
    args
}

impl Tree<'_> {
    fn opens(&self, item: &F) -> Option<F> {
        let rule = self
            .lookup(self.rules.at("types"), name(item))
            .field("$opens")?;
        let state = key(rule, "state");
        let args = item.at("arguments");
        let held = args.at(state);
        let given = merge(
            held.field("arguments").unwrap_or(held),
            &without(args, &[state]),
        );
        let forms = rule.at("forms").items();
        let flag = key(rule, "while");
        let rest = F::Record(
            given
                .pairs()
                .iter()
                .filter(|(k, _)| {
                    has(rule.at("shares"), k)
                        || (k != flag
                            && !forms
                                .iter()
                                .any(|form| form.at("takes").has(k) || form.at("when").has(k)))
                })
                .cloned()
                .collect(),
        );
        let mut out = with_args(item, rest);
        if given.at(flag) != &F::Bool(true) {
            return Some(out);
        }
        let form = forms.iter().find(|form| {
            form.at("when")
                .pairs()
                .iter()
                .all(|(k, v)| given.at(k) == v)
        })?;
        let place = form.string("over")?;
        let mut layer = placement::layer(place, &[node(name(form), arguments(form, &given))]);
        for (k, v) in form.at("box").pairs() {
            pushed(&mut layer, "declares", pair(k, v.clone()))
        }
        let mut style = item.at("declares").items().to_vec();
        if placement::anchored(place) {
            style.push(pair("position", text("relative")))
        }
        out.put("declares", F::List(style));
        pushed(&mut out, "children", layer);
        Some(out)
    }

    pub fn window(&self, item: &F, parent: &F, root: bool) -> (F, bool) {
        let opened = self.opens(item);
        let item = super::tips::beside(opened.as_ref().unwrap_or(item), self.rules.at("tooltips"));
        if let Some(page) = window(self.rules.at("windows"), &item, parent, root) {
            (page, true)
        } else {
            (item, false)
        }
    }
}

fn channel(shade: &str, amount: f64) -> Option<F> {
    Some(text(&format!(
        "{}{:02x}",
        shade.get(..7)?,
        (amount * 255.).round() as u8
    )))
}

pub(super) fn scrim(rule: &F, args: &F, theme: &F, share: f64) -> Option<F> {
    let value = named(args, rule, "argument");
    if present(value) {
        let s = color(value)?;
        if share == 1. {
            return Some(F::Text(s));
        }
        let alpha = s.get(7..).filter(|s| !s.is_empty()).unwrap_or("ff");
        return channel(
            &s,
            share * f64::from(u8::from_str_radix(alpha, 16).ok()?) / 255.,
        );
    }
    let themed = named(theme.at("colors"), rule, "token");
    let shade = themed
        .text()
        .or_else(|| themed.string(theme.string("scheme").unwrap_or("light")))
        .unwrap_or("#000000");
    channel(shade, rule.at("opacity").number()? * share)
}

pub(super) fn background(shade: F) -> F {
    pair(
        "background",
        F::object([("kind", text("color")), ("value", shade)]),
    )
}

pub(super) struct State<'a> {
    pub now: Option<&'a str>,
    pub first: Option<&'a str>,
    pub moving: bool,
}

pub(super) fn read<'a>(state: &'a F, names: &'a F) -> State<'a> {
    let args = state.at("arguments");
    let progress = names.at("progress");
    if let Some(share) = named(args, progress, "name").number() {
        let least = progress.at("least").number().unwrap_or_default();
        return State {
            now: names.string(if share <= least { "closed" } else { "whole" }),
            first: None,
            moving: share > least && share < 1.,
        };
    }
    if named(args, names, "visible") == &F::Bool(false) {
        return State {
            now: names.string("closed"),
            first: None,
            moving: false,
        };
    }
    State {
        now: named(args, names, "now").text().map(last),
        first: named(args, names, "begin").text().map(last),
        moving: false,
    }
}

pub(super) fn rest<'a>(state: &'a F, names: &'a F) -> Option<&'a str> {
    let value = read(state, names);
    if value.now.is_some() {
        return value.now;
    }
    let Some(half) = names.string("half") else {
        return value.first.or_else(|| names.string("closed"));
    };
    let given = state.at("arguments");
    let allowed = match named(given, names, "among") {
        F::List(items) => items.iter().any(|v| word(v) == half),
        F::Bool(_) | F::Number(_) | F::Null | F::Text(_) | F::Record(_) => true,
    };
    if allowed && named(given, names, "skips") != &F::Bool(true) {
        Some(half)
    } else {
        names.string("whole")
    }
}

pub(super) fn lowered(mut view: F, height: F, minimum: bool) -> F {
    pushed(&mut view, "declares", pair("shrink", F::numeric(0.)));
    if minimum {
        pushed(&mut view, "declares", pair("minHeight", height.clone()))
    }
    boxed(
        "sheet place",
        vec![
            wide(),
            pair("maxHeight", height),
            pair("display", text("flex")),
            pair("justifyContent", text("center")),
            pair("alignItems", text("start")),
        ],
        vec![view],
    )
}

pub(super) fn rule_of<'a>(rules: &'a F, item: &F) -> Option<&'a F> {
    if item.at("isWindow") == &F::Bool(true) {
        return None;
    }
    rules.at("views").field(last(name(item)))
}

pub(super) fn open<'a>(rule: &F, item: &'a F, parent: &'a F) -> &'a F {
    let said = named(item.at("arguments"), rule, "while");
    if present(said) {
        said
    } else {
        named(parent.at("arguments"), rule, "while")
    }
}

fn uncertain(item: &mut F, parent: &F) {
    if item.at("unplaced") == &F::Bool(true) {
        item.put(
            "unknown",
            text(&format!(
                "The place of {} depends on the views beside it in {}",
                name(item),
                name(parent)
            )),
        )
    }
}

fn menu(rules: &F, rule: &F, item: &F, parent: &F, root: bool) -> Option<F> {
    let status = open(rule, item, parent);
    if status == &F::Bool(false) {
        return Some(hidden(item, false));
    }
    if root {
        return None;
    }
    if status != &F::Bool(true) {
        return Some(hidden(item, true));
    }
    let mut menu = with_args(item, without(item.at("arguments"), &[key(rule, "while")]));
    menu.put("isWindow", F::Bool(true));
    uncertain(&mut menu, parent);
    if rule.at("asWide") == &F::Bool(true) {
        pushed(&mut menu, "declares", wide());
        pushed(&mut menu, "declares", pair("maxWidth", text("none")))
    }
    let mut place = placement::menu(&merge(
        rule,
        &F::object([("anchor", rules.at("anchor").clone())]),
    ));
    place.put("children", F::List(vec![menu]));
    Some(place)
}

fn page(item: &F, rule: &F, closed: bool) -> Option<F> {
    let spec = rule.field("page")?;
    let args = item.at("arguments");
    let key_content = spec.string("content")?;
    if named(args, spec, "hides") == &F::Bool(true) {
        return None;
    }
    let mut rest = without(args, &[key(spec, "hides"), key_content, key(rule, "state")]);
    if closed {
        rest.assign(key_content, args.field(key_content))
    }
    let mut result = with_args(item, rest);
    result.put("type", spec.at("type").clone());
    Some(result)
}

fn pair_of(item: &F, left: F, right: F) -> F {
    located(
        F::object([
            ("type", text("window place")),
            ("children", F::List(vec![left, right])),
        ]),
        item,
    )
}

fn painted(mut view: F, shade: Option<F>) -> F {
    pushed(&mut view, "declares", pair("topLayer", text("painted")));
    if let Some(s) = shade {
        pushed(&mut view, "declares", background(s))
    }
    view
}

fn window(rules: &F, item: &F, parent: &F, root: bool) -> Option<F> {
    let rule = rule_of(rules, item)?;
    if rule.has("while") {
        return menu(rules, rule, item, parent, root);
    }
    let args = item.at("arguments");
    let state = named(args, rule, "state");
    let names = named(rules.at("states"), rule, "states");
    if names.at("isNeeded") == &F::Bool(true) && !args.has(key(rule, "state")) {
        return (!root).then(|| hidden(item, true));
    }
    let value = rest(state, names);
    let closed = value.is_some() && value == names.string("closed");
    let stays = value.and_then(|_| page(item, rule, closed));
    if closed {
        return Some(stays.unwrap_or_else(|| hidden(item, false)));
    }
    if root {
        return None;
    }
    let dim = rule.at("scrim");
    let mut shown = with_args(
        item,
        without(args, &[key(dim, "argument"), key(rule.at("page"), "hides")]),
    );
    shown.put("isWindow", F::Bool(true));
    let shade = scrim(dim, args, parent.at("theme"), 1.);
    if read(state, names).moving {
        shown.put(
            "unknown",
            text(&format!(
                "{} is on its way, and the place of its closed bar is not known",
                name(item)
            )),
        )
    }
    let place = rule.string("over")?;
    if place == "bar" {
        uncertain(&mut shown, parent);
        let style = vec![
            pair("position", text("fixed")),
            pair("topLayer", text("painted")),
            pair("placementAnchor", rules.at("bar").clone()),
            pair("placementArea", text("span-block-end center")),
            wide(),
        ];
        let over = located(boxed("overlay", style, vec![shown]), item);
        if shade.is_none() {
            return Some(over);
        }
        let back = located(painted(placement::layer("screen", &[]), shade), item);
        return Some(pair_of(item, back, over));
    }
    if value.is_some() && value == names.string("half") {
        shown = lowered(shown, length(50., "percent"), false)
    }
    let unknown = rule.has("scrim") && shade.is_none();
    let mut over = located(painted(placement::layer(place, &[shown]), shade), item);
    if unknown {
        over.put(
            "unknown",
            text(&format!(
                "The color {} of {} is not known",
                key(dim, "argument"),
                name(item)
            )),
        )
    }
    Some(if let Some(page) = stays {
        pair_of(item, page, over)
    } else {
        over
    })
}
