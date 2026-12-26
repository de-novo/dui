use super::*;

fn arguments(value: &F) -> F {
    if !value.is_object() {
        return F::object([("_", value.clone())]);
    }
    let mut args = F::object([]);
    for (name, arg) in value.pairs() {
        args.put(name, arg.field("value").unwrap_or(arg).clone())
    }
    args
}
fn dims(size: &F) -> Option<(f64, f64)> {
    Some((size.at("width").number()?, size.at("height").number()?))
}
fn offered<'a>(v: &'a F, what: &str) -> Result<&'a F, F> {
    let size = around(v, "size", what)?;
    if dims(size).is_none() {
        return Err(fail(&format!(
            "It depends on {what}, and {} has no width and height",
            js(v.at("rule").field("size"))
        )));
    }
    Ok(size)
}
fn framed(w: f64, h: f64) -> F {
    gives(F::object([("width", dp(w)), ("height", dp(h))]))
}
fn ratio(v: &F, a: &F) -> Plan {
    let ratio = a.at("aspectRatio");
    let side = |k: &str| given(ratio.at(k), "value").map_or_else(|| measure(ratio, k), number);
    let r = if ratio.is_object() {
        side("width") / side("height")
    } else {
        number(ratio)
    };
    if r.is_nan() || r <= 0. {
        return Err(fail(
            "Without a ratio the view keeps the one of its own size, which its content decides",
        ));
    }
    let size = offered(v, "the size that the parent offers")?;
    let (w, h) = (measure(size, "width"), measure(size, "height"));
    let fill = a.string("contentMode").map(last) == Some("fill");
    let width = if (w / h > r) != fill { h * r } else { w };
    Ok(framed(width, width / r))
}
fn code_error(v: &F) -> F {
    fail(&format!(
        "{} is code of the app, and its result is not given",
        js(v.field("path"))
    ))
}
fn container(v: &F, a: &F, cell: bool) -> Plan {
    let code = !cell && flag(v.at("rule"), "code");
    let (size, axes) = if cell {
        (offered(v, "the size of the cell")?, a.field("_"))
    } else {
        let size = if code {
            a.field("result")
                .filter(|s| s.is_object())
                .ok_or_else(|| code_error(v))?
        } else {
            offered(v, "the size of the container")?
        };
        (size, given(a, "_").or_else(|| a.field("axes")))
    };
    let unknown = || fail(&format!("The axes {} are not known", js(axes)));
    let axes = list(axes.ok_or_else(unknown)?);
    if axes.is_empty() {
        return Err(unknown());
    }
    let sides = axes
        .iter()
        .map(|axis| match axis.text().map(last) {
            Some("horizontal") => Ok("width"),
            Some("vertical") => Ok("height"),
            _ => Err(unknown()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut frame = F::object([]);
    for key in sides {
        let mut n = size.at(key).number().unwrap_or(f64::NAN);
        if !cell && !code {
            let count = a.field("count").map_or(1., number);
            let span = a.field("span").map_or(1., number);
            let spacing = number(a.at("spacing"));
            n = ((n - spacing * (count - 1.)) / count) * span + spacing * (span - 1.);
        }
        if !n.is_finite() {
            return Err(fail(&format!(
                "{} names no length for each of its axes",
                js(v.field("path"))
            )));
        }
        frame.put(key, dp(n))
    }
    let mut result = gives(frame);
    if !cell && a.has("alignment") {
        result.put("align", F::Bool(true))
    }
    Ok(result)
}
fn centered(v: &F, a: &F) -> Plan {
    let point = a.field("_").unwrap_or_else(|| a.at("position"));
    let p = if point.is_object() {
        arguments(point)
    } else {
        a.clone()
    };
    let (Some(x), Some(y)) = (p.at("x").number(), p.at("y").number()) else {
        return Err(fail(&format!("{} names no point", js(v.field("path")))));
    };
    let (w, h) = dims(v.at("size")).ok_or_else(|| {
        fail("The place of the middle of a view needs the laid-out size of the view")
    })?;
    let mut result = gives(F::object([
        ("x", dp(x - w / 2.)),
        ("y", dp(y - h / 2.)),
        ("width", dp(w)),
        ("height", dp(h)),
    ]));
    result.put("yAxis", text("down"));
    Ok(result)
}
fn padding(v: &F, a: &F) -> Plan {
    let guide = a.field("guide").or_else(|| a.field("_"));
    let edge = guide
        .and_then(F::text)
        .and_then(|s| v.at("rule").at("edges").field(last(s)))
        .filter(|e| truthy(e))
        .ok_or_else(|| {
            fail(&format!(
                "The guide {} counts from the size of the view, which its content decides",
                js(guide)
            ))
        })?;
    let n = a.at("result").number().ok_or_else(|| code_error(v))?;
    let largest = around(v, "guides", "the largest value of the guide in the stack")?;
    Ok(gives(F::object([
        ("edges", wrapped(edge.clone())),
        ("length", dp(number(largest) - n)),
    ])))
}
fn button(a: &F) -> Plan {
    let size = a.field("_").or_else(|| a.field("sizing"));
    match size.and_then(F::text).map(last) {
        Some("automatic" | "fitted") => Ok(empty()),
        Some("flexible") => Ok(gives(F::object([
            ("minWidth", dp(0.)),
            ("maxWidth", wrapped(text("infinity"))),
        ]))),
        _ => Err(fail(&format!(
            "The size {} of a button is not known",
            js(size)
        ))),
    }
}
fn empty() -> F {
    F::object([("empty", F::Bool(true))])
}
fn asked(v: &F, a: &F) -> Plan {
    let F::Bool(pop) = around(v, "popover", "whether a popover shows the view controller")? else {
        return Err(fail(&format!(
            "{} says whether a popover shows the view controller",
            js(v.at("rule").field("popover"))
        )));
    };
    let (w, h) = dims(a).ok_or_else(|| {
        fail(&format!(
            "{} names no width and height",
            js(v.field("path"))
        ))
    })?;
    Ok(if *pop { framed(w, h) } else { empty() })
}
pub(super) fn resolve(v: &F) -> Plan {
    let a = || v.field("value").map_or_else(|| F::object([]), arguments);
    match v.string("action").unwrap_or("") {
        "ratioFrame" => ratio(v, &a()),
        "containerFrame" => container(v, &a(), false),
        "unsizedCell" => container(v, &a(), true),
        "centeredAt" => centered(v, &a()),
        "guidePadding" => padding(v, &a()),
        "buttonWidth" => button(&a()),
        "askedSize" => asked(v, &a()),
        "dimmedTint" => dimmed(v),
        "marginInsets" => margin_insets(v),
        "bolderText" => weight(v),
        "keptMargins" => margins(v),
        "turnedContent" => turned(v),
        "strokeInside" | "strokedShape" => masks::stroke(v),
        "layerBlend" | "layerFilters" | "imageMask" => filters::resolve(v),
        "capInsets" => images::caps(v),
        "flippedImage" => images::flip(v),
        "alignmentRect" => images::alignment(v),
        _ => Err(fail("Unknown view rule")),
    }
}
fn dimmed(v: &F) -> Plan {
    if v.string("value") != Some("dimmed") {
        return Ok(F::object([]));
    }
    let own = answer(v, "own", "near", "tint", "")?;
    let ink = match given(own, "value") {
        Some(ink) => ink,
        None => around(v, "gives", "the tint color of the view")?,
    };
    let [r, g, b, a] = crate::foundation::color::rgba_bytes(ink.items(), F::number)
        .ok_or_else(|| fail("The tint color is no color of its own"))?;
    let gray = num(tint::gray([r, g, b].map(f64::from)).round());
    let mut result = gives(F::List(vec![
        gray.clone(),
        gray.clone(),
        gray,
        num((f64::from(a) * 0.8).round()),
    ]));
    if truthy(own.at("value")) {
        result.put("take", text("tint"))
    }
    Ok(result)
}
const SIDES: [&str; 4] = ["top", "left", "bottom", "right"];
fn sides(s: &F, what: &str) -> Result<[f64; 4], F> {
    let all = SIDES.map(|k| {
        given(s.at(k), "value")
            .unwrap_or_else(|| s.at(k))
            .number()
            .unwrap_or(f64::NAN)
    });
    if all.iter().all(|x| x.is_finite()) {
        Ok(all)
    } else {
        Err(fail(&format!("{what} are not given for each side")))
    }
}
fn margins(v: &F) -> Plan {
    if !flag(v, "value") {
        return Ok(F::object([]));
    }
    let own = answer(v, "own", "near", "margins", "")?.at("value");
    let outer = sides(
        around(v, "gives", "the margins of the view above it")?,
        "The margins of the view above it",
    )?;
    let frame = around(v, "frame", "the frame of the view")?;
    let size = around(v, "size", "the size of the view above it")?;
    let (x, y) = (measure(frame, "x"), measure(frame, "y"));
    let away = [
        y,
        x,
        measure(size, "height") - y - measure(frame, "height"),
        measure(size, "width") - x - measure(frame, "width"),
    ];
    let least = if truthy(own) {
        sides(own, "The margins of the view")?
    } else {
        SIDES.map(|k| measure(v.at("rule").at("usual"), k))
    };
    let mut out = F::object([]);
    for (i, k) in SIDES.into_iter().enumerate() {
        let distance = outer[i] - away[i];
        let n = if distance.is_nan() || least[i].is_nan() {
            f64::NAN
        } else {
            distance.max(least[i])
        };
        out.put(k, dp(n))
    }
    let mut result = gives(out);
    if truthy(own) {
        result.put("take", text("margins"))
    }
    Ok(result)
}
fn turned(v: &F) -> Plan {
    let angle = v
        .at("value")
        .number()
        .ok_or_else(|| fail("The rotation of the bounds is no angle"))?;
    if angle == 0. {
        return Ok(F::object([]));
    }
    let down = v.string("yAxis") == Some("down");
    let rotate = F::object([(
        "rotate",
        F::object([("degrees", num(if down { angle } else { -angle }))]),
    )]);
    let percent = |n| {
        F::object([
            ("kind", text("length")),
            ("value", num(n)),
            ("unit", text("percent")),
        ])
    };
    let models = F::object([
        (
            "transform",
            F::object([
                ("kind", text("transforms")),
                ("operations", F::List(vec![rotate])),
            ]),
        ),
        ("transformOriginX", percent(0.)),
        ("transformOriginY", percent(if down { 0. } else { 100. })),
    ]);
    Ok(F::object([("content", models)]))
}

fn word(v: &F) -> Option<&str> {
    v.string("api").or_else(|| v.text()).map(last)
}
pub(super) fn weight(v: &F) -> Plan {
    const NAMES: [&str; 9] = [
        "ultraLight",
        "thin",
        "light",
        "regular",
        "medium",
        "semibold",
        "bold",
        "heavy",
        "black",
    ];
    match word(v.at("value")) {
        Some("regular") => return Ok(F::object([])),
        Some("bold") => {}
        _ => {
            return Err(fail(&format!(
                "{} names no weight of the system",
                js(v.field("path"))
            )));
        }
    }
    if answer(v, "font", "near", "font", "")?.has("value")
        && !answer(v, "check", "near", "own", "")?.has("value")
    {
        return Err(fail(
            "The weight that the font of the text has by itself is not given",
        ));
    }
    let own = answer(v, "weightHere", "near", "own", "")?;
    if own.has("value") {
        answer(v, "consume", "take", "own", "")?;
    }
    let weight = match given(own, "value") {
        Some(value) => value,
        None => around(v, "weight", "the weight of the text around it")?,
    };
    let name = if *weight == F::Null {
        "regular".to_owned()
    } else {
        word(weight)
            .map(str::to_owned)
            .unwrap_or_else(|| js(Some(weight)))
    };
    let i = NAMES
        .iter()
        .position(|s| *s == name)
        .ok_or_else(|| fail(&format!("The weight {name} is not known")))?;
    let next = if i < 3 {
        i + 1
    } else {
        (i + 2).min(NAMES.len() - 1)
    };
    Ok(gives(text(NAMES[next])))
}
fn margin_insets(v: &F) -> Plan {
    const EDGES: [&str; 4] = ["top", "leading", "bottom", "trailing"];
    let mut edges = Vec::new();
    if let Some(arg) = v.field("value") {
        let values = if matches!(arg, F::List(_)) {
            arg.items()
        } else {
            std::slice::from_ref(arg)
        };
        for value in values {
            let edge = word(value);
            if !edge.is_some_and(|k| k == "all" || EDGES.contains(&k)) {
                let shown = edge.map_or_else(|| value.to_json(), serde_json::Value::from);
                return Err(fail(&format!("The edge {shown} is not known")));
            }
            edges.push(edge.unwrap_or_default())
        }
    }
    let margins = around(v, "margins", "the margins of the view")?;
    let insets = answer(v, "insets", "near", "insets", "")?.at("value");
    let mut result = F::object([]);
    for k in EDGES {
        let base = insets.at(k);
        let margin = if edges.contains(&"all") || edges.contains(&k) {
            margins.field(k)
        } else {
            Some(&F::Null)
        };
        let numeric = |n: &F| matches!(n, F::Bool(_) | F::Null | F::Number(_));
        if !numeric(base) || !margin.is_some_and(numeric) {
            return Err(fail("The margins of the view are not given for each edge"));
        }
        result.put(k, dp(number(base) + number(margin.unwrap_or(&F::Null))))
    }
    Ok(F::object([("value", result), ("take", text("insets"))]))
}
