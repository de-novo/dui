//! Replaced content. The two natural aspect ratios leave free space on different
//! axes. Off-centre quadrants distinguish a centred cover from a stretched image.
use super::fixture::{
    color, decl, keyword, location, model, px, region_equal, source, stage, standard_spec,
};
use crate::Result;
use serde_json::{Value, json};
use std::fmt::Write;

const FIT: &str = "replacedContentFit";
const POSITION: &str = "replacedContentPosition";
const TOKEN: &str = "src/Fixture.tsx#cellToken";
const WIDTH: u32 = 56;
const HEIGHT: u32 = 40;
const TOP: u32 = 8;

pub(super) fn handles(cell: &Value) -> bool {
    matches!(cell["property"].as_str(), Some(FIT | POSITION))
}

#[derive(Clone, Copy)]
struct Image {
    id: &'static str,
    name: &'static str,
    left: u32,
    width: u32,
    height: u32,
}
const IMAGES: [Image; 2] = [
    Image {
        id: "target",
        name: "landscape",
        left: 8,
        width: 48,
        height: 24,
    },
    Image {
        id: "target-portrait",
        name: "portrait",
        left: 88,
        width: 24,
        height: 48,
    },
];

impl Image {
    fn url(self) -> String {
        let (w, h) = (self.width, self.height);
        let (x, y) = (w / 4, h / 4);
        let (right, bottom) = (w - x, h - y);
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}' preserveAspectRatio='none'>\
            <rect width='{x}' height='{y}' fill='#ff0000'/>\
            <rect x='{x}' width='{right}' height='{y}' fill='#ffff00'/>\
            <rect y='{y}' width='{x}' height='{bottom}' fill='#0000ff'/>\
            <rect x='{x}' y='{y}' width='{right}' height='{bottom}' fill='#008000'/></svg>"
        );
        let mut url = String::from("data:image/svg+xml,");
        for byte in svg.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
                url.push(char::from(byte));
            } else {
                write!(url, "%{byte:02X}").expect("write URL");
            }
        }
        url
    }

    fn css(self, value: &Value) -> Result<String> {
        if value["kind"] == "position" {
            let axis = |a: &Value| -> Result<String> {
                let percent = a["alignment"].as_f64().ok_or("alignment")? * 100.;
                Ok(match a["offset"]["value"].as_i64() {
                    None => format!("{percent}%"),
                    Some(n) if percent == 0. => format!("{n}px"),
                    Some(n) => format!("calc({percent}% - {}px)", -n),
                })
            };
            return Ok(format!(
                "object-position: {} {}",
                axis(&value["x"])?,
                axis(&value["y"])?
            ));
        }
        let fit = value["value"].as_str().ok_or("image fit")?;
        let width_limits = WIDTH * self.height <= HEIGHT * self.width;
        let fit = match fit {
            "fit-width" | "fit-height" if (fit == "fit-width") == width_limits => "contain",
            "fit-width" | "fit-height" => "cover",
            other => other,
        };
        Ok(format!("object-fit: {fit}"))
    }

    fn geometry(self, fit: &str, position: &Value) -> Result<Rect> {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        let (width, height) = (f64::from(WIDTH), f64::from(HEIGHT));
        let (across, down) = (width / w, height / h);
        let scale = match fit {
            "fill" => {
                return Ok(Rect {
                    x: self.left.into(),
                    y: TOP.into(),
                    width,
                    height,
                });
            }
            "contain" => across.min(down),
            "cover" => across.max(down),
            "none" => 1.,
            "scale-down" => across.min(down).min(1.),
            _ => return Err(format!("unknown fit {fit}").into()),
        };
        let offset = |axis: &Value, space: f64| {
            axis["alignment"].as_f64().unwrap_or(0.5) * space
                + axis["offset"]["value"].as_f64().unwrap_or(0.)
        };
        Ok(Rect {
            x: f64::from(self.left) + offset(&position["x"], width - w * scale),
            y: f64::from(TOP) + offset(&position["y"], height - h * scale),
            width: w * scale,
            height: h * scale,
        })
    }
}

struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
impl Rect {
    fn record(&self, image: Image) -> Value {
        let rounded = |n: f64| {
            let n = (n * 1e6).round() / 1e6;
            if n.fract() == 0. {
                json!(n as i64)
            } else {
                json!(n)
            }
        };
        json!({"name":image.name,"naturalWidth":image.width,"naturalHeight":image.height,
            "contentBox":{"x":image.left,"y":TOP,"width":WIDTH,"height":HEIGHT},
            "concreteObject":{"x":rounded(self.x),"y":rounded(self.y),"width":rounded(self.width),"height":rounded(self.height)}})
    }

    /// Keep the nearest safe pixel to each of 16 bin centres and the safest
    /// pixel of each colour. A tie keeps the first pixel in scan order.
    fn samples(&self, image: Image, checks: &mut Vec<Value>) {
        let left = f64::from(image.left);
        let top = f64::from(TOP);
        let (split_x, split_y) = (self.x + self.width / 4., self.y + self.height / 4.);
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        let mut bins = [None; 16];
        let mut best = [None; 5];
        for y in TOP..TOP + HEIGHT {
            for x in image.left..image.left + WIDTH {
                let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let margin = [split_x, self.x, right, left, left + f64::from(WIDTH)]
                    .map(|edge| (cx - edge).abs())
                    .into_iter()
                    .chain(
                        [split_y, self.y, bottom, top, top + f64::from(HEIGHT)]
                            .map(|edge| (cy - edge).abs()),
                    )
                    .fold(f64::INFINITY, f64::min);
                if margin < 1.75 {
                    continue;
                }
                let color = if cx < self.x || cx >= right || cy < self.y || cy >= bottom {
                    4
                } else {
                    usize::from(cy >= split_y) * 2 + usize::from(cx >= split_x)
                };
                let pixel = (y, x, color);
                let (col, row) = ((x - image.left) / (WIDTH / 4), (y - TOP) / (HEIGHT / 4));
                let dx = cx - left - f64::from(col * 2 + 1) * f64::from(WIDTH) / 8.;
                let dy = cy - top - f64::from(row * 2 + 1) * f64::from(HEIGHT) / 8.;
                let distance = dx * dx + dy * dy;
                let bin = &mut bins[(row * 4 + col) as usize];
                if bin.is_none_or(|(old, _)| distance < old) {
                    *bin = Some((distance, pixel));
                }
                if best[color].is_none_or(|(old, _)| margin > old) {
                    best[color] = Some((margin, pixel));
                }
            }
        }
        let colors = ["#ff0000", "#ffff00", "#0000ff", "#008000", "#dddddd"];
        let chosen: std::collections::BTreeSet<_> = bins
            .into_iter()
            .chain(best)
            .flatten()
            .map(|(_, pixel)| pixel)
            .collect();
        for (y, x, color) in chosen {
            checks.push(json!({"type":"pixel","x":x,"y":y,"color":colors[color],"tolerance":2}));
        }
    }
}

fn position(form: &str) -> Result<Value> {
    let (x, y) = match form {
        "keyword" => (json!({"alignment":1}), json!({"alignment":1})),
        "percentage" => (json!({"alignment":0.25}), json!({"alignment":0.75})),
        "length" | "edge-offset" => {
            let end = form == "edge-offset";
            let axis = |n: i32| json!({"alignment":i32::from(end),"offset":{"value":if end{-n}else{n},"unit":"px"}});
            (axis(10), axis(20))
        }
        _ => return Err(format!("unknown position {form}").into()),
    };
    Ok(json!({"kind":"position","x":x,"y":y}))
}

pub(super) fn draw(cell: &Value) -> Result<Value> {
    let id = cell["id"].as_str().ok_or("missing image cell name")?;
    let property = cell["property"].as_str().ok_or("missing image property")?;
    let input = &cell["value"];
    let kind = input["kind"].as_str().ok_or("missing image input")?;
    let placed = property == POSITION;
    let resolved = match kind {
        "position" => position(input["form"].as_str().ok_or("missing position form")?)?,
        "keyword" => json!(keyword(input["keyword"].as_str().ok_or("missing fit")?)),
        "token" | "inherit" if placed => position("keyword")?,
        "token" | "inherit" => json!(keyword("cover")),
        _ => return Err(format!("unknown image input {input}").into()),
    };
    let test = match kind {
        "token" => json!({"kind":"token","token":TOKEN,"resolved":resolved}),
        "inherit" => json!(keyword("inherit")),
        _ => resolved.clone(),
    };
    let contrast = if placed {
        position(if input["form"] == "percentage" {
            "keyword"
        } else {
            "percentage"
        })?
    } else {
        json!(keyword(if resolved["value"] == "none" {
            "fill"
        } else {
            "none"
        }))
    };
    let declaration = |value: &Value| json!({"property":property,"value":value,"from":source(&format!("{property}: fixture"))});
    let mut style = vec![
        decl("width", px(160.)),
        decl("height", px(100.)),
        decl("background", color("#ffffff")),
        decl("position", keyword("relative")),
    ];
    let mut reference = String::from(
        "<div style=\"width: 160px; height: 100px; background-color: #ffffff; position: relative",
    );
    if kind == "inherit" {
        style.push(declaration(&resolved));
        write!(reference, "; {}", IMAGES[0].css(&resolved)?)?;
    }
    reference.push_str("\">");
    let mut baseline = reference.clone();
    let mut children = vec![];
    let mut images = vec![];
    let mut checks = vec![
        region_equal(),
        json!({"type":"regionsDiffer","reference":stage(128),"baseline":stage(256)}),
    ];
    for image in IMAGES {
        let src = image.url();
        let literal = |v: Value| json!({"kind":"literal","value":v});
        let props = json!({"src":literal(json!(src)),"assetSrc":literal(json!(src)),"alt":literal(json!("")),"intrinsicWidth":literal(json!(image.width)),"intrinsicHeight":literal(json!(image.height))});
        let mut own = vec![
            decl("position", keyword("absolute")),
            decl("left", px(image.left.into())),
            decl("top", px(TOP.into())),
            decl("width", px(WIDTH.into())),
            decl("height", px(HEIGHT.into())),
            decl("background", color("#dddddd")),
        ];
        if placed {
            own.push(decl(FIT, keyword("contain")));
        }
        own.extend([declaration(&contrast), declaration(&test)]);
        children.push(json!({"kind":"element","id":image.id,"tag":"img","location":location(),"props":props,"style":own}));
        let fit = if placed { "; object-fit: contain" } else { "" };
        let common = format!(
            "<img src=\"{}\" alt=\"\" style=\"position: absolute; left: {}px; top: {TOP}px; width: {WIDTH}px; height: {HEIGHT}px; background-color: #dddddd{fit}; {}",
            src.replace('\'', "&#39;"),
            image.left,
            image.css(&contrast)?
        );
        write!(reference, "{common}; {}\">", image.css(&resolved)?)?;
        write!(baseline, "{common}\">")?;
        if kind == "position"
            || (kind == "keyword"
                && !matches!(input["keyword"].as_str(), Some("fit-width" | "fit-height")))
        {
            let fit = resolved["value"].as_str().unwrap_or("contain");
            let rect = image.geometry(fit, &resolved)?;
            images.push(rect.record(image));
            rect.samples(image, &mut checks);
        }
    }
    reference.push_str("</div>");
    baseline.push_str("</div>");
    let mut model = model(
        json!({"kind":"element","id":"root","tag":"div","location":location(),"style":style,"children":children}),
    );
    if kind == "token" {
        model["tokens"] = json!([{"id":TOKEN,"name":"cellToken","group":"other","value":resolved,"syntax":"theme","location":location()}]);
    }
    let mut spec = standard_spec(id, &reference, &baseline, &checks, &[]);
    let mut views = spec["views"].take();
    spec.as_object_mut().expect("spec").shift_remove("views");
    spec["input"]["assetBaseUrl"] = json!("https://fixture.invalid/");
    for view in views.as_array_mut().expect("views") {
        view["input"] = spec["input"].clone();
    }
    if !images.is_empty() {
        spec["referenceGeometry"] = json!({"coordinateSpace":"targetStage","images":images});
    }
    spec["views"] = views;
    Ok(json!({"cell":id,"model":model,"spec":spec}))
}
