use super::{F, V, json, keyword, length, only, paint, value, write};
use std::sync::LazyLock;

static NAMES: LazyLock<serde_json::Result<V>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../rules/native-background.v1.json"
    ))
});

fn word(kind: &str, v: &V) -> Option<V> {
    NAMES.as_ref().ok()?[kind].get(v.as_str()?).cloned()
}

fn axis(v: &V) -> Option<V> {
    if only(v, &["alignment"]).is_some() && v["alignment"].is_number() {
        return Some(v.clone());
    }
    let at = length(v, true, true)?;
    Some(if at["unit"] == "percent" {
        json!({"alignment":at["value"].as_f64()?/100.})
    } else {
        json!({"alignment":0,"offset":at})
    })
}

fn size(v: &V) -> Option<V> {
    if matches!(v.as_str(), Some("auto" | "contain" | "cover")) {
        return Some(json!({"kind":v}));
    }
    only(v, &["width", "height"])?;
    let mut out = json!({"kind":"auto"});
    for (key, item) in v.as_object()? {
        if item != "auto" {
            out["kind"] = json!("explicit");
            out[key] = length(item, false, true)?;
        }
    }
    Some(out)
}

fn layer(k: &str, v: &V) -> Option<V> {
    Some(match k {
        "size" => size(v)?,
        "clip" | "origin" => word("box", v)?,
        "blendMode" => word(k, v)?,
        "position" => {
            only(v, &["x", "y"])?;
            json!({"x":axis(&v["x"])?,"y":axis(&v["y"])?})
        }
        "repeat" => match v.as_str() {
            Some("repeat-x") => json!({"x":"repeat","y":"noRepeat"}),
            Some("repeat-y") => json!({"x":"noRepeat","y":"repeat"}),
            Some(_) => json!({"x":word(k,v)?,"y":word(k,v)?}),
            None => json!({"x":word(k,&v["x"])?,"y":word(k,&v["y"])?}),
        },
        _ => return None,
    })
}

// CSS Backgrounds 3 §3.1 repeats shorter lists. The last clip also
// determines the clip of the color below the images.
pub(super) fn background(p: &F) -> Option<Vec<V>> {
    let image = value(p, "image", V::Null);
    let mut fills = if image.is_null() || image == "none" {
        json!({"kind":"fillLayers","layers":[]})
    } else {
        paint::read("fills", &image, &V::Null)?
    };
    let layers = fills["layers"].as_array_mut()?;
    let mut clip = None;
    for (k, e) in p.pairs() {
        if k == "image" {
            continue;
        }
        let values = e.at("fact").at("value").items();
        if values.is_empty() {
            return None;
        }
        let items = values
            .iter()
            .map(|item| layer(k, &item.to_json()))
            .collect::<Option<Vec<_>>>()?;
        for (i, l) in layers.iter_mut().enumerate() {
            l[k] = items[i % items.len()].clone()
        }
        if k == "clip" {
            clip = Some(values[layers.len().saturating_sub(1) % items.len()].text()?)
        }
    }
    let mut out = vec![write("fillLayers", fills)];
    if let Some(k) = clip {
        out.push(write("backgroundClip", keyword(k.into())))
    }
    Some(out)
}

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

fn four(n: V) -> V {
    V::Object(
        SIDES
            .into_iter()
            .map(|k| (k.to_owned(), n.clone()))
            .collect(),
    )
}

fn edges(v: &V, width: bool) -> Option<V> {
    let mut out = json!({});
    for side in SIDES {
        let n = &v[side];
        if n.as_f64().is_some_and(|n| n >= 0.) || width && n == "auto" {
            out[side] = n.clone()
        } else {
            out[side] = length(n, false, true)?;
            if !width && out[side]["unit"] != "percent" {
                return None;
            }
        }
    }
    Some(out)
}

pub(super) fn border(p: &F) -> Option<Vec<V>> {
    let image = value(p, "source", V::Null);
    if image.is_null() || image == "none" {
        return Some(vec![write("borderImage", keyword("none".into()))]);
    }
    let source = paint::fill(&image)?;
    if source["kind"] == "solid" {
        return None;
    }
    let slice = value(p, "slice", four(json!({"value":100,"unit":"percent"})));
    let width = value(p, "width", four(json!(1)));
    let repeat = value(p, "repeat", json!({"x":"stretch","y":"stretch"}));
    only(&slice, &["top", "right", "bottom", "left", "fill"])?;
    only(&width, &SIDES)?;
    only(&repeat, &["x", "y"])?;
    let allowed = NAMES.as_ref().ok()?["border"].as_array()?;
    if !allowed.contains(&repeat["x"]) || !allowed.contains(&repeat["y"]) {
        return None;
    }
    let mut nine = json!({"kind":"nineSlice","source":source,"slice":edges(&slice,false)?,
        "width":edges(&width,true)?,"outset":four(json!(0)),"repeat":repeat});
    if slice.get("fill").map_or(Some(false), V::as_bool)? {
        nine["fill"] = json!(true)
    }
    Some(vec![write("borderImage", nine)])
}
