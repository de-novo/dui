//! Resolve the view returned by a builder before applying layout inheritance.
use super::{F, Tree, has, last, merge, name, pair, pushed, text, with_args, without, word};

pub(super) fn result(value: &F) -> Option<&F> {
    // Code without an observed result remains unknown. An explicit
    // null is a result and can suppress a fallback.
    let returned = value.field("result").unwrap_or(value);
    (value.text().is_none() && defined(returned)).then_some(returned)
}

fn defined(v: &F) -> bool {
    !v.has("\0undefined")
}

pub(super) fn present(v: &F) -> bool {
    *v != F::Null && defined(v)
}

fn view(v: &F) -> bool {
    v.text().is_some() || v.string("type").is_some()
}

fn placed(view: &F, node: &F, rule: &F) -> F {
    let mut out = view.clone();
    if !present(view.at("location")) {
        out.assign("location", node.field("location"))
    }
    let Some(prefix) = rule.string("prefix") else {
        return out;
    };
    let given = node.at("arguments");
    let known = |k: &str| {
        given.field(k).is_some_and(defined)
            || node.at("facts").items().iter().any(|v| last_path(v) == k)
    };
    let moves = rule
        .at("needs")
        .items()
        .iter()
        .filter_map(F::text)
        .all(known);
    let replace = |key: &str, own: bool| {
        (moves && key.starts_with(prefix)) || (has(rule.at("also"), key) && (own || known(key)))
    };
    let mut args = F::object([]);
    let mut facts = vec![];
    for (source, own) in [(view, false), (node, true)] {
        for (key, v) in source.at("arguments").pairs() {
            if replace(key, own) == own {
                args.put(key, v.clone())
            }
        }
        facts.extend(
            source
                .at("facts")
                .items()
                .iter()
                .filter(|v| replace(last_path(v), own) == own)
                .cloned(),
        )
    }
    out.put("arguments", args);
    if !facts.is_empty() {
        out.put("facts", F::List(facts))
    }
    out
}

fn last_path(v: &F) -> &str {
    last(v.string("path").unwrap_or_default())
}

impl Tree<'_> {
    pub(super) fn lookup<'r>(&self, rules: &'r F, kind: &str) -> &'r F {
        if rules.pairs().is_empty() {
            return &F::Null;
        }
        let extra;
        let keys = if let Some(names) = self.index.and_then(|i| i.names.get(kind)) {
            names
        } else {
            extra = crate::content::candidates(self.rules.at("prefixes"), kind);
            &extra
        };
        keys.iter().find_map(|k| rules.field(k)).unwrap_or(&F::Null)
    }

    pub(super) fn includes(&self, classes: &F, class: &str) -> bool {
        if classes.items().is_empty() {
            return false;
        }
        crate::content::candidates(self.rules.at("prefixes"), class)
            .iter()
            .any(|n| has(classes, n))
    }

    fn stand_in<'v>(&self, mut item: &'v F) -> &'v F {
        while item.string("type").is_some() {
            if let Some(v) = item.field("result").filter(|v| view(v)) {
                item = v;
                continue;
            }
            let entries = self.lookup(self.rules.at("replacedBy"), name(item));
            let next = entries.items().iter().find_map(|entry| {
                let key = entry.text().or_else(|| entry.string("argument"))?;
                let value = item.at("arguments").field(key)?;
                if !value.has("result") && value.string("type").is_none() {
                    return None;
                }
                if let Some(types) = entry.field("of") {
                    let wanted = self.lookup(types, name(value));
                    if *wanted == F::Null
                        || !wanted
                            .pairs()
                            .iter()
                            .all(|(k, v)| Some(word(value.at("arguments").at(k))) == v.text())
                    {
                        return None;
                    }
                }
                result(value)
            });
            let Some(v) = next.filter(|v| view(v)) else {
                break;
            };
            item = v
        }
        item
    }

    pub fn layout(&self, written: &F) -> F {
        let mut item = self.stand_in(written).clone();
        loop {
            let rule = self.lookup(self.rules.at("layouts"), name(&item));
            let Some(key) = rule.string("layout") else {
                return item;
            };
            let given = item.at("arguments");
            let mut rest = without(given, &[key]);
            if let Some(flag) = rule.string("while")
                && rest.at(flag) != &F::Bool(true)
            {
                rest.assign(flag, None);
                item.put("arguments", rest);
                pushed(&mut item, "declares", pair("display", text("none")));
                return item;
            }
            if !present(given.at(key)) {
                return item;
            }
            let Some(v) = result(given.at(key)).filter(|v| v.string("type").is_some()) else {
                item.put("arguments", rest);
                item.put(
                    "unknown",
                    text(&format!(
                        "The views in the layout of {} are not among the facts",
                        name(&item)
                    )),
                );
                return item;
            };
            item = placed(v, &item, rule.at("keeps"))
        }
    }

    pub fn unknown(&self, item: &F, known: bool) -> Option<String> {
        let class = name(item);
        let told = ["children", "facts", "declares", "control"]
            .iter()
            .any(|k| item.has(k))
            || !item.at("arguments").pairs().is_empty();
        let app = class.starts_with(|c: char| c.is_ascii_uppercase())
            && class
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_');
        (item.string("platform") == Some("flutter")
            && app
            && !told
            && !known
            && self.lookup(self.rules.at("types"), class) == &F::Null)
            .then(|| format!("What {class} of the app builds is not known"))
    }

    fn tab(&self, item: &F) -> Option<F> {
        let rule = self.lookup(self.rules.at("tabPages"), name(item));
        let given = item.field("arguments").filter(|v| v.is_object())?;
        let (controller, bar, pages, current) = (
            rule.string("controller")?,
            rule.string("bar")?,
            rule.string("pages")?,
            rule.string("current")?,
        );
        let held = given.at(controller);
        let held_args = held
            .string("type")
            .map_or(&F::Null, |_| held.at("arguments"));
        let stated = rule
            .at("position")
            .items()
            .iter()
            .filter_map(F::text)
            .find_map(|k| held_args.field(k).filter(|v| defined(v)));
        if present(held) && stated.is_none() {
            return None;
        }
        let position = stated
            .filter(|v| present(v))
            .or_else(|| {
                given
                    .at(bar)
                    .at("arguments")
                    .field(current)
                    .filter(|v| present(v))
            })
            .cloned()
            .unwrap_or_else(|| F::numeric(0.));
        let mut args = without(given, &[controller, bar, pages]);
        if let Some(v) = given.field(bar).filter(|v| defined(v)) {
            let patch = F::object([(current, position.clone())]);
            args.put(
                bar,
                if v.string("type").is_some() {
                    with_args(v, merge(v.at("arguments"), &patch))
                } else {
                    v.clone()
                },
            )
        }
        if let Some(v) = given.field(pages).filter(|v| defined(v)) {
            let page = result(v).and_then(|all| {
                let F::List(entries) = all else { return None };
                let index = position.number()?;
                if index >= entries.len() as f64 {
                    return None;
                }
                // An invalid subscript yields an unknown callback result,
                // never the first page from a saturating cast to usize.
                Some(if index < 0. || index.fract() != 0. {
                    F::object([("\0undefined", F::Bool(true))])
                } else {
                    entries[index as usize].clone()
                })
            });
            args.put(
                pages,
                page.map_or_else(|| v.clone(), |v| F::object([("result", v)])),
            )
        }
        Some(with_args(item, args))
    }

    fn counter(&self, item: &F, lengths: &F) -> Option<F> {
        let rule = self.rules.at("fieldCounter");
        if !self.includes(rule.at("fields"), name(item)) {
            return None;
        }
        let given = item.at("arguments");
        let builder = given.at("buildCounter");
        let limit = given.at("maxLength");
        if !present(builder) && !present(limit) {
            return None;
        }
        let mut args = without(given, &["buildCounter", "maxLength"]);
        let decoration = if args.at("decoration").has("type") {
            args.at("decoration").at("arguments")
        } else {
            &args
        };
        if present(decoration.at("counter")) || present(decoration.at("counterText")) {
            return Some(with_args(item, args));
        }
        if present(builder) {
            match result(builder) {
                None => args.put("buildCounter", builder.clone()),
                Some(v) if present(v) => args.put("counter", v.clone()),
                Some(_) => {}
            }
        } else {
            let none = rule.at("none");
            let most = if limit == none.at("name") {
                none.at("value")
            } else {
                limit
            }
            .number()?;
            let default = text("");
            let s = [
                args.at("controller").at("arguments").at("text"),
                args.at("text"),
                args.at("initialValue"),
            ]
            .into_iter()
            .find(|v| present(v))
            .unwrap_or(&default)
            .text()?;
            let count = lengths
                .at(s)
                .number()
                .unwrap_or_else(|| s.chars().count() as f64);
            let over = most > 0.
                && count > most
                && !present(decoration.at("errorText"))
                && !present(args.at("errorText"));
            args.put(
                "counterText",
                text(&if most > 0. {
                    format!("{count}/{most}")
                } else {
                    count.to_string()
                }),
            );
            if over {
                args.put("errorText", text(""))
            }
        }
        Some(with_args(item, args))
    }

    pub fn contextual(&self, item: &F, lengths: &F) -> F {
        let tab = self.tab(item);
        let view = tab.as_ref().unwrap_or(item);
        let counted = self.counter(view, lengths);
        counted.or(tab).unwrap_or_else(|| item.clone())
    }
}

/// Return indices only. The caller owns the already converted model nodes
/// and can attach the source reference without serializing their subtrees.
pub fn scroll(children: &[F], style: &F, from: &F) -> Option<F> {
    let keyword = |key: &str| {
        style
            .items()
            .iter()
            .rev()
            .find(|s| s.string("property") == Some(key))
            .and_then(|s| s.at("value").string("value"))
    };
    let axis = match keyword("direction")? {
        "row" | "row-reverse" => "overflowX",
        "column" | "column-reverse" => "overflowY",
        _ => return None,
    };
    if !matches!(keyword(axis), Some("scroll" | "auto")) {
        return None;
    }
    let indices = children
        .iter()
        .enumerate()
        .filter(|(_, child)| {
            child.string("kind") == Some("element")
                && !child
                    .at("style")
                    .items()
                    .iter()
                    .any(|s| s.string("property") == Some("shrink"))
        })
        .map(|(i, _)| F::numeric(i as f64))
        .collect();
    let value = F::object([("kind", text("number")), ("value", F::numeric(0.))]);
    let declaration = F::object([
        ("property", text("shrink")),
        ("value", value),
        ("from", from.clone()),
    ]);
    Some(F::object([
        ("indices", F::List(indices)),
        ("declaration", declaration),
    ]))
}
