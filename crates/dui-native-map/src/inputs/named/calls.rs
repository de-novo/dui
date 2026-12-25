use super::{Context, F, Result, colors, resolved, special};
use crate::foundation::number::{js_text, six_decimals};
use std::collections::BTreeSet;

fn contains(list: &F, key: &str) -> bool {
    list.items().iter().any(|v| v.text() == Some(key))
}

struct Template<'a> {
    path: &'a str,
    args: F,
    used: BTreeSet<String>,
}

impl Template<'_> {
    fn fill(&mut self, v: &F) -> Result<Option<F>> {
        if let F::List(items) = v {
            let items = items
                .iter()
                .map(|item| self.fill(item).map(|v| v.unwrap_or(F::Null)))
                .collect::<Result<_>>()?;
            return Ok(Some(F::List(items)));
        }
        if !v.is_object() {
            return Ok(Some(v.clone()));
        }
        if let Some(name) = v.string("$").or_else(|| v.string("$v")) {
            self.used.insert(name.into());
            let Some(given) = self.args.field(name) else {
                return Ok(v.field("else").cloned());
            };
            let invalid = || format!("Unresolved argument {name} of {}", self.path);
            if (v.has("times") || v.has("unit")) && given.has("unit") {
                return Err(invalid());
            }
            if let Some(factor) = v.at("times").number() {
                let n = given.at("value").number().ok_or_else(invalid)?;
                let mut arg = resolved(F::numeric(six_decimals(n * factor)));
                arg.assign("unit", v.field("unit"));
                return Ok(Some(arg));
            }
            if v.has("$v") {
                return Ok(given.field("value").cloned());
            }
            let mut arg = given.clone();
            if let Some(unit) = v.field("unit") {
                arg.put("unit", unit.clone())
            }
            return Ok(Some(arg));
        }
        let mut out = F::object([]);
        for (k, item) in v.pairs() {
            if let Some(value) = self.fill(item)? {
                out.put(k, value)
            }
        }
        Ok(Some(out))
    }
}

impl Context<'_> {
    fn construct(&self, path: &str, call: &F, given: &F, depth: u8) -> Result<F> {
        let mut args = F::object([]);
        for (k, v) in given.pairs() {
            if !v.is_object() {
                return Err(format!("Unresolved argument {k} of {path}"));
            }
            if contains(call.at("ignore"), k) {
                continue;
            }
            let arg = if special(v) || special(v.at("value")) {
                self.node(v, depth + 1)?
            } else if matches!(v.at("value"), F::List(_)) {
                let mut arg = v.clone();
                arg.put("value", self.deep(v.at("value"), depth)?);
                arg
            } else {
                v.clone()
            };
            args.put(k, arg)
        }
        let spec = call
            .at("make")
            .items()
            .iter()
            .find(|s| {
                s.at("needs")
                    .items()
                    .iter()
                    .all(|k| k.text().is_some_and(|name| args.has(name)))
            })
            .ok_or_else(|| format!("{path} needs other arguments"))?;
        let used = spec
            .at("needs")
            .items()
            .iter()
            .filter_map(F::text)
            .map(str::to_owned)
            .collect();
        let mut template = Template { path, args, used };
        let result = if let Some(color) = spec.string("color") {
            let parts = template.fill(spec.at("parts"))?.unwrap_or(F::Null);
            resolved(colors::make(color, &template.args, &parts)?)
        } else {
            template.fill(spec.at("is"))?.unwrap_or(F::Null)
        };
        if let Some((k, _)) = template
            .args
            .pairs()
            .iter()
            .find(|(k, _)| !template.used.contains(k))
        {
            return Err(format!("Unknown argument {k} of {path}"));
        }
        Ok(result)
    }

    fn choice(&self, path: &str, call: &F, args: &F, depth: u8) -> Result<F> {
        let next = |node: &F| self.node(node, depth + 1);
        if let Some(select) = call.field("select") {
            let k = select.string("argument").unwrap_or_default();
            let key = if let Some(node) = args.field(k) {
                let arg = next(node)?;
                let v = arg.at("value");
                v.text()
                    .map(str::to_owned)
                    .or_else(|| v.number().map(js_text))
                    .unwrap_or_else(|| v.to_json().to_string())
            } else {
                select.string("missing").unwrap_or_default().into()
            };
            return next(
                select
                    .at("cases")
                    .field(&key)
                    .ok_or_else(|| format!("{path} needs a known {k}"))?,
            );
        }
        if let Some(pick) = call.field("pick") {
            if let Some((k, _)) = args
                .pairs()
                .iter()
                .find(|(k, _)| !matches!(k.as_str(), "index" | "count"))
            {
                return Err(format!("{path} returns another value for this {k}"));
            }
            let number = |k| {
                next(args.at(k))?
                    .at("value")
                    .number()
                    .filter(|n| n.fract() == 0.)
                    .ok_or_else(|| format!("{path} needs the index and the count of its items"))
            };
            let (i, n) = (number("index")?, number("count")?);
            if i < 0. || i >= n {
                return Err(format!("{path} needs the index and the count of its items"));
            }
            return next(pick.at(if n == 1. {
                "only"
            } else if i == 0. {
                "first"
            } else if i == n - 1. {
                "last"
            } else {
                "middle"
            }));
        }
        let rule = call.at("match");
        let k = rule.string("argument").unwrap_or_default();
        let c = colors::channels(next(args.at(k))?.at("value"))
            .ok_or_else(|| format!("Unresolved argument {k} of {path}"))?;
        let mut name = rule.at("else");
        for pair in rule.at("pairs").items() {
            if let [key, answer] = pair.items()
                && colors::channels(next(&F::object([("api", key.clone())]))?.at("value"))
                    == Some(c)
            {
                name = answer;
                break;
            }
        }
        next(&F::object([("api", name.clone())]))
    }

    fn tonal(&self, rule: &F, args: &F, depth: u8) -> Result<F> {
        let next = |v: &F| self.node(v, depth + 1);
        let raised = next(args.at(rule.string("elevation").unwrap_or_default()))?;
        let elevation = raised
            .at("value")
            .number()
            .filter(|n| *n >= 0. && raised.string("unit") == Some("dp"))
            .ok_or("Unresolved tonal elevation")?;
        let under = next(rule.at("surface"))?;
        let tint = next(rule.at("tint"))?;
        let read =
            |v: &F| colors::channels(v.at("value")).ok_or("Unresolved color of the tonal surface");
        let base = read(&under)?;
        let mut top = read(&tint)?;
        if elevation == 0. {
            return Ok(resolved(colors::rgba(base)));
        }
        top[3] = ((4.5 * (elevation + 1.).ln() + 2.) / 100. * 255.).round();
        Ok(resolved(colors::composite(top, under.at("value"))?))
    }

    pub(super) fn call(&self, path: &str, call: &F, args: &F, depth: u8) -> Result<F> {
        if call.has("make") {
            return self.construct(path, call, args, depth);
        }
        if let Some(tonal) = call.field("tonal") {
            return self.tonal(tonal, args, depth);
        }
        if ["select", "pick", "match"].iter().any(|k| call.has(k)) {
            return self.choice(path, call, args, depth);
        }
        let mut members = call
            .field("members")
            .cloned()
            .unwrap_or_else(|| F::object([]));
        for (k, v) in args.pairs() {
            if !v.is_object() {
                return Err(format!("Unresolved argument {k} of {path}"));
            }
            if let Some(allowed) = call.at("given").field(k) {
                if !allowed.items().contains(v.at("value")) {
                    return Err(format!("{path} returns another value for this {k}"));
                }
                continue;
            }
            let target = call.at("rename").string(k).unwrap_or(k);
            if members.has(target) || contains(call.at("takes"), target) {
                if v.at("value") != &F::Null {
                    members.put(target, v.clone())
                }
            } else if call.at("is").string("by") != Some(k) {
                return Err(format!("Unknown argument {k} of {path}"));
            }
        }
        let Some(node) = call.field("is") else {
            return self.node(&F::object([("members", members)]), depth + 1);
        };
        if let Some(cases) = node.field("cases") {
            let k = node.string("by").unwrap_or_default();
            let arg = args.at(k);
            let fail = || format!("The value depends on {k}");
            let size = arg
                .at("value")
                .number()
                .filter(|_| arg.string("unit") == Some("dp"))
                .ok_or_else(fail)?;
            let case = cases
                .items()
                .iter()
                .find(|case| {
                    case.at("below")
                        .at("value")
                        .number()
                        .is_none_or(|n| size < n)
                        && case
                            .at("upTo")
                            .at("value")
                            .number()
                            .is_none_or(|n| size <= n)
                })
                .ok_or_else(fail)?;
            return self.node(case.at("is"), depth + 1);
        }
        self.node(node, depth + 1)
    }
}
