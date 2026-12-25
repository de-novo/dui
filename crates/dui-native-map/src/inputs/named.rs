//! Resolve a fact without losing sibling order, a member's problem or the
//! difference between an absent declaration and an explicit null.
use super::{F, Inputs, Result, colors};

mod calls;

pub fn canonical(platform: &str, path: &str) -> String {
    if platform != "Compose" {
        return path.into();
    }
    let path = path.strip_suffix("$default").unwrap_or(path);
    let base = path.len().saturating_sub(8);
    if let Some(suffix) = path.get(base..).and_then(|s| s.strip_prefix('-'))
        && suffix.len() == 7
        && suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return path[..base].into();
    }
    path.into()
}

pub fn every_state(mut fact: F) -> F {
    let value = fact.at("value");
    let name = value.string("type").unwrap_or_default();
    let class = name
        .strip_prefix("widgets.")
        .or_else(|| name.strip_prefix("material."))
        .unwrap_or(name);
    if fact.string("platform") == Some("Flutter")
        && matches!(
            class,
            "WidgetStatePropertyAll"
                | "MaterialStatePropertyAll"
                | "WidgetStateProperty.all"
                | "MaterialStateProperty.all"
        )
    {
        let inner = value.at("arguments").field("value").cloned();
        if let Some(arg) = inner.as_ref().filter(|v| v.has("value")) {
            fact.assign("unit", arg.field("unit"));
            fact.assign("value", arg.field("value"));
        } else {
            fact.assign("value", inner.as_ref())
        }
    }
    fact
}

fn select(fact: F) -> Vec<F> {
    let items = fact.at("value").at("selector").items();
    if items.is_empty() || !items.iter().all(F::is_object) {
        return vec![fact];
    }
    let mut opposite = vec![];
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    for item in items {
        let (mut names, mut rest) = (vec![], vec![]);
        for state in item.at("states").items().iter().filter_map(F::text) {
            match state {
                "enabled" => (),
                "-enabled" => names.push("disabled"),
                s => {
                    if let Some(negative) = s.strip_prefix('-') {
                        rest.push(negative)
                    } else {
                        names.push(s)
                    }
                }
            }
        }
        if names.is_empty() {
            if rest.is_empty() {
                names = opposite.clone()
            } else {
                opposite.extend(rest)
            }
        }
        let key = names.join("/");
        if !seen.insert(key.clone()) {
            continue;
        }
        let mut chosen = fact.clone();
        for k in ["value", "unit"] {
            chosen.assign(k, item.field(k))
        }
        super::bundles::join(&mut chosen, "state", Some(&key));
        out.push(chosen);
    }
    out
}

impl Inputs {
    pub fn resolve(&self, facts: &[F], theme: &F) -> Vec<F> {
        let mut out = vec![];
        for input in facts {
            let mut fact = input.clone();
            let platform = input.string("platform").unwrap_or_default();
            if let Some(path) = input.string("path") {
                fact.put("path", F::Text(canonical(platform, path)))
            }
            let fact = every_state(fact);
            if !self.platforms.contains(platform) {
                out.push(fact);
                continue;
            }
            let context = Context {
                db: self,
                platform,
                theme,
            };
            for mut item in select(fact) {
                if let Err(reason) = context.read(&mut item) {
                    item.assign("value", None);
                    item.put("problem", F::Text(reason));
                }
                out.push(item)
            }
        }
        out
    }
}

struct Context<'a> {
    db: &'a Inputs,
    platform: &'a str,
    theme: &'a F,
}

fn special(v: &F) -> bool {
    ["api", "selector", "members", "cases"]
        .iter()
        .any(|k| v.has(k))
}

fn resolved(value: F) -> F {
    F::object([("value", value)])
}

fn flatten(args: &F, nested: bool) -> Result<F> {
    let mut out = F::object([]);
    for (key, node) in args.pairs() {
        if let Some(members) = node.field("members") {
            let inner = flatten(members, nested)?;
            if nested {
                out.put(key, resolved(inner))
            } else {
                for (k, v) in inner.pairs() {
                    out.put(&format!("{key}.{k}"), v.clone())
                }
            }
        } else {
            if !nested && let Some(reason) = node.at("value").string("\0error") {
                return Err(reason.into());
            }
            out.put(key, node.clone())
        }
    }
    Ok(out)
}

impl Context<'_> {
    fn read(&self, fact: &mut F) -> Result<()> {
        let path = fact.string("path").unwrap_or_default();
        let input = format!("{}/{path}", self.platform);
        let v = fact.at("value");
        let result = if let Some(call) = self
            .db
            .calls
            .get(&input)
            .filter(|_| v.is_object() && !fact.has("unit") && !v.has("api"))
        {
            self.call(path, call, v, 0)?
        } else if matches!(v, F::List(_)) {
            fact.put("value", self.deep(v, 0)?);
            return Ok(());
        } else if !v.is_object() {
            return Ok(());
        } else if v.string("drawable").is_some() {
            fact.put("value", self.bare(v)?);
            return Ok(());
        } else if special(v) {
            self.node(v, 0)?
        } else {
            let needs = |a: &F| special(a) || special(a.at("value"));
            if !v.pairs().iter().any(|(_, a)| needs(a)) {
                return Ok(());
            }
            let mut args = F::object([]);
            for (k, a) in v.pairs() {
                args.put(
                    k,
                    if needs(a) {
                        self.node(a, 0)?
                    } else {
                        a.clone()
                    },
                )
            }
            fact.put("value", flatten(&args, false)?);
            return Ok(());
        };
        if let Some(members) = result.field("members") {
            fact.put(
                "value",
                flatten(members, self.db.bundles.contains_key(&input))?,
            );
        } else {
            fact.assign("value", result.field("value"))
        }
        fact.assign("unit", result.field("unit"));
        Ok(())
    }

    fn node(&self, node: &F, depth: u8) -> Result<F> {
        if depth > 16 {
            return Err("A named value refers to itself".into());
        }
        if node == &F::Null {
            return Ok(resolved(F::Null));
        }
        if !node.is_object() {
            return Err("Unresolved native style value or unit".into());
        }
        if special(node.at("value")) && !node.has("unit") {
            return self.node(node.at("value"), depth + 1);
        }
        if let Some(api) = node.string("api") {
            let key = format!("{}/{api}", self.platform);
            if let Some(call) = self.db.calls.get(&key) {
                return self.call(api, call, node.at("args"), depth);
            }
            let known = self.db.values.get(&key);
            let val = match self.theme.field(api) {
                Some(arg) => arg,
                None => {
                    let entry = known.ok_or_else(|| format!("Unknown named value {api}"))?;
                    if entry.at("theme") == &F::Bool(true) {
                        return Err(format!(
                            "The app's theme sets {api}, and the facts do not include it"
                        ));
                    }
                    entry.at("node")
                }
            };
            let mut result = self.node(val, depth + 1)?;
            if let Some(corners) = node.field("with") {
                let mut shape = result.at("value").clone();
                let mut sides = shape.at("corners").clone();
                if !sides.is_object() {
                    return Err("Only a corner shape can replace corners".into());
                }
                for (k, v) in corners.pairs() {
                    sides.put(k, v.clone())
                }
                shape.put("corners", sides);
                result = resolved(shape)
            }
            if node.has("alpha") || node.has("over") {
                let mut c =
                    colors::channels(result.at("value")).ok_or("Only a color takes an alpha")?;
                if let Some(alpha) = node.at("alpha").number() {
                    c[3] = (alpha * 255.).round()
                }
                let color = if let Some(over) = node.field("over") {
                    colors::composite(c, self.node(over, depth + 1)?.at("value"))?
                } else {
                    colors::rgba(c)
                };
                return Ok(resolved(color));
            }
            return Ok(result);
        }
        if node.has("cases") {
            return Err(format!(
                "The value depends on {}, which the call does not name",
                node.string("by").unwrap_or("undefined")
            ));
        }
        if let Some(members) = node.field("members") {
            let mut out = F::object([]);
            for (k, v) in members.pairs() {
                let arg = if v == &F::Null || special(v) || special(v.at("value")) {
                    self.node(v, depth + 1).unwrap_or_else(|reason| {
                        resolved(F::object([("\0error", F::Text(reason))]))
                    })
                } else {
                    v.clone()
                };
                out.put(k, arg)
            }
            return Ok(F::object([("members", out)]));
        }
        if node.has("selector") {
            return Err("A state list is only valid as a whole value".into());
        }
        Ok(node.clone())
    }

    fn deep(&self, v: &F, depth: u8) -> Result<F> {
        if let F::List(items) = v {
            return items
                .iter()
                .map(|item| self.deep(item, depth))
                .collect::<Result<_>>()
                .map(F::List);
        }
        if !special(v) {
            return Ok(v.clone());
        }
        let node = self.node(v, depth + 1)?;
        if node.has("members") {
            return Err("A value object cannot be part of a list".into());
        }
        Ok(node.at("value").clone())
    }

    fn bare(&self, v: &F) -> Result<F> {
        if let F::List(items) = v {
            return items
                .iter()
                .map(|item| self.bare(item))
                .collect::<Result<_>>()
                .map(F::List);
        }
        if !v.is_object() {
            return Ok(v.clone());
        }
        if special(v) {
            let node = self.node(v, 0)?;
            if node.has("members") {
                return Err("A value object cannot be part of a drawable".into());
            }
            if node.has("unit") {
                return Ok(node);
            }
            return Ok(node.at("value").clone());
        }
        let mut out = F::object([]);
        for (k, item) in v.pairs() {
            out.put(k, self.bare(item)?)
        }
        Ok(out)
    }
}
