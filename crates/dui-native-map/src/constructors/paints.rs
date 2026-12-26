use super::*;
use crate::drawing::swift_mesh;

fn dimension(arg: &F) -> Option<F> {
    let n = scalar(arg)?;
    (n.fract() == 0. && (2.0..=65.).contains(&n)).then(|| arg.at("value").clone())
}
fn mesh(args: &F) -> Option<F> {
    let mut source = F::object([]);
    for k in ["points", "bezierPoints", "locations"] {
        source.assign(k, args.at(k).field("value"));
    }
    let points = swift_mesh::points(&source.to_json())?;
    if !points
        .as_array()?
        .iter()
        .all(|p| p["x"].is_number() && p["y"].is_number())
    {
        return None;
    }
    let colors = if args.has("colors") {
        "colors"
    } else {
        "resolvedColors"
    };
    let F::List(items) = value(args, colors) else {
        return None;
    };
    let background = optional(args, "background")
        .and_then(|a| a.field("value"))
        .cloned()
        .unwrap_or_else(|| F::List(vec![num(0.); 4]));
    for color in items.iter().chain([&background]) {
        inputs::shapes::hex(&color.to_json())?;
    }
    let space = optional(args, "colorSpace")
        .and_then(|a| a.field("value"))
        .cloned()
        .unwrap_or_else(|| text("device"));
    if !matches!(space.text(), Some("device" | "perceptual")) {
        return None;
    }
    let result = F::object([
        ("width", dimension(args.at("width"))?),
        ("height", dimension(args.at("height"))?),
        ("points", serde_json::from_value(points).ok()?),
        ("colors", F::List(items.clone())),
        ("background", background),
        (
            "smoothsColors",
            F::Bool(value(args, "smoothsColors") != &F::Bool(false)),
        ),
        ("colorSpace", space),
    ]);
    swift_mesh::mesh(&result.to_json(), false).ok()?;
    Some(F::object([
        ("kind", text("meshGradient")),
        ("value", result),
        ("colors", text(colors)),
    ]))
}
fn image(args: &F) -> F {
    let mut out = F::object([]);
    out.put("image", text(if args.has("image") { "image" } else { "_" }));
    if !args.has("sourceRect") {
        out.put(
            "part",
            F::object([
                ("x", num(0.)),
                ("y", num(0.)),
                ("width", num(1.)),
                ("height", num(1.)),
            ]),
        );
    }
    if let Some(scale) = args.field("scale").map_or(Some(1.), scalar) {
        out.put("scale", num(scale));
    }
    out
}
pub(super) fn make(v: &F) -> Option<F> {
    let args = v.at("args");
    let options = v.at("options");
    let plan = match v.string("make")? {
        "meshGradient" => return mesh(args),
        "imagePaint" => image(args),
        "textTab" => F::object([
            ("kind", text("textTab")),
            (
                "value",
                serde_json::from_value(inputs::groups::tab(&args.to_json())?).ok()?,
            ),
        ]),
        "same" | "passed" if args.has("value") => {
            F::object([("copy", F::Bool(v.string("make") == Some("same")))])
        }
        "buttonBorder" => match v.field("border") {
            None => problem("The shape depends on the environment: buttonBorderShape"),
            Some(F::Null) => F::object([("api", text("SwiftUICore.Shape.capsule"))]),
            Some(_) => F::object([("border", F::Bool(true))]),
        },
        "glassTint" if v.string("receiver") == Some("glass") && args.has("color") => {
            F::object([("kind", text("glass")), ("tint", F::Bool(true))])
        }
        "gridFlexible" => F::object([("kind", text("gridSize")), ("member", text("flexible"))]),
        "record" => F::object([
            ("kind", options.field("type")?.clone()),
            ("record", F::Bool(true)),
        ]),
        "uniform" if args.has("value") => F::object([
            ("kind", options.field("type")?.clone()),
            ("members", options.field("members")?.clone()),
        ]),
        _ => return None,
    };
    Some(plan)
}
