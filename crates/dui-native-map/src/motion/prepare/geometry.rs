//! Alignment names, directional bias and displacements relative to two boxes.
use super::*;

const POINT: &str = "The point is not known";

fn suffix(name: &str) -> String {
    name.rsplit('.').next().unwrap_or_default().to_lowercase()
}

fn named(raw: &str, rtl: bool) -> Read<F> {
    let name = suffix(raw);
    let mut rest = name.as_str();
    let mut left = false;
    let mut right = false;
    let mut top = false;
    let mut bottom = false;
    if rest.is_empty() {
        return Err(POINT.into());
    }
    while !rest.is_empty() {
        let word = [
            "top",
            "bottom",
            "center",
            "left",
            "right",
            "vertically",
            "horizontally",
            "leading",
            "trailing",
            "start",
            "end",
        ]
        .into_iter()
        .find(|s| rest.starts_with(s))
        .ok_or_else(|| gap(POINT, &name))?;
        rest = &rest[word.len()..];
        match word {
            "top" => top = true,
            "bottom" => bottom = true,
            "left" => left = true,
            "right" => right = true,
            "leading" | "start" if rtl => right = true,
            "leading" | "start" => left = true,
            "trailing" | "end" if rtl => left = true,
            "trailing" | "end" => right = true,
            _ => {}
        }
    }
    let share = |low, high| {
        if low {
            0.
        } else if high {
            1.
        } else {
            0.5
        }
    };
    Ok(numbers([share(left, right), share(top, bottom)]))
}

pub(super) fn point(v: &F, rtl: bool) -> Read<F> {
    if let F::List(_) = v {
        return Ok(v.clone());
    }
    if let Some(name) = v.text() {
        return named(name, rtl);
    }
    let sign = if rtl { -1. } else { 1. };
    let aligned = |x: f64, y: f64| numbers([(x + 1.) / 2., (y + 1.) / 2.]);
    let coord = |item: &F, k: &str| item.at(k).number().ok_or(POINT);
    if matches!(v.string("type"), Some("Alignment" | "AlignmentDirectional")) {
        let args = v.at("arguments");
        let across = if args.at("x") == &F::Null {
            default(args, "start", 0.).map_err(|_| POINT)? * sign
        } else {
            coord(args, "x")?
        };
        return Ok(aligned(across, coord(args, "y")?));
    }
    if v.has("horizontalBias") {
        return Ok(aligned(
            coord(v, "horizontalBias")? * sign,
            coord(v, "verticalBias")?,
        ));
    }
    let axis = |k, fallback| {
        if v.at(k) == &F::Null {
            coord(v, fallback)
        } else {
            coord(v, k)
        }
    };
    Ok(numbers([
        axis("x", "pivotFractionX")?,
        axis("y", "pivotFractionY")?,
    ]))
}

fn earlier(sizes: &F, horizontal: bool) -> Read<f64> {
    if sizes.at("containerBefore") == &F::Null {
        return Ok(1.);
    }
    let key = if horizontal { "width" } else { "height" };
    let size = |name| {
        sizes
            .at(name)
            .at(key)
            .number()
            .ok_or_else(|| gap("containerSize", name))
    };
    finite(size("containerBefore")? / size("container")?)
}

pub(super) fn slide(input: &F) -> Read<F> {
    let rtl = yes(input, "rtl");
    let name = suffix(input.string("side").unwrap_or_default());
    let (horizontal, sign) = match name.as_str() {
        "left" => (true, 1.),
        "right" => (true, -1.),
        "start" => (true, if rtl { -1. } else { 1. }),
        "end" => (true, if rtl { 1. } else { -1. }),
        "up" | "top" => (false, 1.),
        "down" | "bottom" => (false, -1.),
        _ => return Err(gap("The side is not known", &name)),
    };
    let share = if let Some(alignment) = input.field("alignment") {
        // The container's alignment is always measured from its left.
        let point = point(alignment, false)?;
        let a = scalar(point.items().get(usize::from(!horizontal)).ok_or(POINT)?)?;
        let n = get(input.at("share"), "fraction").map_err(|_| {
            gap(
                "A motion value is not known",
                input.string("key").unwrap_or_default(),
            )
        })?;
        let enter = yes(input, "enter");
        let (container, content) = if (sign > 0.) == enter {
            (1. - a, a)
        } else {
            (-a, a - 1.)
        };
        let scale = if enter {
            earlier(input.at("sizes"), horizontal)?
        } else {
            1.
        };
        F::object([
            ("container", number(finite(container * n * scale)?)),
            ("fraction", number(finite(content * n)?)),
        ])
    } else {
        F::object([("container", number(-sign))])
    };
    Ok(F::List(if horizontal {
        vec![share, number(0.)]
    } else {
        vec![number(0.), share]
    }))
}
