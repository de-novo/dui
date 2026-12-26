//! Relative corner sizes are fitted on each vertical side before mirroring.
use super::*;
use crate::drawing::polygon;

fn class(v: &F) -> Option<(bool, bool)> {
    match v.string("shape")? {
        "RoundedCornerShape" => Some((false, true)),
        "AbsoluteRoundedCornerShape" => Some((false, false)),
        "CutCornerShape" => Some((true, true)),
        "AbsoluteCutCornerShape" => Some((true, false)),
        _ => None,
    }
}

pub(super) fn gap(v: &F, box_size: &F) -> Option<&'static str> {
    if !v.is_object() {
        return None;
    }
    if (v.has("transformed") || v.string("shape") == Some("PolygonShape"))
        && polygon::needs_size(&v.to_json(), &box_size.to_json())
    {
        return Some("A polygon in the smaller side of its box needs the laid-out size of the box");
    }
    let corners = v.at("corners");
    if let Some((cut, _)) = class(v)
        && (corners.is_object() || matches!(corners, F::List(_)))
    {
        let mut sizes = corners
            .pairs()
            .iter()
            .map(|(_, v)| v)
            .chain(corners.items());
        let share = |v: &F| {
            if v.string("unit") == Some("percent") {
                v.at("value").number().unwrap_or(0.)
            } else {
                0.
            }
        };
        let partial =
            sizes.clone().any(|v| share(v) > 0.) && (cut || !sizes.all(|v| share(v) >= 50.));
        return partial.then_some(
            "Not converted: a clip shape in the model has no corner size as a share of its smaller side",
        );
    }
    v.pairs().iter().find_map(|(_, item)| gap(item, box_size))
}

pub(super) fn size(v: &F, unit: &str) -> Option<F> {
    let value = nonnegative(v)?;
    if unit == "percent" && value == 0. {
        return Some(length(0., "dp"));
    }
    (SCREEN.contains(&unit) || unit == "percent" && value <= 50.).then(|| length(value, unit))
}

fn fitted<'a>(v: &'a F, names: &[&str; 4]) -> Option<[(f64, &'a str); 4]> {
    let mut sizes = [(50., "percent"); 4];
    if v.number() == Some(50.) {
        return Some(sizes);
    }
    only(v, names)?;
    for (i, k) in names.iter().enumerate() {
        sizes[i] = dim(v.at(k), &["dp", "px", "percent"])?
    }
    for [a, b] in [[0, 3], [1, 2]] {
        let shares = [a, b].map(|i| {
            if sizes[i].1 == "percent" {
                sizes[i].0
            } else {
                0.
            }
        });
        let sum = shares[0] + shares[1];
        if sum > 100. {
            for (i, share) in [a, b].into_iter().zip(shares) {
                sizes[i] = (round(share * 100. / sum), "percent")
            }
        } else if [a, b]
            .into_iter()
            .zip(shares.into_iter().rev())
            .any(|(i, other)| other > 50. && sizes[i].1 != "percent" && sizes[i].0 > 0.)
        {
            return None;
        }
    }
    Some(sizes)
}

fn corners(v: &F, direction: Option<&str>) -> Option<(bool, bool, F)> {
    if v.text() == Some("RectangleShape") {
        return Some((false, false, F::Null));
    }
    let (cut, relative, sizes) = if v.text() == Some("CircleShape") {
        (false, true, [(50., "percent"); 4])
    } else {
        only(v, &["shape", "corners"])?;
        let (cut, relative) = class(v)?;
        let names = if relative {
            ["topStart", "topEnd", "bottomEnd", "bottomStart"]
        } else {
            CORNERS
        };
        (cut, relative, fitted(v.at("corners"), &names)?)
    };
    let full = sizes.iter().all(|(n, u)| *n >= 50. && *u == "percent");
    let mut out = obj([]);
    let mut share = false;
    for (i, key) in CORNERS.iter().enumerate() {
        let (mut x, mut u) = sizes[i];
        if relative {
            let other = sizes[i ^ 1];
            if direction == Some("rtl") {
                (x, u) = other
            } else if direction != Some("ltr") && other != (x, u) {
                return None;
            }
        }
        if u == "percent" {
            if x == 0. {
                u = "dp"
            } else if full && !cut {
                x = 9999.;
                u = "dp"
            } else {
                share = true
            }
        }
        out.put(key, super::size(x, u))
    }
    Some((cut, share, out))
}

pub(super) fn shape(kind: Kind, v: &F, o: &F) -> Option<F> {
    let clip = kind == Kind::ComposeClip;
    let outline = kind == Kind::ComposeOutline;
    let mut value = v;
    if !clip {
        if *v == F::Null {
            return skip();
        }
        if v.at("shape").is_object() {
            if v.at("elevation").at("value").number() == Some(0.) {
                return skip();
            }
            value = v.at("shape").at("value")
        }
    }
    let converted;
    if value.has("transformed")
        || matches!(
            value.string("shape"),
            Some("PolygonShape" | "Outline" | "MaterialShapes")
        )
    {
        let json = value.to_json();
        if let Some(p) =
            polygon::points(&json, &o.at("size").to_json(), &o.at("direction").to_json())
        {
            return if clip || outline {
                Some(clipped(serde_json::from_value(p).ok()?, false))
            } else {
                skip()
            };
        }
        if let Some(c) = polygon::corners(&json) {
            converted = serde_json::from_value(c).ok()?;
            value = &converted
        }
    }
    let (cut, share, c) = corners(value, o.string("direction"))?;
    if clip {
        if cut || share {
            return None;
        }
        let zero = super::size(0., "dp");
        let mut inset = obj(["top", "right", "bottom", "left"].map(|k| (k, zero.clone())));
        if c.is_object() {
            inset.put("round", obj(CORNERS.map(|k| (k, both(c.at(k).clone())))))
        }
        return Some(clipped(obj([("inset", inset)]), false));
    }
    if kind == Kind::ComposeCorner {
        return if c.is_object() {
            length_of(c.at(o.string("corner")?), &["dp", "px", "percent"])
        } else {
            Some(length(0., "dp"))
        };
    }
    if kind == Kind::ComposeCornerStyle && cut {
        return Some(number(0.));
    }
    if kind == Kind::ComposeCornerBasis && share {
        return Some(keyword("short-side"));
    }
    skip()
}
