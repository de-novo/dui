//! What the UIKit builders share: labels that UIKit answers for, marks at their places, and glass.
use super::*;

/// A label of a case: its frame, its font and its color.
pub(super) struct Label {
    pub frame: Rect,
    pub own: F,
}
impl Label {
    pub fn of(own: &F) -> Read<Self> {
        Ok(Self {
            frame: own.at("frame").rect()?,
            own: own.clone(),
        })
    }
    pub fn size(&self) -> Read<f64> {
        self.own.at("font").n("pointSize")
    }
    pub fn weight(&self) -> Read<F> {
        builders::weight(self.own.at("font").s("drawn")?)
    }
    pub fn font(&self) -> Read<F> {
        Ok(obj! { fontSize: self.size()?, fontWeight: self.weight()? })
    }
    pub fn color(&self) -> Read<Pair> {
        facts::colors_of(self.own.at("color"))
    }
    /// The font with the color as a token of the look.
    pub fn typed(&self, f: &Facts, token: &str) -> Read<F> {
        Ok(obj! { _: self.font()?, color: self.ink(f, token)? })
    }
    /// The system's token with this color, or one of its own.
    pub fn ink(&self, f: &Facts, token: &str) -> Read<String> {
        self.ink_by(f, token, None)
    }
    /// The same where a style property of the application replaces a color of its own.
    pub fn ink_by(&self, f: &Facts, token: &str, author: Option<&str>) -> Read<String> {
        let color = self.color()?;
        let system = f.system.as_ref().ok_or("no system colors")?;
        let same = |entry: &F| (0..2).all(|i| entry.string(SCHEMES[i]) == Some(&color[i]));
        if let Some((key, _)) = system.tokens.pairs().iter().find(|(_, entry)| same(entry)) {
            return Ok(format!("${key}"));
        }
        self.own_ink(f, token, author)
    }
    pub fn own_ink(&self, f: &Facts, token: &str, author: Option<&str>) -> Read<String> {
        f.add(
            token,
            obj! { _: self.own.at("color"), source: "measured", author: author },
        )?;
        Ok(format!("${token}"))
    }
}
pub(super) fn label(f: &Facts, id: &str, words: &str) -> Read<Label> {
    let found = f
        .parts(id)?
        .at("labels")
        .items()
        .iter()
        .find(|one| one.string("text") == Some(words));
    Label::of(found.ok_or_else(|| format!("{id} has no label {words}"))?)
}

/// A line of text that a slot fills.
pub(super) fn line(slot: &str, style: F) -> F {
    obj! { name: slot, style: obj! { whiteSpace: "nowrap", _: style }, slot: slot }
}
/// The CSS weight of a font weight, where it has one.
pub(super) fn weight_of(probe: &F) -> Option<F> {
    probe
        .string("weight")
        .and_then(|name| builders::weight(name).ok())
}
pub(super) fn unmeasured(what: &str, conditions: &[&str]) -> F {
    let conditions = (!conditions.is_empty()).then(|| conditions.to_vec());
    obj! { if: conditions, what: format!("{what}, which the UIKit host has not measured") }
}
/// A color that a style property of the application replaces.
pub(super) fn chosen(author: &str, color: impl Value) -> F {
    obj! { author: author, else: color }
}

/// The colors of a probe in both schemes.
pub(super) fn pair(f: &Facts, id: &str, name: &str) -> Read<Pair> {
    let color = |scheme| {
        let found = f.seen(id, name, scheme)?.text().map(str::to_owned);
        found.ok_or_else(|| format!("{id} has no {name} in {scheme}"))
    };
    Ok([color("light")?, color("dark")?])
}
/// The same for a probe with a place.
pub(super) fn colors(f: &Facts, id: &str, name: &str) -> Read<Pair> {
    let color = |scheme| Ok::<_, String>(f.probe_in(id, name, scheme)?.s("color")?.to_owned());
    Ok([color("light")?, color("dark")?])
}
fn kept_apart(f: &Facts, token: &str, id: &str, name: &str, field: Option<&str>) -> Read<String> {
    f.shade(
        token,
        id,
        name,
        Shade {
            field,
            apart: true,
            ..Shade::default()
        },
    )
}
pub(super) fn apart(f: &Facts, token: &str, id: &str, name: &str) -> Read<String> {
    kept_apart(f, token, id, name, None)
}
pub(super) fn apart_of(f: &Facts, token: &str, id: &str, name: &str) -> Read<String> {
    kept_apart(f, token, id, name, Some("color"))
}
/// A color that is the tint of the application.
pub(super) fn tinted(f: &Facts, token: &str, id: &str, name: &str) -> Read<String> {
    let color = apart(f, token, id, name)?;
    f.author(token, "accentColor");
    Ok(color)
}
pub(super) fn tinted_of(f: &Facts, token: &str, id: &str, name: &str) -> Read<String> {
    let color = apart_of(f, token, id, name)?;
    f.author(token, "accentColor");
    Ok(color)
}

pub(super) fn opacity(color: &str, seen: &str, window: &str) -> f64 {
    marks::opacity(rgb(color), rgb(seen), rgb(window))
}

/// The light along the edge of glass, and the shadow that glass casts.
pub(super) fn glass_edge(f: &Facts, token: &str, edge: &Pair, fill: &Pair) -> Read<F> {
    let light = [0, 1].map(|i| marks::brightest(rgb(&edge[i]), rgb(&fill[i])));
    f.add_pair(token, &light, "measured")?;
    f.add_pair(
        "glassShadow",
        &["#00000014".into(), "#0000000a".into()],
        "measured",
    )?;
    f.add_pair(
        "glassShadowInactive",
        &["#00000000".into(), "#00000000".into()],
        "measured",
    )?;
    f.has_twin("glassShadow", "glassShadowInactive");
    Ok(
        obj! { _: builders::panels::pad::lighting(token), boxShadow: "0px 8px 32px 0px $glassShadow" },
    )
}
pub(super) const GLASS: &str =
    "The glass material: its blur; one measured fill is drawn, with the light along its edge";

/// A mark at its place in the box at `from`. The same mark can stand in several places.
pub(super) fn placed(f: &Facts, name: &str, m: &F, shape: F, from: Rect) -> Read<F> {
    builders::panels::placed(f, name, m, shape, from.x, from.y)
}
pub(super) fn with_style(part: F, more: F) -> F {
    let style = obj! { _: part.at("style"), _: more };
    obj! { _: part, style: style }
}
/// The same corners of a box: top left, top right, bottom right, bottom left.
pub(super) fn cover() -> F {
    obj! { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }
}
/// What stands at the share of a value.
pub(super) fn share(name: &str) -> F {
    obj! { times: name, percent: 100 }
}
pub(super) fn size_of(rect: Rect) -> F {
    obj! { width: rect.width, height: rect.height }
}
