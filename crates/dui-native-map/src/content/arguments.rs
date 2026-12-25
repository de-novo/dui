//! Resolve naming, masks and argument precedence before evaluating any
//! content actions. The original fact references stay with the caller.
use super::{
    Catalog, F,
    bindings::{key, list},
    masks, overlay,
};
use serde::Serialize;

fn truthy(value: &F) -> bool {
    match value {
        F::Bool(b) => *b,
        F::Number(n) => n.value != 0.,
        F::Text(s) => !s.is_empty(),
        F::Null => false,
        F::Record(_) | F::List(_) => !value.has("\0undefined"),
    }
}

pub fn naming(rule: &F) -> bool {
    ["as", "wrap", "joins", "belongs"]
        .iter()
        .any(|key| truthy(rule.at(key)))
        || (truthy(rule.at("spread")) && !truthy(rule.at("marks")))
}

pub fn holds(rule: &F, given: &F) -> bool {
    let value = |name: &str| given.field(name).or_else(|| rule.at("default").field(name));
    let has = |(key, wanted): &(String, F)| {
        value(key).is_some_and(|v| {
            v == wanted
                || (wanted.text() == Some("*") && truthy(v))
                || v.text().zip(wanted.text()).is_some_and(|(text, suffix)| {
                    text.strip_suffix(suffix).is_some_and(|s| s.ends_with('.'))
                })
        })
    };
    list(rule.at("when"))
        .iter()
        .any(|group| group.pairs().iter().all(has))
        && !rule.at("hidden").pairs().iter().any(has)
        && list(rule.at("unless"))
            .iter()
            .filter_map(F::text)
            .all(|name| value(name).is_none_or(|v| *v == F::Null || v.has("\0undefined")))
}

struct Rules<'a> {
    exact: &'a F,
    any: &'a F,
}

impl Rules<'_> {
    fn rule(&self, name: &str) -> &F {
        self.exact.field(name).unwrap_or(self.any.at(name))
    }

    fn counted(&self, given: &F) -> F {
        let mut result = F::Record(given.pairs().to_vec());
        for (k, v) in given.pairs() {
            if v.string("type").is_some() {
                for name in list(self.exact.at(k).at("insteadOf"))
                    .iter()
                    .filter_map(F::text)
                {
                    result.assign(name, None)
                }
            }
        }
        overlay(self.exact.at("$given"), &result)
    }

    /// Class rules run before common rules in the order of their tables.
    /// An explicit null consumes an argument even though it has no action.
    fn plan(&self, given: &F, pass: Pass) -> Plan {
        let mut plan = Plan::default();
        let exact = |key: &str| self.exact.field(key).is_some_and(|r| !naming(r));
        let mut rest = given.clone();
        for (own, rules) in [(true, self.exact), (false, self.any)] {
            if (own && pass == Pass::Shared) || (!own && pass == Pass::Class) {
                continue;
            }
            for (name, rule) in rules.pairs() {
                if !rest.has(name) || naming(rule) || (!own && exact(name)) {
                    continue;
                }
                rest.assign(name, None);
                if rule.is_object() && holds(rule, given) {
                    plan.actions.push((name.clone(), own))
                }
            }
        }
        plan.rest = rest.pairs().iter().map(|(key, _)| key.clone()).collect();
        plan
    }
}

#[derive(Serialize, Default)]
pub struct Plan {
    actions: Vec<(String, bool)>,
    rest: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pass {
    Class,
    Shared,
    All,
}

#[derive(Serialize)]
pub struct Prepared {
    children: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown: Option<String>,
    between: Option<F>,
    arguments: F,
    inside: Vec<String>,
    class: Plan,
    read: Option<F>,
    shared: Plan,
}

impl Catalog {
    /// A control supplied by the caller takes precedence over the class
    /// default and the binding. Read its arguments before leaving Rust.
    pub fn prepare_widget(&self, node: &F) -> (Option<String>, Prepared) {
        let platform = node.string("platform").unwrap_or_default();
        let class = node.string("type").unwrap_or_default();
        let tree = self.tree(platform);
        let kind = node
            .at("control")
            .string("kind")
            .or_else(|| {
                self.rules(platform, class, None)
                    .exact
                    .at("$control")
                    .string("kind")
            })
            .or_else(|| tree.kind(class))
            .map(String::from);
        let mut input = node.clone();
        input.assign("kind", kind.as_ref().map(|k| F::Text(k.clone())).as_ref());
        (kind, self.prepare(&input))
    }

    // These transformations still need the proof tool's table and style callbacks.
    pub(super) fn needs_parts(&self, platform: &str, class: &str) -> bool {
        let exact = self.rules(platform, class, None).exact;
        [
            "$frame",
            "$passes",
            "$gathers",
            "$rows",
            "$scroll",
            "$list",
            "$titles",
            "$sections",
        ]
        .iter()
        .any(|key| exact.has(key))
    }

    fn rules(&self, platform: &str, name: &str, kind: Option<&str>) -> Rules<'_> {
        let Some(index) = self.index.get(platform) else {
            return Rules {
                exact: &F::Null,
                any: &F::Null,
            };
        };
        let table = self.tables.get(platform).unwrap_or(&F::Null);
        let types = table.at("types");
        let extra;
        let names = if let Some(list) = index.names.get(name) {
            list
        } else {
            extra = super::candidates(table.at("prefixes"), name);
            &extra
        };
        let exact = names
            .iter()
            .filter(|k| *k != "*")
            .find_map(|k| types.field(k).filter(|v| v.is_object()));
        let any = kind
            .and_then(|k| index.common.get(k))
            .or_else(|| index.common.get("*"));
        Rules {
            exact: exact.unwrap_or(&F::Null),
            any: any.unwrap_or(&F::Null),
        }
    }

    fn arguments(&self, platform: &str, rules: &Rules, given: &F) -> F {
        let mut output = F::object([]);
        let mut inner = Vec::new();
        let mut joined = F::object([]);
        let counted = rules.counted(given);
        for (name, value) in counted.pairs() {
            let rule = rules.rule(name);
            if naming(rule) && !holds(rule, given) {
                continue;
            }
            if let Some(class) = value.string("type") {
                if let Some(spread) = rule.field("spread").filter(|v| truthy(v))
                    && rule
                        .field("of")
                        .is_none_or(|of| of.items().contains(value.at("type")))
                {
                    let nested = self.rules(platform, class, None);
                    let args = self.arguments(platform, &nested, value.at("arguments"));
                    let mut renamed = F::object([]);
                    for (k, v) in args.pairs() {
                        renamed.put(spread.string(k).unwrap_or(k), v.clone())
                    }
                    output = overlay(&output, &self.arguments(platform, rules, &renamed));
                    continue;
                }
                if let Some(key) = rule.string("belongs") {
                    inner.push((key, value.at("arguments")));
                    continue;
                }
            }
            if let Some(key) = rule.string("joins") {
                let mut args = F::Record(joined.at(key).at("arguments").pairs().to_vec());
                args.put(name, value.clone());
                joined.put(
                    key,
                    F::object([("type", rule.at("type").clone()), ("arguments", args)]),
                );
            } else if !rule.has("as") && !rule.has("wrap") {
                output.put(name, value.clone())
            }
            if rule.has("as") || rule.has("wrap") {
                let item = if let [class, F::Text(field)] = rule.at("wrap").items()
                    && value.text().is_some()
                {
                    F::object([
                        ("type", class.clone()),
                        ("arguments", F::object([(field.as_str(), value.clone())])),
                    ])
                } else {
                    value.clone()
                };
                let key = rule.string("as").unwrap_or(name);
                let next = output.field(key).map_or_else(
                    || item.clone(),
                    |prev| F::List([list(prev), list(&item)].concat()),
                );
                output.put(key, next);
            }
        }
        for (key, held) in inner {
            let mut node = output.at(key).clone();
            if node.string("type").is_some() {
                node.put("arguments", overlay(held, node.at("arguments")));
                output.put(key, node);
            }
        }
        for (key, label) in joined.pairs() {
            let mut value = label.clone();
            if let Some(prev) = output.field(key) {
                let args = F::object([(key.as_str(), prev.clone())]);
                value.put("arguments", overlay(&args, label.at("arguments")));
            }
            output.put(key, value);
        }
        output
    }

    pub fn plan(&self, node: &F, pass: Pass) -> Plan {
        self.rules(
            node.string("platform").unwrap_or_default(),
            node.string("type").unwrap_or_default(),
            node.string("kind"),
        )
        .plan(node.at("arguments"), pass)
    }

    pub fn prepare(&self, node: &F) -> Prepared {
        let platform = node.string("platform").unwrap_or_default();
        let name = node.string("type").unwrap_or_default();
        let rules = self.rules(platform, name, node.string("kind"));
        let given = node.at("arguments");
        let inside = given
            .pairs()
            .iter()
            .filter(|(k, v)| truthy(rules.rule(k).at("spread")) && v.string("type").is_some())
            .map(|(k, _)| k.clone())
            .collect();
        let arguments = masks::visible(
            rules.exact.at("$shows"),
            self.arguments(platform, &rules, given),
        );
        let class = rules.plan(&arguments, Pass::Class);
        let mut widget = node.clone();
        let mut rest = F::Record(
            arguments
                .pairs()
                .iter()
                .filter(|(k, _)| class.rest.contains(k))
                .cloned()
                .collect(),
        );
        widget.put("arguments", rest.clone());
        let read = self.control(&widget);
        if let Some(read) = &read {
            let mut other = F::object([]);
            for k in read.at("unresolved").items().iter().filter_map(F::text) {
                other.assign(k, rest.field(k))
            }
            rest = other
        }
        let kind = read.as_ref().and_then(|v| v.at("control").string("kind"));
        let shared = self.rules(platform, name, kind).plan(&rest, Pass::Shared);
        let tree = self.tree(platform);
        Prepared {
            children: tree.needs_children(node),
            unknown: tree.unknown(node, node.has("kind")),
            arguments,
            inside,
            class,
            read,
            shared,
            between: self.between(node),
        }
    }

    fn between(&self, node: &F) -> Option<F> {
        let rules = self.rules(node.string("platform")?, node.string("type")?, None);
        let mut result = rules.exact.field("$between")?.clone();
        let by = result.at("by").clone();
        result.assign("by", None);
        let said = overlay(rules.exact.at("$given"), node.at("arguments"));
        for (name, marks) in by.pairs() {
            if let Some((field, word)) = marks
                .string(&key(said.at(name)))
                .and_then(|s| s.split_once(' '))
            {
                if field == "variant" {
                    result.put(field, F::Text(word.into()))
                }
                if field == "number" {
                    result.put(
                        "numbers",
                        overlay(result.at("numbers"), &F::object([(word, F::numeric(1.))])),
                    )
                }
            }
        }
        Some(result)
    }
}

/// Primitive values in a widget's defaults and inline declarations.
/// Already typed values pass through without another interpretation.
pub fn declarations(pairs: &F) -> Vec<F> {
    pairs
        .items()
        .iter()
        .filter_map(|pair| {
            let [property, value] = pair.items() else {
                return None;
            };
            let name = property.text()?;
            let length = matches!(
                name,
                "fontSize"
                    | "width"
                    | "height"
                    | "top"
                    | "right"
                    | "bottom"
                    | "left"
                    | "minWidth"
                    | "minHeight"
                    | "maxWidth"
                    | "maxHeight"
                    | "gap"
                    | "paddingTop"
                    | "paddingBottom"
                    | "paddingStart"
                    | "paddingEnd"
                    | "marginTop"
                    | "marginBottom"
                    | "marginStart"
                    | "marginEnd"
                    | "marginLeft"
                    | "marginRight"
                    | "flexBasis"
                    | "borderRadius"
                    | "minInteractiveSize"
            );
            let percent = value.text().and_then(|s| s.strip_suffix('%'));
            let data = if matches!(value, F::Record(_) | F::List(_) | F::Null) {
                value.clone()
            } else if length && (value.text().is_none() || percent.is_some()) {
                let (number, unit) = if let Some(text) = percent {
                    (text.trim().parse().map_or(F::Null, F::numeric), "percent")
                } else {
                    (value.clone(), "px")
                };
                F::object([
                    ("kind", F::Text("length".into())),
                    ("value", number),
                    ("unit", F::Text(unit.into())),
                ])
            } else {
                let kind = if value.number().is_some() {
                    "number"
                } else {
                    "keyword"
                };
                F::object([("kind", F::Text(kind.into())), ("value", value.clone())])
            };
            Some(F::object([("property", property.clone()), ("value", data)]))
        })
        .collect()
}
