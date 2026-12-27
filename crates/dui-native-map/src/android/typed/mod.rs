//! Typed entry points for resolved Android and Compose inputs. The element
//! reader supplies the same observations as the declaration bridge. Missing
//! sibling observations must never stand in for a known absent sibling.
use super::{F, declaration, foreground, obj, text};
use crate::{
    FactUnit,
    foundation::{
        reason::Reason,
        register::{Area, Converted, KindContext, ValueKind},
    },
    inputs::declarations::Action,
};
mod groups;
#[cfg(test)]
mod tests;

fn unit(unit: &FactUnit) -> Option<F> {
    match unit {
        FactUnit::None => None,
        FactUnit::Known(unit) => serde_json::to_value(unit).ok()?.as_str().map(text),
        FactUnit::Unknown(unit) => Some(text(unit)),
    }
}

fn read(kind: &str, value: Option<&F>, ctx: &KindContext<'_>) -> Option<F> {
    let mut request = obj([]);
    request.assign("value", value);
    request.assign("unit", unit(ctx.unit).as_ref());
    match kind {
        "composeForeground" => return foreground(&request),
        "composeShadow" | "dashes" | "scale" => {
            request.put("kind", text(kind));
            return Action::Value.read(&request);
        }
        "showDividers" => request.assign("key", value),
        _ => {}
    }
    let rule = ctx.rule;
    let mut options = F::Record(rule.rest.clone().into_iter().collect());
    if let Some(part) = &rule.part {
        options.put("part", text(part));
    }
    for name in ["seen", "extra"] {
        request.assign(name, options.field(name));
        options.assign(name, None);
    }
    request.put("options", options);
    declaration(kind, &request)
}

fn convert(kind: &str, value: Option<&F>, ctx: &KindContext<'_>) -> Converted {
    let unknown = Converted::Unconverted(Reason::UnresolvedValue);
    let Some(result) = read(kind, value, ctx) else {
        return unknown;
    };
    if result == F::Null {
        return Converted::Nothing;
    }
    if let Some(sibling) = result.string("ask") {
        return Converted::Unconverted(Reason::NotConvertedHere(format!("{kind} needs {sibling}")));
    }
    serde_json::from_value(result.to_json()).map_or(unknown, Converted::Value)
}

macro_rules! values {
    ($($name:literal,)*) => {
        &[$(ValueKind { name: $name, convert: |value, context| convert($name, value, context) },)*]
    };
}

pub static AREA: Area = Area {
    selectors: &[],
    name: "android",
    controls: &[],
    groups: groups::GROUPS,
    kinds: values! {
        "androidDrawable",
        "anyFlag",
        "backgroundTint",
        "baselineAligned",
        "blurRamp",
        "bulletAlpha",
        "bulletIndent",
        "bulletShape",
        "bulletSize",
        "composeAlign",
        "composeArrange",
        "composeAxes",
        "composeBlur",
        "composeBoxShadow",
        "composeBrushColor",
        "composeCells",
        "composeClip",
        "composeCorner",
        "composeCornerBasis",
        "composeCornerSize",
        "composeCornerStyle",
        "composeDrawStyle",
        "composeFamily",
        "composeFill",
        "composeFilter",
        "composeForeground",
        "composeFraction",
        "composeGap",
        "composeIndent",
        "composeInk",
        "composeInset",
        "composeLayer",
        "composeLineHeight",
        "composeLocale",
        "composeMask",
        "composeOffset",
        "composeOutline",
        "composePainter",
        "composePosition",
        "composeRatio",
        "composeShadow",
        "composeShadowList",
        "composeShareBasis",
        "composeSigma",
        "composeSkew",
        "composeTextBrush",
        "composeTint",
        "composeTracks",
        "contentTracks",
        "dashes",
        "divider",
        "dividerPadding",
        "edgeLines",
        "ems",
        "fillViewport",
        "fontSettings",
        "gridViewTracks",
        "gridViewWidth",
        "inputType",
        "inward",
        "layerOffset",
        "layoutGravity",
        "orientation",
        "ownedSize",
        "parentEdge",
        "pixels",
        "raisedBy",
        "scale",
        "shadowAlpha",
        "shiftedInk",
        "showDividers",
        "singleLine",
        "spanFrom",
        "strokePart",
        "textSizes",
        "viewGravity",
    },
};
