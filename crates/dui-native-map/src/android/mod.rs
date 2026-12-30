//! Android and Compose values for the proof tools. Values keep their original
//! field order. A recognized value can leave a property alone (Skip), which
//! is distinct from a failed conversion (Unknown).
use crate::{
    FactValue as F,
    foundation::{
        color::{hex, rgba_bytes},
        number::{js_text, six_decimals as round},
    },
};
use serde::{Deserialize, Serialize};

mod brush;
mod corners;
mod drawable;
mod effects;
mod layers;
mod layout;
pub(crate) mod members;
mod open;
pub mod selection;
mod sizing;
#[cfg(test)]
mod tests;
mod tonal;
pub(crate) use tonal::scheme as tonal_scheme;
mod typed;
mod typography;
pub use sizing::resource_dimension;
pub use typed::AREA;

macro_rules! kinds {
    ($($name:ident),+ $(,)?)=>{
        #[derive(Clone,Copy,Deserialize,Serialize,PartialEq,Eq)]
        #[serde(rename_all="camelCase")]
        pub enum Kind {$($name),+}
        const KINDS:&[Kind]=&[$(Kind::$name),+];
    }
}
kinds! {
    ComposeCorner,ComposeCornerStyle,ComposeClip,ComposeOutline,ComposeBrush,ComposeBrushColor,
    ComposeBoxShadow,ComposeBlur,ComposeCells,ComposeTracks,ComposeAlign,ComposeArrange,ComposeLayer,
    ComposeTextBrush,ComposeDrawStyle,ComposeIndent,ComposeFilter,ComposeTint,AndroidDrawable,
    FontSettings,ComposeFill,ComposeOffset,TextSizes,ShadowAlpha,EdgeLines,ShiftedInk,LayerOffset,
    BlurRamp,BulletShape,BulletSize,BulletIndent,BulletAlpha,StrokePart,ComposeCornerSize,
    ComposeShareBasis,ComposeCornerBasis,ComposePosition,ComposePainter,ComposeInset,ComposeSigma,
    ComposeFamily,ComposeShadowList,ComposeInk,ComposeFraction,ComposeGap,ComposeRatio,
    ComposeLineHeight,ComposeLocale,ComposeSkew,ComposeAxes,ComposeMask,Pixels,Inward,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Names,
    ViewNames,
    View(selection::View),
    Select(selection::Action),
    Value(Kind),
    TextSizing,
    ResourceDimension,
    Gap,
    Group,
    DrawableFields,
    DrawableXml,
    Surface,
    Lightness,
    Scheme,
}

#[derive(Serialize)]
#[serde(tag = "tag", content = "output", rename_all = "camelCase")]
enum Reply<T> {
    Unknown,
    Skip,
    Value(T),
}

impl Action {
    pub fn reply(self, input: &F) -> serde_json::Result<Vec<u8>> {
        let v = input.at("value");
        let result = match self {
            Self::ViewNames => return serde_json::to_vec(selection::VIEWS),
            Self::View(kind) => selection::view(kind, input),
            Self::Select(action) => action.read(input),
            Self::Names => return serde_json::to_vec(&KINDS),
            Self::TextSizing => return serde_json::to_vec(&sizing::plan(input)),
            Self::ResourceDimension => input.text().and_then(sizing::resource_dimension),
            Self::Gap => corners::gap(v, input.at("size")).map(text),
            Self::DrawableFields => drawable::fields::writes(input),
            Self::DrawableXml => drawable::fields::xml(input),
            Self::Group => layers::group(input.at("entries")),
            Self::Surface => tonal::surface(input),
            Self::Lightness => tonal::lightness(input),
            Self::Scheme => tonal::scheme(input),
            // An omitted input is unresolved. An explicit null, on the other
            // hand, can remove a drawable or leave a Compose property alone.
            Self::Value(kind) => kind.value(input),
        };
        serde_json::to_vec(&match result {
            None => Reply::Unknown,
            Some(F::Null) => Reply::Skip,
            Some(v) => Reply::Value(v),
        })
    }
}

// Choose the Android converter from the selected registry declaration.
// Sibling requests return to the caller before any property is emitted.
pub(crate) fn declaration(kind: &str, input: &F) -> Option<F> {
    let name = serde_json::Value::String(kind.into());
    if let Ok(value) = serde_json::from_value::<Kind>(name.clone()) {
        return value.value(input);
    }
    selection::view(serde_json::from_value(name).ok()?, input)
}

pub(crate) fn foreground(input: &F) -> Option<F> {
    if input.has("unit") {
        return None;
    }
    if let Some(solid) = crate::drawing::foreground::solid(&input.at("value").to_json()) {
        serde_json::from_value(solid).ok()
    } else {
        Kind::ComposeBrush.value(input)
    }
}

impl Kind {
    fn value(self, input: &F) -> Option<F> {
        if !input.has("value") && self != Self::ComposeShareBasis {
            return None;
        }
        let v = input.at("value");
        if self == Self::ComposePainter
            && let Some(layer) = crate::drawing::compose_mesh(v.at("painter").at("value"))
        {
            let layer = serde_json::from_slice(&serde_json::to_vec(&layer).ok()?).ok()?;
            return Some(F::object([
                ("kind", text("fillLayers")),
                ("layers", F::List(vec![layer])),
            ]));
        }
        let unit = input.field("unit").map(|u| u.text().unwrap_or_default());
        self.read(v, unit, input.at("options"), input.at("extra"))
    }

    fn read(self, v: &F, u: Option<&str>, o: &F, extra: &F) -> Option<F> {
        use Kind::*;
        match self {
            ComposeCorner | ComposeCornerStyle | ComposeClip | ComposeOutline
            | ComposeCornerBasis => corners::shape(self, bare(v, u)?, o),
            ComposeCornerSize => corners::size(v, u?),
            ComposeShareBasis => {
                if u == Some("percent") && v.number().is_some_and(|x| x > 0. && x <= 50.) {
                    Some(keyword("short-side"))
                } else {
                    skip()
                }
            }
            ComposeBrush | ComposeBrushColor | ComposeTextBrush | ComposeFill => {
                brush::read(self, bare(v, u)?, o)
            }
            AndroidDrawable => drawable::read(bare(v, u)?, o, extra),
            ComposeBoxShadow => effects::shadow(v, o, None).map(keyword),
            ComposeShadowList => effects::shadows(bare(v, u)?, o),
            ComposeBlur | ComposeSigma => effects::blur(v, u, self == ComposeSigma),
            ComposeFilter | ComposeTint => effects::filter(bare(v, u)?, o, self == ComposeTint),
            ComposeInk => {
                if *v == F::Null {
                    skip()
                } else {
                    let c = color(bare(v, u)?)?;
                    Some(if yes(o, "mode") {
                        keyword("source-in")
                    } else {
                        c
                    })
                }
            }
            ComposeCells => layout::cells(bare(v, u)?),
            ComposeTracks => layout::tracks(v, u),
            ComposeAlign | ComposeArrange => layout::align(bare(v, u)?, o, self == ComposeArrange),
            ComposePosition => layout::position(bare(v, u)?, o),
            ComposePainter => layout::painter(v, o),
            ComposeInset => layout::inset(v, o),
            ComposeFraction => layout::fraction(bare(v, u)?, o),
            ComposeGap => layout::gap(v, u, o),
            ComposeLayer => layers::layer(v),
            ComposeOffset => layers::offset(v, o),
            ComposeDrawStyle => typography::stroke(bare(v, u)?, o),
            ComposeIndent => typography::indent(v, o),
            ComposeFamily => typography::family(bare(v, u)?.text()?),
            FontSettings => typography::settings(bare(v, u)?.text()?, yes(o, "axes")),
            ComposeAxes => typography::axes(bare(v, u)?),
            ComposeRatio => typography::ratio(bare(v, u)?),
            ComposeLineHeight => Some(length(nonnegative(v)?, allowed(u?, &["sp", "em"])?)),
            ComposeLocale => typography::locale(bare(v, u)?),
            ComposeSkew => Some(number(
                bare(v, u)?.number()?
                    * if o.string("direction") == Some("rtl") {
                        -1.
                    } else {
                        1.
                    },
            )),
            ComposeMask => typography::mask(bare(v, u)?),
            TextSizes => open::sizes(bare(v, u)?),
            ShadowAlpha => open::alpha(bare(v, u)?, o, extra),
            EdgeLines => open::edges(bare(v, u)?, o),
            ShiftedInk => open::shifted(bare(v, u)?, extra),
            LayerOffset => open::offset(v, u),
            BlurRamp => open::ramp(v, u, o),
            BulletShape => open::bullet(v),
            BulletSize => open::size(v),
            BulletIndent => open::indent(v),
            BulletAlpha => open::opacity(bare(v, u)?),
            StrokePart => open::stroke(bare(v, u)?, o),
            Pixels => Some(length(bare(v, u)?.number()?, "px")),
            Inward => Some(length(-nonnegative(v)?, allowed(u?, UNITS)?)),
        }
    }
}

const UNITS: &[&str] = &["dp", "px", "sp"];
const SCREEN: &[&str] = &["dp", "px"];
const CLEAR: &str = "#00000000";
const CORNERS: [&str; 4] = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
fn skip() -> Option<F> {
    Some(F::Null)
}
fn bare<'a>(v: &'a F, u: Option<&str>) -> Option<&'a F> {
    u.is_none().then_some(v)
}
fn text(s: impl Into<String>) -> F {
    F::Text(s.into())
}
fn n(x: f64) -> F {
    F::numeric(x)
}
fn obj<const N: usize>(values: [(&str, F); N]) -> F {
    F::object(values)
}
fn one(v: F) -> F {
    F::List(vec![v])
}
fn list(v: &F) -> &[F] {
    if let F::List(a) = v {
        a
    } else {
        std::slice::from_ref(v)
    }
}
fn yes(v: &F, key: &str) -> bool {
    v.at(key) == &F::Bool(true)
}
fn inner(v: &F) -> &F {
    v.field("value").unwrap_or(v)
}
fn only(v: &F, keys: &[&str]) -> Option<()> {
    (v.is_object() && v.pairs().iter().all(|(k, _)| keys.contains(&k.as_str()))).then_some(())
}
fn allowed<'a>(word: &'a str, keys: &[&str]) -> Option<&'a str> {
    keys.contains(&word).then_some(word)
}
fn nonnegative(v: &F) -> Option<f64> {
    v.number().filter(|x| *x >= 0.)
}
fn scalar(v: &F, key: &str, usual: f64) -> Option<f64> {
    v.field(key).map_or(Some(usual), F::number)
}
fn word<'a>(v: &'a F, key: &str, usual: &'a str) -> Option<&'a str> {
    v.field(key).map_or(Some(usual), F::text)
}
fn byte_color(v: &F) -> Option<[u8; 4]> {
    rgba_bytes(v.items(), F::number)
}
fn ink(v: &F) -> Option<F> {
    Some(text(hex(byte_color(v)?)))
}
fn typed(kind: &str, value: F) -> F {
    obj([("kind", text(kind)), ("value", value)])
}
fn color(v: &F) -> Option<F> {
    Some(typed("color", ink(v)?))
}
fn number(value: f64) -> F {
    typed("number", n(value))
}
fn keyword(s: impl Into<String>) -> F {
    typed("keyword", text(s))
}
fn size(value: f64, unit: &str) -> F {
    obj([("value", n(value)), ("unit", text(unit))])
}
fn length(value: f64, unit: &str) -> F {
    obj([
        ("kind", text("length")),
        ("value", n(value)),
        ("unit", text(unit)),
    ])
}
fn dim<'a>(v: &'a F, units: &[&str]) -> Option<(f64, &'a str)> {
    only(v, &["value", "unit"])?;
    Some((
        nonnegative(v.at("value"))?,
        allowed(v.string("unit")?, units)?,
    ))
}
fn length_of(v: &F, units: &[&str]) -> Option<F> {
    let (x, u) = dim(v, units)?;
    Some(length(x, u))
}
fn both(v: F) -> F {
    obj([("x", v.clone()), ("y", v)])
}
fn point(x: F, y: F) -> F {
    obj([("x", x), ("y", y)])
}
fn layers(items: Vec<F>) -> F {
    obj([("kind", text("fillLayers")), ("layers", F::List(items))])
}
fn operations(kind: &str, ops: Vec<F>) -> F {
    obj([("kind", text(kind)), ("operations", F::List(ops))])
}
fn alignment(x: f64) -> F {
    obj([("alignment", n(x))])
}
fn clipped(shape: F, border: bool) -> F {
    let mut clip = obj([]);
    if border {
        clip.put("referenceBox", text("borderBox"))
    }
    clip.put("shape", shape);
    obj([("kind", text("clipShape")), ("clips", one(clip))])
}
