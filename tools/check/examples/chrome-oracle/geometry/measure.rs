//! Page deltas, parent-relative movement and displacement by a preceding sibling.
use super::{Value, js, json};
use std::collections::HashMap;

pub const AXES: [&str; 4] = ["x", "y", "width", "height"];
const OFFSET: [&str; 4] = ["x", "y", "xFromRight", "yFromBottom"];
pub type Rect = [f64; 4];

pub fn rect(value: &Value) -> Rect {
    AXES.map(|key| value[key].as_f64().unwrap_or_default())
}

pub fn relative([x, y, w, h]: Rect, [left, top, _, _]: Rect) -> Rect {
    [x - left, y - top, w, h]
}

fn offset([x, y, _, _]: Rect, [left, top, w, h]: Rect) -> Rect {
    [x - left, y - top, x - (left + w), y - (top + h)]
}

fn object(keys: [&str; 4], values: Rect) -> Value {
    keys.into_iter().zip(values.map(js::number)).collect()
}

pub fn bounds(values: Rect) -> Value {
    object(AXES, values)
}

fn delta(a: Rect, b: Rect) -> Rect {
    std::array::from_fn(|i| a[i] - b[i])
}

fn max(values: &[f64]) -> f64 {
    values.iter().fold(0_f64, |m, v| m.max(v.abs()))
}

pub fn measure(row: &mut Value, actual: Rect, expected: Rect) {
    let d = delta(actual, expected);
    let error = max(&d);
    row["deltas"] = bounds(d);
    row["maxAbsDelta"] = js::number(error);
    row["within2px"] = json!(error <= 2.);
    row["within4px"] = json!(error <= 4.);
}

pub fn comparison(actual: Rect, expected: Rect, frame: (&Value, &Value), sibling: bool) -> Value {
    let (keys, transform): (_, fn(Rect, Rect) -> Rect) = if sibling {
        (OFFSET, offset)
    } else {
        (AXES, relative)
    };
    let a = transform(actual, rect(frame.0));
    let b = transform(expected, rect(frame.1));
    let d = delta(a, b);
    json!({
        "actual": object(keys,a),
        "expected": object(keys,b),
        "deltas": object(keys,d),
        "maxAbsDelta": js::number(max(&d))
    })
}

struct Drift {
    position: f64,
    size: f64,
    page: f64,
    root: bool,
}

impl Drift {
    fn local(row: &Value) -> Self {
        let d = rect(&row["deltas"]);
        let mut position = row["relativeToParent"].get("deltas").map(rect).unwrap_or(d);
        for (i, key) in ["xFromRight", "yFromBottom"].iter().enumerate() {
            if row["previousSiblingOffset"]["deltas"][key]
                .as_f64()
                .is_some_and(|v| v.abs() <= 4.)
            {
                position[i] = 0.;
            }
        }
        Self {
            position: max(&position[..2]),
            size: max(&d[2..]),
            page: max(&d),
            root: false,
        }
    }
}

pub fn classify(rows: &mut [Value]) {
    // Only scored rows can explain drift. A missing relation is distinct from no relation.
    let mut by_id: HashMap<_, _> = rows
        .iter()
        .filter(|r| r["deltas"].is_object())
        .map(|r| (js::text(&r["nodeId"]), Drift::local(r)))
        .collect();
    for row in rows.iter_mut().filter(|r| r["deltas"].is_object()) {
        let key = js::text(&row["nodeId"]);
        let own = &by_id[&key];
        let parent = row["parentNodeId"].as_str().and_then(|id| by_id.get(id));
        let sibling = row["previousSiblingNodeId"]
            .as_str()
            .and_then(|id| by_id.get(id));
        let parent_moved =
            parent.is_some_and(|p| p.position > 4. || (own.position > 4. && p.size > 4.));
        let sibling_moved = sibling.is_some_and(|s| s.page > 4.);
        let stable_parent =
            !js::truthy(&row["parentNodeId"]) || (parent.is_some() && !parent_moved);
        let stable_sibling =
            !js::truthy(&row["previousSiblingNodeId"]) || (sibling.is_some() && !sibling_moved);
        let independent = row["independentParentFrame"] == true && parent.is_some_and(|p| p.root);
        let local = own.position.max(own.size);
        let class = if own.page <= 4. && local <= 4. {
            "within-threshold"
        } else if local > 4. && (stable_parent || independent) && stable_sibling {
            "root-cause"
        } else if max(&rect(&row["deltas"])[..2]) > 4.
            && (local <= 4. || parent_moved || sibling_moved)
        {
            "inherited-drift"
        } else {
            "unclassified"
        };
        row["geometryClassification"] = class.into();
        row["localMaxAbsDelta"] = js::number(local);
        row["parentWithinThreshold"] = stable_parent.into();
        row["previousSiblingWithinThreshold"] = stable_sibling.into();
        if let Some(drift) = by_id.get_mut(&key) {
            drift.root = class == "root-cause";
        }
    }
}
