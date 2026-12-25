use super::{ElementInputs, dp, keyword, length, percent, points, tidy};
use serde_json::{Value as V, json};

pub(super) fn matrix(v: &V) -> Option<V> {
    let parts = v
        .as_array()?
        .iter()
        .map(|n| Some(tidy(n.as_f64()?)))
        .collect::<Option<Vec<_>>>()?;
    let transform = match parts.as_slice() {
        [a, b, c, d, e, f] => json!({"matrix":{"a":a,"b":b,"c":c,"d":d,"e":e,"f":f}}),
        // ProjectionTransform is a plane with a perspective component.
        [a, b, p, c, d, q, x, y, w] => json!({"matrix3d":[a,b,0,p,c,d,0,q,0,0,1,0,x,y,0,w]}),
        values if values.len() == 16 => json!({"matrix3d":values}),
        _ => return None,
    };
    Some(json!({"kind":"transforms","operations":[transform]}))
}

fn nonnegative(v: &V) -> Option<f64> {
    points(v).filter(|n| *n >= 0.)
}

fn track(item: &V) -> Option<V> {
    let size = &item["size"]["value"];
    if let Some(fixed) = size.get("fixed") {
        return Some(dp(nonnegative(fixed)?));
    }
    let flex = &size["flexible"];
    if flex["maximum"]["value"] != "infinity" {
        return None;
    }
    Some(json!({"min":dp(nonnegative(&flex["minimum"])?),"max":{"fr":1}}))
}

pub(super) fn grid(kind: &str, items: &[V]) -> Option<V> {
    let first = items.first()?;
    if kind == "gridItemGap" {
        // One model gap represents every space between adjacent columns.
        let gap = nonnegative(&first["spacing"])?;
        let mut gaps = items.iter().take(items.len() - 1);
        return gaps
            .all(|i| points(&i["spacing"]) == Some(gap))
            .then(|| length(dp(gap)));
    }
    if items.len() > 1000 {
        return None;
    }
    let tracks = items.iter().map(track).collect::<Option<Vec<_>>>()?;
    Some(json!({"kind":"tracks","tracks":tracks}))
}

const CORNERS: [(&str, &str, &str); 4] = [
    ("topLeft", "topLeading", "layerMinXMinYCorner"),
    ("topRight", "topTrailing", "layerMaxXMinYCorner"),
    ("bottomLeft", "bottomLeading", "layerMinXMaxYCorner"),
    ("bottomRight", "bottomTrailing", "layerMaxXMaxYCorner"),
];

fn radii(v: &V, kind: &str, direction: Option<&str>) -> Option<[f64; 4]> {
    match kind {
        "rectangle" => return Some([0.; 4]),
        "capsule" => return Some([9999.; 4]),
        "roundedRectangle" => return Some([nonnegative(&v["cornerRadius"])?; 4]),
        "unevenRoundedRectangle" => {}
        _ => return None,
    }
    let radius = |key: &str| {
        v.get(format!("{key}Radius"))
            .filter(|n| !n.is_null())
            .map_or(Some(0.), nonnegative)
    };
    let mut out = [0.; 4];
    for (i, (physical, logical, _)) in CORNERS.iter().enumerate() {
        let other = CORNERS[i ^ 1].1;
        out[i] = if v["physical"]["value"] == true {
            radius(physical)?
        } else {
            match direction {
                Some("rtl") => radius(other)?,
                Some("ltr") => radius(logical)?,
                _ if radius(logical) == radius(other) => radius(logical)?,
                _ => return None,
            }
        };
    }
    Some(out)
}

pub(super) fn shape(kind: &str, v: &V, o: &V, tag: &str) -> Option<V> {
    if kind == "concentricMinimum" && tag == "concentricShape" {
        return Some(length(dp(points(&v["minimum"])?)));
    }
    let name = v["kind"]["value"].as_str()?;
    if tag == "inscribed" {
        if kind == "shapeSquare" && name == "circle" {
            return Some(length(percent(0.5)));
        }
        if kind != "shapeClip" {
            return None;
        }
        let clip = match name {
            "circle" => json!({"circle":{"radius":"closestSide"}}),
            "ellipse" => json!({"ellipse":{"radiusX":"closestSide","radiusY":"closestSide"}}),
            _ => return None,
        };
        return Some(json!({"kind":"clipShape","clips":[{"shape":clip}]}));
    }
    if tag != "box" {
        return None;
    }
    let direction = if kind == "shapeRadius" {
        o["direction"].as_str()
    } else {
        Some("ltr")
    };
    let radii = radii(v, name, direction)?;
    Some(match kind {
        "shapeOverflow" => keyword("clip".into()),
        "shapeRadius" => length(dp(radii[CORNERS.iter().position(|c| o["corner"] == c.0)?])),
        "shapeCorner" => {
            let default = if name == "rectangle" {
                "circular"
            } else {
                "continuous"
            };
            match v["style"]["value"].as_str().unwrap_or(default) {
                "circular" => json!({"kind":"number","value":1}),
                "continuous" => keyword("continuous".into()),
                _ => return None,
            }
        }
        _ => return None,
    })
}

fn list(v: &V) -> &[V] {
    v.as_array().map_or(std::slice::from_ref(v), Vec::as_slice)
}

pub(super) fn masked(v: &V, o: &V, element: &ElementInputs) -> Option<V> {
    if o["yAxis"] != "down" {
        return None;
    }
    let mut set = false;
    for name in list(v) {
        let (corner, _, _) = CORNERS.iter().find(|c| name == c.2)?;
        set |= corner.eq_ignore_ascii_case(o["corner"].as_str()?);
    }
    let radius = element
        .siblings
        .get("radius")
        .or_else(|| element.siblings.get("desktopRadius"));
    let n = radius.filter(|_| set).map_or(Some(0.), nonnegative)?;
    Some(length(dp(n)))
}

fn region(v: &V) -> Option<&str> {
    v.as_str()
        .filter(|s| matches!(*s, "container" | "keyboard" | "all"))
}

fn regions(v: &V) -> Option<V> {
    let (mut container, mut keyboard) = (false, false);
    for item in list(v) {
        let name = region(item)?;
        container |= name != "keyboard";
        keyboard |= name != "container";
    }
    let lost = match (container, keyboard) {
        (true, true) => "auto",
        (false, false) => "all",
        (false, true) => "container",
        (true, false) => "keyboard",
    };
    Some(keyword(lost.into()))
}

// An omitted side list denotes every edge. Only extended layout allows
// physical sides, which need a known writing direction.
pub(super) fn safe(kind: &str, v: &V, direction: &V) -> Option<V> {
    if kind == "safeAreaRegions" {
        return regions(v);
    }
    let extended = kind == "extendedEdges";
    let (region, edges) = if extended {
        ("container", list(v))
    } else {
        let region = region(&v["regions"]["value"])?;
        let edges = list(&v["edges"]["value"]);
        if edges.is_empty() {
            return None;
        }
        if edges.iter().any(|v| v == "all") {
            return Some(keyword(region.into()));
        }
        (region, edges)
    };
    let mut selected = [false; 4];
    for item in edges {
        match item.as_str()? {
            "top" => selected[0] = true,
            "bottom" => selected[1] = true,
            "leading" => selected[2] = true,
            "trailing" => selected[3] = true,
            "horizontal" => selected[2..].fill(true),
            "vertical" => selected[..2].fill(true),
            "all" if extended => selected.fill(true),
            "none" if extended => {}
            side @ ("left" | "right") if extended && (direction == "rtl" || direction == "ltr") => {
                selected[if (side == "left") == (direction == "ltr") {
                    2
                } else {
                    3
                }] = true;
            }
            _ => return None,
        }
    }
    if selected == [false; 4] {
        return Some(keyword("auto".into()));
    }
    let mut words = vec![region];
    if !extended || selected != [true; 4] {
        for (include, name) in selected.into_iter().zip(["top", "bottom", "start", "end"]) {
            if include {
                words.push(name);
            }
        }
    }
    Some(keyword(words.join(" ")))
}
