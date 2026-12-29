//! GTK placement and Qt Quick layer sampling. Rectangles use application
//! pixels. Apply the translation before scaling around the item origin.
//! https://doc.qt.io/qt-6/qml-qtquick-item.html#layer.sourceRect-prop
use super::*;

fn rect(v: &F, name: &str) -> Result<[f64; 4]> {
    let at = |k| number(v.at(k), name);
    Ok([at("x")?, at("y")?, at("width")?, at("height")?])
}

fn layer(v: &F) -> Result<F> {
    item_owner(v.field("owner"))?;
    let [x, y, w, h] = rect(v.at("rect"), "layer.sourceRect")?;
    let Some(size) = v.field("size") else {
        return Ok(request("size", "the size of the item"));
    };
    let width = number(size.at("width"), "width")?;
    let height = number(size.at("height"), "height")?;
    let (sx, sy) = (width / w, height / h);
    if !sx.is_finite() || !sy.is_finite() {
        return Err("layer.sourceRect has no finite scale".into());
    }
    let operations = F::List(vec![
        obj([("translate", point(0. - x, 0. - y))]),
        obj([("scale", obj([("x", n(sx)), ("y", n(sy))]))]),
    ]);
    let inset = obj([
        ("top", dp(y)),
        ("right", dp(width - x - w)),
        ("bottom", dp(height - y - h)),
        ("left", dp(x)),
    ]);
    let clip = obj([("shape", obj([("inset", inset)]))]);
    Ok(F::List(vec![
        style(
            "transform",
            obj([("kind", text("transforms")), ("operations", operations)]),
        ),
        length("transformOriginX", 0.),
        length("transformOriginY", 0.),
        style(
            "clipShape",
            obj([("kind", text("clipShape")), ("clips", F::List(vec![clip]))]),
        ),
    ]))
}

fn indent(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let metric = |key| number(v.at(key), rule.string(key).unwrap_or(key));
    let depth = if v.at("indent") == &F::Bool(false) {
        0.
    } else if v.has("depth") {
        metric("depth")?
    } else {
        return Ok(request("depth", "the depth of the row in the tree"));
    };
    let mut width = 0.;
    if depth != 0. {
        if !v.has("step") {
            return Ok(request("step", "the width of one level"));
        }
        width = depth * metric("step")?;
    }
    if v.has("forIcon") && !v.has("expandable") {
        return Ok(request("expandable", "whether the row can open"));
    }
    if yes(v, "forIcon") && !yes(v, "expandable") {
        if !v.has("icon") {
            return Ok(request("icon", "the width of the expander"));
        }
        width += metric("icon")?;
    }
    Ok(F::List(vec![length("paddingStart", width)]))
}

fn indicators(v: &F) -> Result<F> {
    let over = v.at("flags").items().iter().all(|f| f == &F::Bool(true));
    if over && !v.has("mouse") {
        return Ok(request("mouse", "whether a mouse is present"));
    }
    let thin = over && !yes(v, "mouse");
    if !thin && !v.has("overflows") {
        return Ok(request(
            "overflows",
            "whether the content is larger than the window",
        ));
    }
    Ok(F::List(vec![
        keyword(
            "scrollbarGutter",
            if !thin && yes(v, "overflows") {
                "stable"
            } else {
                "auto"
            },
        ),
        keyword("scrollbarWidth", if thin { "thin" } else { "auto" }),
    ]))
}

pub(super) fn read(v: &F) -> Result<F> {
    match v.string("op") {
        Some("layerSource") => layer(v),
        Some("pointedBox") => {
            let [x, y, w, h] = rect(v.at("rect"), "pointing-to")?;
            Ok(F::List(vec![
                keyword("position", "absolute"),
                length("left", x),
                length("top", y),
                length("width", w),
                length("height", h),
            ]))
        }
        Some("expanderIndent") => indent(v),
        Some("scrollIndicators") => indicators(v),
        Some("treeIndent") => Ok(length(
            "paddingStart",
            number(v.at("depth"), "TreePath.depth")? * number(v.at("step"), "level-indentation")?,
        )),
        Some("tabArrows") => {
            let rule = v.at("rule");
            let F::List(tabs) = v.at("tabs") else {
                return Err(format!(
                    "{} is not a list of widths",
                    rule.string("tabs").unwrap_or_default()
                ));
            };
            if !yes(v, "scrollable") {
                return Ok(F::Bool(false));
            }
            let sum = tabs
                .iter()
                .try_fold(0., |total, t| number(t, "tab width").map(|x| total + x))?;
            if !v.has("room") {
                return Ok(request("room", "the width of the notebook"));
            }
            Ok(F::Bool(
                sum > number(v.at("room"), rule.string("room").unwrap_or_default())?,
            ))
        }
        _ => Err("Unknown desktop geometry".into()),
    }
}
