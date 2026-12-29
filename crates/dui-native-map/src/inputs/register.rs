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

pub(super) fn unit(unit: &FactUnit) -> Option<F> {
    match unit {
        FactUnit::None => None,
        FactUnit::Known(u) => serde_json::to_value(u)
            .ok()?
            .as_str()
            .map(|s| F::Text(s.to_owned())),
        FactUnit::Unknown(name) => Some(F::Text(name.clone())),
    }
}

pub(super) fn options(rule: &Rule) -> F {
    let mut opts = F::Record(rule.rest.clone().into_iter().collect());
    opts.assign("values", rule.values.as_ref());
    if let Some(key) = &rule.part {
        opts.put("part", F::Text(key.clone()))
    }
    if let Some(n) = rule.plus {
        opts.put("plus", F::numeric(n))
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
        "popoverRoom" if v == Some(&F::Bool(false)) => Some("popover arrow height"),
        "autoresizing" => Some("original frame"),
        "shapePath" | "outlineBox" | "outlineClip" => Some("resolved shape constructors"),
        "maskedRadius" => Some("corner radius"),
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
    // The typed projection below omits source locations. Member groups need a
    // single declaration unless the host has already joined the XML spans.
    if crate::android::members::handles(kind) || super::sdk::apple_members::handles(kind) {
        let first = group.first()?;
        for entry in group {
            let rule = super::declarations::defining_rule(&entry.fact.input())?;
            if entry.fact.from != first.fact.from
                || rule.kind.as_deref() != Some(kind)
                || rule.input != entry.rule.input
                || rule.kind != entry.rule.kind
                || rule.part != entry.rule.part
                || rule.property != entry.rule.property
            {
                return None;
            }
        }
    }
    let entries = group
        .iter()
        .map(|entry| {
            let mut fact = F::object([]);
            fact.put("platform", F::Text(entry.fact.platform.clone()));
            fact.put("path", F::Text(entry.fact.path.clone()));
            if let Some(problem) = &entry.fact.problem {
                fact.put("problem", F::Text(problem.clone()));
            }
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
    selectors: &[],
    name: "inputs",
    controls: &[],
    kinds: values! {
        "outlineBox",
        "outlineClip",
        "shapePath",
        "autoresizing",
        "layerConstraints",
        "markPositions",
        "fontLeading",
        "hundredths",
        "multiplyFilter",
        "luminanceFilter",
        "matrixFields",
        "layerPerspective",
        "styleShadow",
        "depthTurn",
        "gridColor",
        "byteMatrix",
        "backdropBlur",
        "mergedOutline",
        "listMarker",
        "surfaceLights",
        "surfaceReflection",
        "surfaceRelief",
        "lightBlend",

        "contextFilter",
        "filterAmount",
        "filterHue",
        "filterBlur",
        "filterAdd",
        "filterShadow",
        "matrixTransform",
        "turn",
        "frameOriginY",
        "share",
        "negativeDp",
        "exponent",
        "scriptSteps",
        "strokePercent",
        "strokeOnly",
        "underlineLine",
        "underlineStyle",
        "gradientFill",
        "gridItems",
        "gridItemGap",
        "shapeRadius",
        "shapeCorner",
        "concentricMinimum",
        "shapeOverflow",
        "shapeClip",
        "shapeSquare",
        "maskedRadius",
        "safeAreaIgnore",
        "safeAreaRegions",
        "extendedEdges",
        "appleLineHeight",
        "lineHeightFactor",

        "reservedMargin",
        "popoverRoom",
        "quarterTurns",
        "offsetPart",
        "strokeAlign",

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
        "androidGradientStops" => "The gradient needs two resolved endpoint colors and a supported geometry",
        "composeBias" => "Alignment needs the owning call, its complete bias and any required layout direction",
        "composeDpSize" => "A size modifier needs both dimensions of its DpSize in dp",
        "composeShapeResult" => "The shape needs its resolved outline and an unconditional shape consumer",
        "composeTextIndents" => "The two paragraph indents need compatible text units",
        "composeTrimEdges" => "Both line height trim flags must be known",
        "composeShadowFields" => "The text shadow needs a resolved color, pixel offset and pixel blur radius",

        "appleTransform3D" => "A layer transform needs all sixteen coefficients from one declaration",
        "appleProjection" => "A projection needs all nine coefficients from one declaration",
        "appleColorMatrix" => "A color matrix needs all twenty coefficients from one declaration",
        "appleTextShadow" => "A text shadow needs its offset, blur radius and resolved color together",

        "layerEdges" => "The edges that a layer smooths are a list of its four, for a layer that may smooth them",
        "monochrome" => "A monochrome effect needs an opaque color, its amount and its bias",
        "threshold" => "An alpha threshold needs its color and its amount",
        "invisibleMarks" => "The marks of invisible characters are switched on or off",
        "indicatorInsets" => "The insets of the two scroll indicators need equal shared edges and the text direction",
        "viewConstraints" => "The other view of a constraint, its attribute or the insets of its guide are not known",

        "layerShadow" => "Layer shadow properties are invalid, or the direction of the y axis is not known",
        "layerFrame" => "A view position needs its size, and the direction of the superview's y axis",
        "paragraphIndent" => "A paragraph indent is invalid or needs the width of the text container",
        "layerGradient" => "The layer gradient is incomplete, slanted or not opaque",

        "scrollbarMargins" => "The margins of a scrollbar need its orientation and, for left or right, the text direction",
        "boxOffset" => "The offset of a popup needs both lengths, and the text direction for a horizontal one",
        "followerLink" => "The link of a follower needs known alignments and offsets",
        "menuPoint" => "The place of a menu needs its alignment, its offset and the text direction",
        "badgePoint" => "The place of a badge needs its alignment, its offset and the text direction",
        "tooltipGap" => "The offset of a tooltip is not a length",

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
