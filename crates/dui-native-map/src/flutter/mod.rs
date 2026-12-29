//! Flutter widget arguments that depend on the enclosing element or theme.
//! Keep source indices until the surrounding pass applies the changes.
use crate::{
    FactValue as F,
    foundation::{fields::plain_fields, number::six_decimals},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};
use std::collections::BTreeMap;

mod buttons;
mod control_styles;
mod controls;
mod defaults;
mod editing;
pub(crate) use editing::position_offset;
mod font_settings;
mod icon_theme;
pub use icon_theme::IconScope;
mod placement;
mod text_style;
mod typography;
mod wheel;

pub use control_styles::{Styles, control_styles};
pub use controls::{action, adapt, wheel_bands};

type Result<T> = std::result::Result<T, String>;

#[derive(Deserialize)]
pub struct Scope {
    rule: V,
    facts: Vec<V>,
    ids: Vec<usize>,
    around: Vec<V>,
}

#[derive(Default, Serialize)]
pub struct Change {
    gives: Vec<V>,
    take: Vec<usize>,
    changes: BTreeMap<usize, V>,
    #[serde(skip_serializing_if = "Option::is_none")]
    instead: Option<BTreeMap<usize, V>>,
}

fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}

fn last(v: &V) -> &str {
    text(v).rsplit('.').next().unwrap_or_default()
}

fn bare(v: &V) -> &V {
    if v.as_object().is_some_and(|o| o.len() == 1) {
        v.get("value").unwrap_or(v)
    } else {
        v
    }
}

fn fields(v: &V) -> V {
    serde_json::from_value(v.clone())
        .map(plain_fields)
        .map(|f| f.to_json())
        .unwrap_or_default()
}

fn number(v: &V, name: &str) -> Result<f64> {
    v.get("value")
        .unwrap_or(v)
        .as_f64()
        .ok_or_else(|| format!("{name} is not one number"))
}

fn dp(n: f64) -> V {
    json!({"value":n,"unit":"dp"})
}

// Round derived lengths and nested style values once, at the same boundary
// as the surrounding pass. Facts handed through unchanged keep their precision.
fn round_value(v: &mut V) {
    match v {
        V::Object(fields) => fields.values_mut().for_each(round_value),
        V::Array(items) => items.iter_mut().for_each(round_value),
        V::Number(n) => {
            if n.is_f64()
                && let Some(x) = n.as_f64()
            {
                *v = json!(six_decimals(x));
            }
        }
        V::Null | V::Bool(_) | V::String(_) => {}
    }
}

fn radii(mut radius: impl FnMut(&str) -> Result<f64>) -> Result<V> {
    let mut out = json!({});
    for name in ["topLeft", "topRight", "bottomRight", "bottomLeft"] {
        let n = dp(radius(name)?);
        for axis in ["x", "y"] {
            out[format!("{name}.{axis}")] = n.clone();
        }
    }
    Ok(out)
}

fn matches_path(names: &V, path: &str) -> bool {
    names == path
        || names
            .as_array()
            .is_some_and(|keys| keys.iter().any(|k| k == path))
}

impl Scope {
    fn own(&self) -> &V {
        &self.facts[self.ids[self.ids.len() - 1]]
    }

    fn value(&self) -> &V {
        &self.own()["value"]
    }

    fn given(&self, key: &str) -> &V {
        self.ids
            .iter()
            .rev()
            .map(|i| &self.facts[*i])
            .find(|f| last(&f["path"]) == key)
            .map_or(&V::Null, |f| bare(&f["value"]))
    }

    fn named(&self, key: &str) -> Option<usize> {
        self.facts
            .iter()
            .enumerate()
            .rfind(|(i, f)| !self.ids.contains(i) && last(&f["path"]) == key)
            .map(|(i, _)| i)
    }

    fn near(&self, key: &str) -> Option<&V> {
        Some(bare(self.facts[self.named(key)?].get("value")?))
    }

    fn find(&self, names: &V) -> Option<usize> {
        self.facts
            .iter()
            .rposition(|f| matches_path(names, text(&f["path"])))
    }

    fn around(&self, names: &V, what: &str) -> Result<&V> {
        let platform = &self.own()["platform"];
        for fact in self
            .around
            .iter()
            .rev()
            .filter(|f| f["platform"] == *platform)
        {
            let path = text(&fact["path"]);
            let on = text(&fact["on"]);
            let name = if on.is_empty() {
                path.to_owned()
            } else {
                format!("{path}@{on}")
            };
            if matches_path(names, &name) {
                return Ok(bare(&fact["value"]));
            }
        }
        let first = if names.is_array() { &names[0] } else { names };
        Err(format!(
            "It depends on {what}, and the facts around the element do not include {}",
            text(first)
        ))
    }

    fn like(&self, path: &str, mut value: V, more: V) -> V {
        let mut fact = self.facts[self.ids[0]].clone();
        if let Some(obj) = fact.as_object_mut() {
            obj.remove("unit");
            obj.remove("value");
            if let V::Object(extra) = more {
                obj.extend(extra)
            }
        }
        fact["path"] = json!(path);
        if path != "model" {
            round_value(&mut value);
            fact["value"] = value;
        }
        fact
    }

    fn give(&self, value: V, extra: V) -> V {
        self.like(text(&self.rule["gives"]), value, extra)
    }

    fn model(&self, property: &str, value: V, on: &V) -> V {
        let mut extra = json!({"model":{"property":property,"value":value}});
        if !on.is_null() {
            extra["on"] = on.clone();
        }
        self.like("model", V::Null, extra)
    }
}

impl Change {
    fn drop_at(&mut self, s: &Scope, i: usize) {
        let mut next = s.facts[i].clone();
        next["dropped"] = json!(true);
        self.changes.insert(i, next);
    }
}

type Operation = fn(&Scope, &mut Change) -> Result<()>;

const RULES: &[(&str, Operation)] = &[
    ("buttonText", buttons::text_color),
    ("barRoom", buttons::room),
    ("heightShadow", buttons::shadow),
    ("menuAligned", buttons::menu),
    ("chipCheck", buttons::chip),
    ("lineColor", buttons::line),
    ("raisedSurface", buttons::surface),
    ("raisedBar", buttons::bar),
    ("freeChild", buttons::free),
    ("tooltipPlace", defaults::tooltip),
    ("magnifierPlace", defaults::magnifier),
    ("middleAt", defaults::middle),
    ("denser", defaults::density),
    ("filterLayer", defaults::filter),
    ("borderLayer", defaults::border),
    ("leftCursor", defaults::cursor),
    ("selectionControls", editing::controls),
    ("cursorNotifier", editing::notifier),
    ("wheelLens", wheel::lens),
    ("wheelBounds", wheel::bounds),
    ("scrollbarOrientation", wheel::orientation),
    ("iconColors", defaults::icon),
    ("cellOrder", defaults::cell),
    ("displayCorners", defaults::corners),
    ("strutFont", defaults::font),
    ("limitWhenOpen", placement::constrained),
    ("sizeWhenOpen", placement::constrained),
    ("ownRoom", placement::room),
    ("edgesInside", placement::edges),
    ("treeStep", placement::tree_step),
    ("movedEdge", placement::moved),
    ("shareOfChild", placement::share),
    ("placeInParent", placement::offset),
    ("middleOfBar", placement::middle),
    ("behindBar", placement::behind),
    ("tabMark", placement::mark),
    ("actionLine", placement::action_line),
    ("flutterOpenType", text_style::settings),
    ("flutterTextStyle", text_style::settings),
    ("typography", typography::styles),
];

pub fn names() -> (Vec<&'static str>, &'static [&'static str]) {
    (
        RULES.iter().map(|(name, _)| *name).collect(),
        controls::ACTIONS,
    )
}

pub fn resolve(s: &Scope) -> Result<Change> {
    let mut change = Change::default();
    if s.ids.is_empty()
        || s.ids
            .iter()
            .any(|&i| !s.facts.get(i).is_some_and(V::is_object))
    {
        return Err("Missing widget fact".into());
    }
    let (_, op) = RULES
        .iter()
        .find(|(k, _)| s.rule["by"] == *k)
        .ok_or("Unknown widget rule")?;
    op(s, &mut change)?;
    Ok(change)
}
