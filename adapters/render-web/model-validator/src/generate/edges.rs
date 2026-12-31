//! The tangent circles of src/cell-rows/edges.ts. Keep lengths in CSS until the
//! browser resolves the declared units, then round the outline to 1/1024 px.
use super::{Result, Value, css};

fn px(n: &str) -> String {
    format!("round(nearest, calc(({n}) * 1px), calc(1px / 1024))")
}

fn shape(edge: &str, along: f64, depth: f64) -> String {
    let place = |a: &str, b: &str| {
        let x = px(a);
        let y = if matches!(edge, "right" | "bottom") {
            px(&format!("{depth} - {b}"))
        } else {
            px(b)
        };
        if matches!(edge, "left" | "right") {
            format!("{y} {x}")
        } else {
            format!("{x} {y}")
        }
    };
    let arc = |a: &str, b: &str, fillet: bool| {
        let sweep = if fillet ^ matches!(edge, "bottom" | "left") {
            "cw"
        } else {
            "ccw"
        };
        let radius = px(if fillet { "var(--n-f)" } else { "var(--n-r)" });
        format!("arc to {} of {radius} {sweep} small", place(a, b))
    };
    let end = along.to_string();
    let far = depth.to_string();
    let path = [
        format!("from {}", place("0", "0")),
        format!("line to {}", place("var(--n-c) - var(--n-d)", "0")),
        arc("var(--n-c) - var(--n-ta)", "var(--n-tb)", true),
        arc("var(--n-c)", "var(--n-r) - var(--n-o)", false),
        arc("var(--n-c) + var(--n-ta)", "var(--n-tb)", false),
        arc("var(--n-c) + var(--n-d)", "0", true),
        format!("line to {}", place(&end, "0")),
        format!("line to {}", place(&end, &far)),
        format!("line to {}", place("0", &far)),
        "close".into(),
    ];
    format!("shape({})", path.join(", "))
}

pub(super) fn write(values: &Value, out: &mut Vec<String>) -> Result<()> {
    let Some(edge @ ("top" | "right" | "bottom" | "left")) =
        values["edgeCutoutEdge"]["value"].as_str()
    else {
        return Ok(());
    };
    let dimension = |p: &str| {
        values[p]["value"]
            .as_f64()
            .filter(|_| values[p]["unit"] == "px")
    };
    let (Some(width), Some(height)) = (dimension("width"), dimension("height")) else {
        return Ok(());
    };
    let (along, depth) = if matches!(edge, "top" | "bottom") {
        (width, height)
    } else {
        (height, width)
    };
    let pixels = |name: &str, fallback: f64| -> Result<String> {
        match values.get(name) {
            Some(v) => Ok(format!("({} / 1px)", css(v)?)),
            None => Ok(fallback.to_string()),
        }
    };
    let center = &values["edgeCutoutCenter"];
    let c = if center["unit"] == "percent" {
        (center["value"].as_f64().ok_or("cutout center")? / 100. * along).to_string()
    } else {
        pixels("edgeCutoutCenter", along / 2.)?
    };
    let radius = pixels("edgeCutoutRadius", 0.)?;
    let margin = pixels("edgeCutoutMargin", 0.)?;
    let fillet = pixels("edgeCutoutFilletRadius", 0.)?;
    let offset = pixels("edgeCutoutOffset", 0.)?;
    out.extend([
 format!("--n-c: calc({c})"),
 format!("--n-r: calc(max({radius}, 0) + max({margin}, 0))"),
 format!("--n-o: calc({offset})"),
 format!("--n-room: min(var(--n-c), {along} - var(--n-c))"),
 format!("--n-f: max(min(max({fillet}, 0), var(--n-room) * var(--n-room) / (var(--n-r) - var(--n-o)) / 2 - (var(--n-r) + var(--n-o)) / 2), 0)"),
 "--n-d: sqrt(max(pow(var(--n-r) + var(--n-f), 2) - pow(var(--n-f) + var(--n-o), 2), 0))".into(),
 "--n-k: calc(var(--n-r) / (var(--n-r) + var(--n-f)))".into(),
 "--n-ta: calc(var(--n-d) * var(--n-k))".into(),
 "--n-tb: calc((var(--n-f) + var(--n-o)) * var(--n-k) - var(--n-o))".into(),
 format!("clip-path: {}",shape(edge,along,depth))
 ]);
    Ok(())
}
