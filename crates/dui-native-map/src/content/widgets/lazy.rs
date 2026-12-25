//! Box the recorded results of lazy builders. A missing builder produces
//! an unresolved item rather than an invented child.
use super::{
    F, Tree, boxed, has, last,
    layout::{present, result},
    merge, name, pair, pushed, reported, text,
    windows::{key, length, named},
    with_args, without,
};
use crate::foundation::number::six_decimals;
use std::sync::LazyLock;

static AXES: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../rules/native-scroll-axes.v1.json"
    ))
});

fn axis(rule: &F) -> &'static F {
    AXES.as_ref()
        .ok()
        .map_or(&F::Null, |v| v.at(key(rule, "axis")))
}

fn px(n: f64) -> F {
    length(six_decimals(n), "px")
}

fn first<'a>(given: &'a F, names: &F) -> Option<&'a F> {
    names
        .items()
        .iter()
        .filter_map(F::text)
        .find_map(|k| given.field(k))
}

fn start(state: &F, rule: &F, density: &F) -> Result<F, String> {
    let args = state.at("arguments");
    let class = name(state);
    let now = rule.at("now");
    let begin = rule.at("begin");
    for (k, _) in args.pairs() {
        let known = [now, begin]
            .iter()
            .flat_map(|names| names.pairs())
            .any(|(_, keys)| has(keys, k));
        if !known && !has(rule.at("silent"), k) && Some(k.as_str()) != rule.string("count") {
            return Err(format!("The argument {k} of {class} is not converted"));
        }
    }
    let invalid = || format!("The position in {class} is not one item and its distance");
    let read = |key: &str| {
        first(args, now.at(key))
            .filter(|v| present(v))
            .or_else(|| first(args, begin.at(key)).filter(|v| present(v)))
            .map_or(Some(0.), F::number)
            .ok_or_else(invalid)
    };
    let index = read("index")?;
    if index < 0. || index.fract() != 0. {
        return Err(invalid());
    }
    let mut offset = read("offset")?;
    let share = read("share")?;
    if offset != 0. {
        offset/=density.number().filter(|n|*n>0.).ok_or_else(||format!("{class} counts in pixels of the screen, and the surroundings do not include its density"))?
    }
    Ok(F::object([
        ("index", F::numeric(index)),
        ("offset", F::numeric(offset)),
        ("share", F::numeric(share)),
        ("isFirst", F::Bool(first(args, now.at("index")).is_none())),
    ]))
}

fn flat(v: &F) -> Vec<F> {
    match v {
        F::List(items) => items.iter().flat_map(flat).collect(),
        F::Null => vec![],
        F::Number(_) | F::Text(_) | F::Bool(_) | F::Record(_) => vec![v.clone()],
    }
}

fn property<'a>(style: &'a F, name: &str) -> Option<&'a F> {
    style
        .items()
        .iter()
        .rev()
        .find(|s| s.string("property") == Some(name))
}

struct Container<'a> {
    rule: &'a F,
    style: &'a F,
    platform: &'a F,
    location: &'a F,
}

impl Container<'_> {
    fn group(&self, views: Vec<F>, more: &[F]) -> F {
        let over = self.rule.string("layout") == Some("over");
        let direction = if over {
            text("overlay")
        } else {
            self.rule.at("axis").clone()
        };
        let mut style = vec![pair("display", text("flex")), pair("direction", direction)];
        if !over {
            let align = property(self.style, "alignItems")
                .and_then(|p| p.at("value").field("value"))
                .cloned()
                .unwrap_or_else(|| text("start"));
            style.extend([
                pair("alignSelf", text("stretch")),
                pair("alignItems", align),
            ])
        }
        style.extend_from_slice(more);
        boxed("lazy item", style, views)
    }

    fn span(&self, span: &F, child: &F) -> Option<F> {
        let path = span.text().or_else(|| span.string("api"))?;
        let from = F::object([
            ("syntax", text("inline")),
            ("text", text(last(path))),
            (
                "location",
                child.field("location").unwrap_or(self.location).clone(),
            ),
        ]);
        Some(F::object([
            ("platform", self.platform.clone()),
            ("path", text(path)),
            (
                "value",
                span.field("args").cloned().unwrap_or_else(|| F::object([])),
            ),
            ("parent", self.rule.at("axis").clone()),
            ("from", from),
        ]))
    }

    fn item(&self, child: &F, views: &F, span: &F) -> F {
        let shown = flat(views);
        let fact = self.span(span, child);
        let mut out = if let [v] = shown.as_slice()
            && (fact.is_none() || v.text().is_none())
        {
            let mut one = v.clone();
            if let Some(f) = &fact {
                one.put("span", f.clone())
            }
            one
        } else {
            self.group(shown, &[])
        };
        if let Some(f) = fact {
            pushed(&mut out, "facts", f)
        }
        out
    }

    fn expand(&self, child: &F, rule: &F) -> Vec<F> {
        let Some(label) = rule.string("one").or_else(|| rule.string("each")) else {
            return vec![child.clone()];
        };
        let args = child.at("arguments");
        let span = args.at("span");
        if rule.has("one") && args.has(label) {
            return vec![self.item(
                child,
                args.at(label),
                result(span).filter(|v| present(v)).unwrap_or(span),
            )];
        }
        let Some(F::List(values)) = result(args.at(label)) else {
            let mut out = F::object([("type", child.at("type").clone())]);
            out.assign("location", child.field("location"));
            return vec![reported(
                out,
                format!(
                    "What the code of {} returns for its items is not known",
                    name(child)
                ),
            )];
        };
        let spans = result(span).map(F::items).unwrap_or_default();
        values
            .iter()
            .enumerate()
            .map(|(i, views)| self.item(child, views, spans.get(i).unwrap_or(&F::Null)))
            .collect()
    }

    fn pages(&self, item: &F, k: &str) -> Vec<F> {
        let Some(F::List(values)) = result(item.at("arguments").at(k)) else {
            return vec![reported(
                F::object([("type", text("page"))]),
                format!(
                    "What the code in {k} of {} returns is not known",
                    name(item)
                ),
            )];
        };
        let size = if self.rule.string("axis") == Some("row") {
            "width"
        } else {
            "height"
        };
        let more = [
            pair(size, length(100., "percent")),
            pair("shrink", F::numeric(0.)),
        ];
        let count = item
            .at("pageCount")
            .number()
            .map_or(values.len(), |n| n as usize);
        values
            .iter()
            .take(count)
            .map(|v| self.group(flat(v), &more))
            .collect()
    }

    fn wrap(&self, item: &F) -> F {
        if name(item) == "lazy item" {
            return item.clone();
        }
        let Some(span) = item.field("span") else {
            return self.group(vec![item.clone()], &[]);
        };
        let mut inner = without(item, &["span"]);
        let mut facts = item.at("facts").items().to_vec();
        facts.pop();
        inner.put("facts", F::List(facts));
        let mut out = self.group(vec![inner], &[]);
        pushed(&mut out, "facts", span.clone());
        out
    }

    fn mark(&self, item: &F, start: &F, target: F) -> F {
        let axis = axis(self.rule);
        let edge = key(axis, "edge");
        let offset = start.at("offset").number().unwrap_or_default();
        let share = start.at("share").number().unwrap_or_default();
        let at = if offset != 0. {
            px(offset)
        } else {
            length(six_decimals(share * 100.), "percent")
        };
        let mut style = vec![
            pair("position", text("absolute")),
            pair(edge, at),
            pair(key(axis, "across"), px(0.)),
        ];
        if share != 0.
            && let Some(gap) = property(
                self.style,
                if edge == "top" { "rowGap" } else { "columnGap" },
            )
            .and_then(|v| v.at("value").at("value").number())
            .filter(|v| *v != 0.)
        {
            style.push(pair(
                if edge == "top" {
                    "marginTop"
                } else {
                    "marginStart"
                },
                px(share * gap),
            ))
        }
        style.push(target);
        let mark = F::object([("type", text("scroll start")), ("declares", F::List(style))]);
        let mut out = self.wrap(item);
        pushed(&mut out, "declares", pair("position", text("relative")));
        pushed(&mut out, "children", mark);
        out
    }

    fn started(&self, mut items: Vec<F>, start: &F) -> Vec<F> {
        let Some(index) = start.at("index").number().map(|n| n as usize) else {
            return items;
        };
        if items.is_empty() {
            return items;
        }
        let last = index.min(items.len() - 1);
        if items[..=last].iter().any(|v| v.has("unknown")) {
            return items;
        }
        let lanes = self.rule.at("lanes") == &F::Bool(true);
        let offset = start.at("offset").number().unwrap_or_default();
        let share = start.at("share").number().unwrap_or_default();
        if lanes && index != 0 && (start.at("isFirst") == &F::Bool(false) || offset < 0.) {
            let msg = if start.at("isFirst") == &F::Bool(false) {
                "The grid keeps the lanes of the items it has shown, and the facts do not include them"
            } else {
                "The grid shows items before the one it starts at, and the facts do not include their lanes"
            };
            items.insert(
                0,
                F::object([("type", text("scroll start")), ("unknown", text(msg))]),
            );
            return items;
        }
        let i = if lanes {
            items.drain(..last);
            0
        } else {
            last
        };
        let target = pair("initialScrollTarget", text("nearest"));
        if last == index && (offset != 0. || share != 0.) {
            items[i] = self.mark(&items[i], start, target)
        } else {
            if items[i].text().is_some() {
                items[i] = self.wrap(&items[i])
            }
            pushed(&mut items[i], "declares", target)
        }
        items
    }
}

impl Tree<'_> {
    pub(super) fn with_start(&self, item: &F) -> Option<F> {
        let rules = self.rules.at("lazyItems");
        let rule = rules.at("containers").field(last(name(item)))?;
        let states = rules.at("states");
        let state = named(item.at("arguments"), states, "argument");
        if !has(states.at("classes"), last(name(state))) {
            return None;
        }
        let mut rest = with_args(
            item,
            without(item.at("arguments"), &[states.string("argument")?]),
        );
        rest.assign(
            "pageCount",
            state
                .at("arguments")
                .field(key(states, "count"))
                .and_then(result),
        );
        match start(state, states, item.at("environment").at("density")) {
            Ok(start)
                if start.at("index").number() != Some(0.)
                    || start.at("share").number() != Some(0.) =>
            {
                rest.put("start", start)
            }
            Ok(start) => {
                if let Some(n) = start.at("offset").number().filter(|n| *n > 0.) {
                    pushed(
                        &mut rest,
                        "declares",
                        pair(axis(rule).string("offset")?, px(n)),
                    )
                }
            }
            Err(msg) => rest = reported(rest, msg),
        }
        Some(rest)
    }

    fn container(&self, item: &F) -> Option<(&F, bool)> {
        let containers = self.rules.at("lazyItems").at("containers");
        if containers.pairs().is_empty() {
            return None;
        }
        if let Some(direct) = containers.field(last(name(item))) {
            return Some((direct, true));
        }
        item.at("facts")
            .items()
            .iter()
            .find_map(|v| containers.field(last(v.string("path")?)))
            .map(|rule| (rule, false))
    }

    // Only these nodes need to send their completed children back to Rust.
    pub(in crate::content) fn needs_children(&self, item: &F) -> bool {
        item.has("slides") || self.container(item).is_some()
    }

    pub(super) fn lazy(&self, item: &F, children: &[F], style: &F) -> Option<(Vec<F>, Option<F>)> {
        let rules = self.rules.at("lazyItems");
        let (rule, direct) = self.container(item)?;
        let container = Container {
            rule,
            platform: rules.at("platform"),
            location: item.at("location"),
            style,
        };
        let items = if let Some(k) = rule.string("pages").filter(|k| item.at("arguments").has(k)) {
            container.pages(item, k)
        } else {
            children
                .iter()
                .flat_map(|child| {
                    container.expand(child, self.lookup(rules.at("calls"), name(child)))
                })
                .collect()
        };
        let padding = (direct && item.has("start"))
            .then_some(rule)
            .and_then(|rule| {
                let [padding, to] = axis(rule).at("padding").items() else {
                    return None;
                };
                Some(merge(
                    property(style, padding.text()?)?,
                    &F::object([("property", to.clone())]),
                ))
            });
        Some((container.started(items, item.at("start")), padding))
    }
}
