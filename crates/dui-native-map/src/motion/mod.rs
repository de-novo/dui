//! Resolve named motion inputs from the published tables. Motion constructors
//! return the original gap text on failure, before a track is attached.
use crate::FactValue as F;
use serde::Deserialize;
use std::sync::LazyLock;
mod arguments;
pub mod assembly;
mod curves;
pub mod native;
mod points;
pub mod prepare;
mod scroll;
pub mod solvers;
mod timing;

type Read<T> = Result<T, String>;
static DATA: LazyLock<serde_json::Result<F>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../../rules/input/motion.v1.json")));
fn data() -> Read<&'static F> {
    DATA.as_ref().map_err(ToString::to_string)
}
fn text(s: &str) -> F {
    F::Text(s.to_owned())
}
fn number(n: f64) -> F {
    F::numeric(n)
}
fn numbers(values: impl IntoIterator<Item = f64>) -> F {
    F::List(values.into_iter().map(number).collect())
}

fn gap(key: &str, detail: &str) -> String {
    let reason = data()
        .ok()
        .and_then(|v| v.at("gaps").string(key))
        .unwrap_or(key);
    if detail.is_empty() {
        reason.to_owned()
    } else {
        format!("{reason}: {detail}")
    }
}
fn overlay(base: &F, adjust: &F) -> F {
    let mut out = F::Record(base.pairs().to_vec());
    for (k, v) in adjust.pairs() {
        out.put(k, v.clone())
    }
    out
}
const GROUPS: &[&str] = &[
    "constants",
    "curves",
    "timings",
    "properties",
    "transitions",
    "widgets",
    "effects",
    "shared",
    "resizes",
    "levels",
    "paths",
    "simulations",
    "builders",
    "drives",
    "behaviors",
    "symbols",
    "starts",
    "routes",
];

fn inherit(platforms: &F, name: &str, left: usize) -> Read<F> {
    let entry = platforms
        .field(name)
        .ok_or_else(|| gap("The platform has no motion table", name))?;
    let Some(parent) = entry.string("extends") else {
        return Ok(entry.clone());
    };
    let base = inherit(
        platforms,
        parent,
        left.checked_sub(1).ok_or("Cyclic motion table")?,
    )?;
    let mut result = overlay(&base, entry);
    for k in GROUPS {
        result.put(k, overlay(base.at(k), entry.at(k)))
    }
    Ok(result)
}
static TABLES: LazyLock<Read<F>> = LazyLock::new(|| {
    let raw = data()?.at("platforms");
    raw.pairs()
        .iter()
        .map(|(key, _)| Ok((key.clone(), inherit(raw, key, raw.pairs().len())?)))
        .collect::<Read<_>>()
        .map(F::Record)
});

pub fn table(platform: &str) -> Read<&'static F> {
    let name = platform.to_lowercase();
    TABLES
        .as_ref()
        .map_err(Clone::clone)?
        .field(&name)
        .ok_or_else(|| gap("The platform has no motion table", &name))
}

fn merged(rules: &F, rule: &F, left: usize) -> Read<F> {
    let Some(parent) = rule.string("same") else {
        return Ok(rule.clone());
    };
    let base = merged(
        rules,
        rules.at(parent),
        left.checked_sub(1).ok_or("Cyclic motion rule")?,
    )?;
    let mut value = base.clone();
    for (k, v) in rule.pairs() {
        if k != "same" {
            value.put(k, v.clone())
        }
    }
    value.put(
        "defaults",
        overlay(base.at("defaults"), rule.at("defaults")),
    );
    Ok(value)
}

pub fn rule(platform: &str, group: &str, name: &str) -> Read<Option<F>> {
    let t = table(platform)?;
    let rules = t.at(group);
    let mut names = vec![name];
    // Each package prefix may occur once in declaration order. A complete
    // spelling wins over every shorter one.
    for prefix in t.at("prefixes").items().iter().filter_map(F::text) {
        for index in 0..names.len() {
            if let Some(short) = names[index].strip_prefix(prefix)
                && !names.contains(&short)
            {
                names.push(short)
            }
        }
    }
    names
        .into_iter()
        .find_map(|n| rules.field(n))
        .map(|r| merged(rules, r, rules.pairs().len()))
        .transpose()
}

fn numeric(platform: &str, value: &F, what: &str) -> Read<f64> {
    if let Some(n) = value.number() {
        return Ok(n);
    }
    if let Some(name) = value.text() {
        let constant = rule(platform, "constants", name)?;
        let found = constant.as_ref().unwrap_or(value);
        if let Some(reason) = found.string("open") {
            return Err(gap(reason, name));
        }
        if found.text() == Some("infinite") {
            return Ok(f64::INFINITY);
        }
        if let Some(n) = found.number() {
            return Ok(n);
        }
    }
    Err(gap("A motion value is not known", what))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Prepare(prepare::Action),
    Assemble(assembly::Action),
    Scroll(scroll::Action),
    Solve(solvers::Solver),
    Table,
    Gaps,
    Rule,
    Arguments,
    Number,
    Curve,
    Approximate,
    Time,
    Repeat,
    Faster,
}
impl Action {
    pub fn read(self, input: &F) -> Read<F> {
        let platform = input.string("platform").unwrap_or_default();
        let value = input.at("value");
        match self {
            Self::Prepare(action) => action.read(input),
            Self::Assemble(action) => action.read(input),
            Self::Scroll(action) => action.read(input),
            Self::Solve(action) => action.read(input),
            Self::Gaps => Ok(data()?.at("gaps").clone()),
            Self::Table => table(platform).cloned(),
            Self::Rule => Ok(rule(
                platform,
                input.string("group").unwrap_or_default(),
                input.string("name").unwrap_or_default(),
            )?
            .unwrap_or(F::Null)),
            Self::Arguments => arguments::plan(input),
            Self::Number => numeric(platform, value, input.string("what").unwrap_or_default())
                .map(timing::amount),
            Self::Curve => curves::read(platform, value, 0),
            Self::Approximate => {
                points::approximate(value, input.at("near").number().unwrap_or_default())
            }
            Self::Time => timing::milliseconds(platform, input).map(timing::amount),
            Self::Repeat => timing::repeated(input),
            Self::Faster => timing::faster(input),
        }
    }
}
#[cfg(test)]
mod tests;
