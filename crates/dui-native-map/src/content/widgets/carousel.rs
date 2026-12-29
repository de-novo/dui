use super::{
    F, Tree, boxed, has, last, name, pair, pushed, reported, text, with_args, without, word,
};
use super::{
    keylines::{Form, Space},
    layout::result,
    windows::{key, length, named},
};

fn dp(v: &F, usual: Option<f64>) -> Option<f64> {
    if *v == F::Null || word(v) == "Unspecified" {
        return usual;
    }
    if v.string("unit") == Some("dp") {
        v.at("value").number()
    } else {
        v.number()
    }
}

fn first<'a>(given: &'a F, names: &F) -> Option<&'a F> {
    names
        .items()
        .iter()
        .filter_map(F::text)
        .find_map(|k| given.field(k))
}

fn padding(value: &F, names: &F, side: &str) -> Option<f64> {
    let given = value.field("arguments").unwrap_or(value);
    let v = if given.is_object() && !given.has("unit") {
        first(given, names.at(side)).unwrap_or(&F::Null)
    } else {
        given
    };
    dp(v, Some(0.))
}

fn space(item: &F, rules: &F, rule: &F, size: usize) -> Result<Space, String> {
    let args = item.at("arguments");
    let said = named(args, rules, "state").at("arguments");
    let class = last(name(item));
    if said.pairs().iter().any(|(k, v)| {
        Some(k.as_str()) != rules.string("count")
            && !has(rules.at("current"), k)
            && v.number() != Some(0.)
    }) {
        return Err(format!(
            "{class} stands between two items, and only one at rest is converted"
        ));
    }
    let room = item
        .at("laidOut")
        .at("width")
        .number()
        .filter(|n| *n > 0.)
        .ok_or_else(|| {
            format!("The items of {class} share its width, and the facts do not include it")
        })?;
    let unknown = |s: &str| format!("The items of {class} have no known {s}");
    let small = |i: usize| {
        let size = rules.at("small").items().get(i)?;
        dp(named(args, size, "argument"), size.at("usual").number())
    };
    let count = result(named(said, rules, "count"))
        .filter(|v| **v != F::Null)
        .map_or(Some(size as f64), F::number);
    let current = first(said, rules.at("current")).map_or(Some(0.), F::number);
    let pad = |k: &str| {
        padding(named(args, rules, "padding"), rules.at("sides"), k).ok_or_else(|| unknown(k))
    };
    let optional = rule.at("needsWish") != &F::Bool(true);
    let width = named(args, rule, "wish");
    Ok(Space {
        room,
        gap: dp(named(args, rules, "gap"), Some(0.)).ok_or_else(|| unknown("gap"))?,
        wish: dp(width, optional.then_some(room)).ok_or_else(|| {
            unknown(if *width == F::Null {
                key(rule, "wish")
            } else {
                "wish"
            })
        })?,
        least: small(0).ok_or_else(|| unknown("least"))?,
        most: small(1).ok_or_else(|| unknown("most"))?,
        count: count.ok_or_else(|| unknown("count"))? as usize,
        current: current.ok_or_else(|| unknown("current"))? as usize,
        padding: [pad("start")?, pad("end")?],
    })
}

fn keyword(k: &str, v: &str) -> F {
    pair(
        k,
        F::object([("kind", text("keyword")), ("value", text(v))]),
    )
}

fn px(k: &str, v: f64) -> F {
    pair(k, length(v, "px"))
}

fn flat(v: &F) -> Vec<F> {
    match v {
        F::List(items) => items.iter().flat_map(flat).collect(),
        F::Null => vec![],
        F::Bool(_) | F::Text(_) | F::Number(_) | F::Record(_) => vec![v.clone()],
    }
}

fn item_box(v: &F, width: f64, whole: f64) -> F {
    let rigid = pair(
        "shrink",
        F::object([("kind", text("number")), ("value", F::numeric(0.))]),
    );
    let display = keyword("display", "flex");
    let inner = boxed(
        "carousel item content",
        vec![
            display.clone(),
            keyword("direction", "overlay"),
            px("width", whole),
            rigid.clone(),
        ],
        flat(v),
    );
    boxed(
        "carousel item",
        vec![
            display,
            keyword("justifyContent", "center"),
            keyword("overflowX", "hidden"),
            keyword("overflowY", "hidden"),
            px("width", width),
            rigid,
        ],
        vec![inner],
    )
}

impl Tree<'_> {
    pub(super) fn carousel(&self, item: &F) -> Option<F> {
        if item.has("control") {
            return None;
        }
        let rules = self.rules.field("carousels")?;
        let class = last(name(item));
        let rule = rules.at("views").field(class)?;
        let given = item.at("arguments");
        let mut read = vec![key(rule, "wish")];
        read.extend(["state", "items", "gap", "padding"].map(|k| key(rules, k)));
        read.extend(
            rules
                .at("small")
                .items()
                .iter()
                .filter_map(|r| r.string("argument")),
        );
        read.extend(rules.at("silent").items().iter().filter_map(F::text));
        let mut args = without(given, &read);
        let mut rest = with_args(item, args.clone());
        let Some(views @ F::List(list)) = result(named(given, rules, "items")) else {
            return Some(reported(
                rest,
                format!(
                    "What the code in {} of {class} returns for its items is not known",
                    key(rules, "items")
                ),
            ));
        };
        let space = match space(item, rules, rule, list.len()) {
            Ok(space) => space,
            Err(msg) => {
                rest.put("content", F::List(flat(views)));
                return Some(reported(rest, msg));
            }
        };
        if list.is_empty() {
            return Some(rest);
        }
        let form = match rule.string("form")? {
            "centered" => Form::Centered,
            "browsed" => Form::Browsed,
            "uncontained" => Form::Uncontained,
            _ => return None,
        };
        let row = space.resting(form)?;
        args.put("resting", F::Bool(true));
        rest.put("arguments", args);
        for pair in [
            px("gap", space.gap),
            px("paddingStart", row.padding[0]),
            px("paddingEnd", row.padding[1]),
            keyword("justifyContent", if row.end { "end" } else { "start" }),
        ] {
            pushed(&mut rest, "declares", pair)
        }
        let boxes = row
            .lengths
            .iter()
            .enumerate()
            .map(|(i, w)| item_box(list.get(i + row.first).unwrap_or(&F::Null), *w, row.whole))
            .collect();
        rest.put("content", F::List(boxes));
        Some(rest)
    }
}
