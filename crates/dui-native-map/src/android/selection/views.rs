//! Request only the siblings an attribute reads. Null is a recognized
//! no-write. An absent result means the attribute cannot be resolved.
use super::{gravity::*, *};
fn length_input(item: &F) -> Option<(f64, &str)> {
    Some((
        nonnegative(item.at("value"))?,
        allowed(item.string("unit")?, UNITS)?,
    ))
}
fn list_owner(owner: &str) -> bool {
    matches!(owner, "ListView" | "ExpandableListView")
}
fn orientation<'a>(owner: &str, siblings: &'a F) -> Option<&'a str> {
    linear(owner, siblings.at("orientation").field("value"))
}
fn needs(kind: View, input: &F, o: &F, owner: &str, seen: &F) -> Option<F> {
    use View::*;
    let v = input.at("value");
    let bare = !input.has("unit");
    let keys: &[&str] = match kind {
        ViewGravity if bare && v.text().is_some() && !is_text(owner) => &["orientation"],
        BaselineAligned
            if bare && v == &F::Bool(true) && orientation(owner, seen) == Some("horizontal") =>
        {
            &["orientation", "gravity"]
        }
        BaselineAligned => &["orientation"],
        Divider if present(o, "along").is_none() && !list_owner(owner) => &["orientation"],
        ShowDividers | DividerPadding if !list_owner(owner) => &["orientation"],
        BackgroundTint => &["backgroundTintMode", "background"],
        RaisedBy => &["elevation"],
        ParentEdge if bare && v == &F::Bool(true) => &["other"],
        SpanFrom => &["start"],
        GridViewTracks => &["stretchMode", "columnWidth"],
        GridViewWidth if length_input(input).is_some() && seen.at("numColumns").is_object() => {
            &["numColumns", "stretchMode", "columnWidth"]
        }
        GridViewWidth if length_input(input).is_some() => &["numColumns"],
        ViewGravity | LayoutGravity | Orientation | Divider | ShowDividers | DividerPadding
        | SingleLine | Ems | InputType | AnyFlag | OwnedSize | ParentEdge | FillViewport
        | GridViewWidth | ContentTracks => &[],
    };
    let key = *keys.iter().find(|k| !seen.has(k))?;
    Some(obj([("ask", text(key))]))
}
fn plain_color(v: &F) -> Option<&F> {
    if byte_color(v).is_some() {
        Some(v)
    } else if v.string("drawable") == Some("color") {
        v.field("color")
    } else {
        v.field("solid")
    }
}
fn divider(kind: View, input: &F, o: &F, owner: &str, seen: &F) -> Option<F> {
    let v = input.at("value");
    let along = if kind == View::Divider {
        present(o, "along")
    } else {
        None
    };
    let main = if let Some(x) = along {
        x.text().filter(|s| !s.is_empty())?
    } else if list_owner(owner) {
        "vertical"
    } else {
        orientation(owner, seen)?
    };
    if kind == View::DividerPadding {
        let (len, unit) = length_input(input)?;
        return Some(if Some(main) == o.string("axis") {
            length(len, unit)
        } else {
            F::Null
        });
    }
    if input.has("unit") {
        return None;
    }
    if Some(main) != o.string("axis") {
        return Some(F::Null);
    }
    if kind == View::ShowDividers {
        return match input.string("key")? {
            "middle" => Some(keyword("solid")),
            "none" => Some(keyword("none")),
            _ => None,
        };
    }
    let aspect = o.string("aspect");
    if input.field("value") == Some(&F::Null) {
        return Some(if aspect == Some("thickness") {
            length(0., "dp")
        } else {
            F::Null
        });
    }
    let ink = color(plain_color(v)?)?;
    if byte_color(v).is_none() {
        only(v, &["drawable", "color", "shape", "solid", "size"])?;
    }
    match aspect {
        Some("style") => return Some(keyword("solid")),
        Some("color") => return Some(ink),
        _ => {}
    }
    if let Some(size) = v.at("size").field(if main == "vertical" {
        "height"
    } else {
        "width"
    }) {
        if size == &F::Null {
            return Some(error("Cannot read properties of null (reading 'value')"));
        }
        let (len, u) = length_input(size)?;
        return Some(length(len, u));
    }
    if along.is_some() {
        Some(length(1., "px"))
    } else {
        list_owner(owner).then_some(F::Null)
    }
}
fn tint(v: &F, seen: &F) -> Option<F> {
    if present(seen.at("backgroundTintMode"), "value").is_some_and(|x| x.text() != Some("src_in")) {
        return None;
    }
    let drawable = seen.at("background").at("value");
    if ["gradient", "stroke"]
        .iter()
        .any(|key| truthy(drawable.at(key)))
    {
        return None;
    }
    let under = byte_color(plain_color(drawable)?)?;
    let mut bytes = byte_color(v)?;
    bytes[3] = u8::try_from((u16::from(bytes[3]) * u16::from(under[3]) + 127) / 255).ok()?;
    Some(typed("color", text(hex(bytes))))
}
fn tracks(kind: View, input: &F, seen: &F) -> Option<F> {
    let count = if kind == View::GridViewWidth {
        length_input(input)?;
        let Some(row) = present(seen, "numColumns") else {
            return Some(F::Null);
        };
        row
    } else {
        input
    };
    if count.has("unit") {
        return None;
    }
    let count = count.at("value").number()?;
    if count.fract() != 0. || !(1.0..=1000.).contains(&count) {
        return None;
    }
    let track = if kind == View::ContentTracks {
        text("auto")
    } else {
        let mode = present(seen.at("stretchMode"), "value").map_or(Some("columnWidth"), F::text)?;
        let mut exact = None;
        if let Some(given) = present(seen, "columnWidth") {
            let (value, u) = length_input(given)?;
            exact = Some(size(value, u));
        }
        match mode {
            "columnWidth" => obj([("min", size(0., "px")), ("max", obj([("fr", n(1.))]))]),
            "none" | "spacingWidth" | "spacingWidthUniform" => exact?,
            _ => return None,
        }
    };
    Some(obj([
        ("kind", text("tracks")),
        ("tracks", F::List(vec![track; count as usize])),
    ]))
}
fn text_input(kind: View, v: &F, o: &F, owner: &str) -> Option<F> {
    let target = o.string("target");
    if kind == View::SingleLine {
        if !is_text(owner) {
            return None;
        }
        match v {
            F::Bool(false) => return Some(F::Null),
            F::Bool(true) => (),
            F::List(_) | F::Record(_) | F::Number(_) | F::Text(_) | F::Null => return None,
        }
        if !matches!(target, Some("maxLines" | "whiteSpace")) {
            return Some(if is_edit(owner) {
                F::Null
            } else {
                keyword("ellipsis")
            });
        }
    } else {
        let s = v.text()?;
        let flags: Vec<_> = s.split('|').collect();
        if flags
            .iter()
            .any(|k| k.is_empty() || !k.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            return None;
        }
        if target == Some("mask") {
            return Some(
                if flags
                    .iter()
                    .any(|k| matches!(*k, "textPassword" | "textWebPassword" | "numberPassword"))
                {
                    keyword("disc")
                } else {
                    F::Null
                },
            );
        }
        if s == "none" || flags.contains(&"textMultiLine") {
            return Some(F::Null);
        }
    }
    Some(if target == Some("maxLines") {
        number(1.)
    } else {
        keyword("nowrap")
    })
}
pub(in crate::android) fn view(kind: View, input: &F) -> Option<F> {
    use View::*;
    let o = input.at("options");
    let seen = input.at("seen");
    let owner = simple(o.string("owner").unwrap_or_default());
    if let Some(ask) = needs(kind, input, o, owner, seen) {
        return Some(ask);
    }
    match kind {
        Divider | DividerPadding | ShowDividers => return divider(kind, input, o, owner, seen),
        GridViewTracks | GridViewWidth | ContentTracks => return tracks(kind, input, seen),
        OwnedSize | SpanFrom => {
            let (far, u) = length_input(input)?;
            if kind == OwnedSize {
                return is_text(owner).then(|| length(far, u));
            }
            let (near, unit) = length_input(seen.at("start"))?;
            return (u == unit && near <= far).then(|| length(round(far - near), u));
        }
        RaisedBy => return raised(input, seen),
        ViewGravity | LayoutGravity | Orientation | BaselineAligned | BackgroundTint
        | SingleLine | Ems | InputType | AnyFlag | ParentEdge | FillViewport => {}
    }
    if input.has("unit") {
        return None;
    }
    without_unit(kind, input.at("value"), o, owner, seen)
}

fn without_unit(kind: View, v: &F, o: &F, owner: &str, seen: &F) -> Option<F> {
    use View::*;
    match kind {
        ViewGravity | LayoutGravity => gravity::read(
            kind,
            v.text()?,
            o,
            owner,
            seen.at("orientation").field("value"),
        ),
        Orientation => {
            let axis = allowed(v.text()?, &["vertical", "horizontal"])?;
            linear(owner, None)?;
            if owner.starts_with("Table") {
                return Some(F::Null);
            }
            Some(keyword(if o.string("target") == Some("display") {
                "flex"
            } else if axis == "horizontal" {
                "row"
            } else {
                "column"
            }))
        }
        BaselineAligned => {
            let main = orientation(owner, seen)?;
            let F::Bool(active) = v else { return None };
            if !active || main != "horizontal" {
                Some(F::Null)
            } else {
                baseline(seen.at("gravity").at("value"))
            }
        }
        BackgroundTint => tint(v, seen),
        SingleLine | InputType => text_input(kind, v, o, owner),
        Ems => {
            let x = nonnegative(v)?;
            (x.fract() == 0.).then(|| length(x, "lh"))
        }
        AnyFlag => {
            let mut keys = words(v.text()?);
            let flags = o.at("flags");
            let first = flags.field(keys.next()?)?;
            keys.all(|k| flags.field(k) == Some(first))
                .then(|| typed("keyword", first.clone()))
        }
        ParentEdge => {
            let F::Bool(active) = v else { return None };
            if !active {
                return Some(F::Null);
            }
            if yes(seen.at("other"), "value") {
                Some(keyword("stretch"))
            } else {
                Some(keyword(logical(o.string("edge")?, o.string("direction"))?))
            }
        }
        FillViewport => {
            let F::Bool(active) = v else { return None };
            let axis = match owner {
                "ScrollView" | "NestedScrollView" => "vertical",
                "HorizontalScrollView" => "horizontal",
                _ => return None,
            };
            Some(if *active && o.string("axis") == Some(axis) {
                length(100., "percent")
            } else {
                F::Null
            })
        }
        Divider | DividerPadding | ShowDividers | GridViewTracks | GridViewWidth
        | ContentTracks | OwnedSize | SpanFrom | RaisedBy => None,
    }
}

fn raised(input: &F, seen: &F) -> Option<F> {
    let unit = allowed(input.string("unit")?, SCREEN)?;
    let mut base = 0.;
    if let Some(e) = present(seen, "elevation") {
        base = e.at("value").number()?;
        if base != 0. && e.string("unit") != Some(unit) {
            return None;
        }
    }
    Some(length((base + input.at("value").number()?).max(0.), unit))
}
