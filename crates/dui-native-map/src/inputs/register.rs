use super::{ElementInputs, F, groups, shapes};
use crate::{
    FactUnit,
    foundation::{
        reason::Reason,
        register::{Area, Converted, GroupEntry, GroupKind, KindContext, ValueKind, Write},
        rules::Rule,
    },
};
use serde_json::Value as V;

fn unit(unit: &FactUnit) -> Option<F> {
    match unit {
        FactUnit::None => None,
        FactUnit::Known(u) => serde_json::to_value(u)
            .ok()?
            .as_str()
            .map(|s| F::Text(s.to_owned())),
        FactUnit::Unknown(name) => Some(F::Text(name.clone())),
    }
}

fn options(rule: &Rule) -> F {
    let mut opts = F::Record(rule.rest.clone().into_iter().collect());
    opts.assign("values", rule.values.as_ref());
    if let Some(key) = &rule.part {
        opts.put("part", F::Text(key.clone()))
    }
    if let Some(n) = rule.factor {
        opts.put("factor", F::numeric(n))
    }
    if let Some(b) = rule.signed {
        opts.put("signed", F::Bool(b))
    }
    opts
}

fn convert(kind: &str, v: Option<&F>, ctx: &KindContext<'_>) -> Converted {
    let opts = options(ctx.rule);
    let missing = match kind {
        "castDepth" => Some("translation"),
        "circle" => Some("width and height"),
        "families" if opts.has("first") => Some("first family"),
        "surfaceTint" => Some("surface color and elevation"),
        _ => None,
    };
    if let Some(input) = missing {
        return Converted::Unconverted(Reason::NotConvertedHere(format!(
            "{kind} needs the element's {input}"
        )));
    }
    let u = unit(ctx.unit).map_or(V::Null, |u| u.to_json());
    shapes::read(
        kind,
        v.unwrap_or(&F::Null),
        &u,
        &opts,
        &ElementInputs::default(),
    )
    .and_then(|v| serde_json::from_value(v).ok())
    .map_or(
        Converted::Unconverted(Reason::UnresolvedValue),
        Converted::Value,
    )
}

fn combine(kind: &str, group: &[GroupEntry<'_>]) -> Option<Vec<Write>> {
    let entries = group
        .iter()
        .map(|entry| {
            let mut fact = F::object([]);
            fact.assign("value", entry.fact.value.as_ref());
            fact.assign("unit", unit(&entry.fact.unit).as_ref());
            F::object([("fact", fact), ("rule", options(entry.rule))])
        })
        .collect::<Vec<_>>();
    groups::combine(kind, &entries, &ElementInputs::default())?
        .into_iter()
        .map(|mut item| {
            Some(Write {
                property: serde_json::from_value(item["property"].take()).ok()?,
                value: serde_json::from_value(item["value"].take()).ok()?,
            })
        })
        .collect()
}

macro_rules! values {
    ($($name:literal,)*)=>{&[$(ValueKind{name:$name,convert:|v,c|convert($name,v,c)},)*]};
}

macro_rules! sets {
    ($($name:literal => $reason:literal,)*)=>{&[$(GroupKind{name:$name,unresolved:$reason,combine:|e,_|combine($name,e)},)*]};
}

pub static AREA: Area = Area {
    name: "inputs",
    controls: &[],
    kinds: values! {
        "boxShadows",
        "transforms",
        "filters",
        "flutterFilter",
        "fontFeatures",
        "fontAxes",
        "fontAxis",
        "scaledPx",
        "families",
        "equalTracks",
        "tracks",
        "track",
        "fills",
        "fill",
        "lengthOrNumber",
        "objectTransforms",
        "clipRect",
        "lineOrSpan",
        "flexShare",
        "castDepth",
        "strokeOffset",
        "edgeLine",
        "circle",
        "matrix",
        "translateFraction",
        "combination",
        "maskGlyph",
        "surfaceTint",
    },
    groups: sets! {
        "nineSlice" => "A border image is invalid or names an image that needs resolution",
        "iconEffect" => "An icon effect is invalid, or several shadows overlap",
        "facadeTransform" => "The transform properties are invalid or compose in an undocumented order",
        "fontFeatureSet" => "A font feature is unknown or invalid",
        "decorationSet" => "A text decoration is invalid, or two lines differ in a value the model holds once",
        "fillLayerSet" => "A background layer list is invalid or names an image that needs resolution",
        "viewShadow" => "A view shadow is invalid, or its background is not known to be opaque",
        "tabStopSet" => "A tab stop is invalid, two share a place, or its side needs the text direction",
    },
};
