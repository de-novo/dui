//! Widgets sized by constraints and measured children. Keep logical edges
//! separate from physical coordinates until the rule supplies a target.
use super::{Change, Result, Scope, V, dp, json, last, number, text};

impl Scope {
    fn length(&self, name: &str, n: f64) -> V {
        self.like(
            text(&self.rule["gives"][name]),
            json!(n),
            json!({"unit":"dp"}),
        )
    }

    pub(super) fn placed(&self, edge: &str, n: f64) -> V {
        let path = format!("{}.{edge}", text(&self.rule["gives"]));
        self.like(&path, json!(n), json!({"unit":"dp"}))
    }

    fn measured(&self, key: &str, what: &str, axis: &str) -> Result<f64> {
        let name = &self.rule[key];
        number(&self.around(name, what)?[axis], text(name))
    }

    fn flag(&self) -> bool {
        self.given(last(&self.facts[self.ids[0]]["path"])) == true
    }
}

/// LimitedBox adds maxima only on open axes. Placeholder fills a bounded
/// axis and uses its fallback length everywhere else.
pub(super) fn constrained(s: &Scope, c: &mut Change) -> Result<()> {
    let limit = s.rule["by"] == "limitWhenOpen";
    let mut limits = json!({});
    for &i in &s.ids {
        let fact = &s.facts[i];
        let path = text(&fact["path"]);
        let (axis, key) = if path.to_ascii_lowercase().ends_with("width") {
            ("width", "maxWidth")
        } else {
            ("height", "maxHeight")
        };
        let name = &s.rule["limits"][axis];
        if s.around(name, &format!("whether the parent limits the {axis}"))? == false {
            let n = number(&fact["value"], path)?;
            if limit {
                limits[key] = dp(n);
            } else {
                c.gives.push(s.length(axis, n));
            }
        } else if !limit {
            c.gives
                .push(s.like(text(&s.rule["gives"][axis]), json!("infinity"), V::Null));
        }
    }
    if limits != json!({}) {
        c.gives.push(s.give(limits, V::Null));
    }
    Ok(())
}

pub(super) fn room(s: &Scope, c: &mut Change) -> Result<()> {
    if s.given("fit") == "max" {
        for axis in ["width", "height"] {
            c.gives
                .push(s.like(text(&s.rule["gives"][axis]), json!("infinity"), V::Null));
        }
    }
    Ok(())
}

pub(super) fn edges(s: &Scope, c: &mut Change) -> Result<()> {
    let size = s.given("size");
    let rect = s
        .near("rect")
        .filter(|v| !v.is_null())
        .ok_or("It places the rect of the transition, and the facts do not include it")?;
    c.take.extend(s.named("rect"));
    let at = |k: &str| number(&rect[k], k);
    let left = at("left")?;
    let top = at("top")?;
    let right = number(&size["width"], "width")? - at("right")?;
    let bottom = number(&size["height"], "height")? - at("bottom")?;
    for (edge, n) in [
        ("left", left),
        ("top", top),
        ("right", right),
        ("bottom", bottom),
    ] {
        c.gives.push(s.placed(edge, n));
    }
    Ok(())
}

pub(super) fn tree_step(s: &Scope, c: &mut Change) -> Result<()> {
    let name = &s.rule["depth"];
    let depth = number(
        s.around(name, "how deep the row is in the tree")?,
        text(name),
    )?;
    let step = s.given("indentation");
    let width = depth
        * number(
            s.rule["steps"].get(text(step)).unwrap_or(step),
            "indentation",
        )?;
    if width != 0. {
        c.gives.push(s.give(json!({"start":dp(width)}), V::Null));
    }
    Ok(())
}

pub(super) fn moved(s: &Scope, c: &mut Change) -> Result<()> {
    let r = &s.rule;
    let key = text(&r["with"]);
    let edge = number(s.given("edgeOffset"), "edgeOffset")?;
    let by = if let Some(v) = s.near(key) {
        c.take.extend(s.named(key));
        number(v, key)?
    } else {
        number(&r["usual"], key)?
    };
    c.gives.push(s.give(
        json!(edge + by),
        json!({"unit":"dp","on":r["on"],"state":r["state"]}),
    ));
    Ok(())
}

pub(super) fn share(s: &Scope, c: &mut Change) -> Result<()> {
    let name = &s.rule["child"];
    let child = s.around(name, "the size of the child")?;
    let vertical = s
        .near("axis")
        .is_none_or(|v| v.is_null() || v == "vertical");
    let (along, across) = if vertical {
        ("height", "width")
    } else {
        ("width", "height")
    };
    for (axis, key) in [(along, "sizeFactor"), (across, "fixedCrossAxisSizeFactor")] {
        let v = s.given(key);
        if !v.is_null() {
            let n = number(v, key)?.max(0.) * number(&child[axis], text(name))?;
            c.gives.push(s.length(axis, n));
        }
    }
    if c.gives.is_empty()
        && s.ids
            .iter()
            .all(|&i| last(&s.facts[i]["path"]) == "fixedCrossAxisSizeFactor")
    {
        return Ok(());
    }
    let align = s.given("axisAlignment");
    let bias = if align.is_null() {
        0.
    } else {
        number(align, "axisAlignment")?
    };
    let place = s.given("alignment");
    let (start, y) = if vertical { (-1., bias) } else { (bias, -1.) };
    let value = if place.is_null() {
        json!({"start":{"value":start},"y":{"value":y}})
    } else {
        place.clone()
    };
    let paths = &s.rule["gives"];
    c.gives
        .push(s.like(text(&paths["clip"]), json!("hardEdge"), V::Null));
    c.gives.push(s.like(text(&paths["align"]), value, V::Null));
    Ok(())
}

pub(super) fn offset(s: &Scope, c: &mut Change) -> Result<()> {
    let offset = s.given("offset");
    for (edge, key) in [("left", "dx"), ("top", "dy")] {
        c.gives.push(s.placed(edge, number(&offset[key], key)?));
    }
    Ok(())
}

pub(super) fn middle(s: &Scope, c: &mut Change) -> Result<()> {
    if !s.flag() {
        return Ok(());
    }
    let bar = s.measured("bar", "the width of the bar", "width")?;
    let title = s.measured("middle", "the width of the title", "width")?;
    let before = s.measured(
        "leading",
        "the width of the buttons before the title",
        "width",
    )?;
    let after = s.measured(
        "trailing",
        "the width of the buttons after the title",
        "width",
    )?;
    let key = text(&s.rule["spacing"]);
    let gap = number(
        s.near(key)
            .filter(|v| !v.is_null())
            .unwrap_or(&s.rule["usual"]),
        key,
    )?;
    let center = (bar - title) / 2.;
    let start = if center + title > bar - after {
        bar - after - title - gap
    } else {
        center.max(before + gap)
    };
    c.gives
        .push(s.give(json!(start), json!({"unit":"dp","on":s.rule["on"]})));
    Ok(())
}

pub(super) fn behind(s: &Scope, c: &mut Change) -> Result<()> {
    let height = s.measured("bar", "the height of the bar", "height")?;
    let n = if s.flag() { 0. } else { height };
    c.gives
        .push(s.give(json!(n), json!({"unit":"dp","on":s.rule["on"]})));
    Ok(())
}

pub(super) fn mark(s: &Scope, c: &mut Change) -> Result<()> {
    let mut extra = json!({"on":s.rule["on"]});
    let width = if s.given("indicatorSize") == "tab" {
        json!("infinity")
    } else {
        extra["unit"] = json!("dp");
        json!(s.measured("label", "the width of the tab label", "width")?)
    };
    c.gives.push(s.give(width, extra));
    Ok(())
}

pub(super) fn action_line(s: &Scope, c: &mut Change) -> Result<()> {
    let width = |key| s.measured(key, "the widths of the bar and of its action", "width");
    let ratio = width("action")? / width("bar")?;
    let key = "actionOverflowThreshold";
    if ratio <= number(s.given(key), key)? {
        return Ok(());
    }
    for item in s.rule["gives"].as_array().ok_or("Missing action layout")? {
        let mut extra = json!({});
        for name in ["unit", "on"] {
            if let Some(v) = item.get(name) {
                extra[name] = v.clone();
            }
        }
        let mut fact = s.like(text(&item["path"]), item["value"].clone(), extra);
        if item.get("on").is_none()
            && let Some(o) = fact.as_object_mut()
        {
            o.remove("on");
        }
        c.gives.push(fact);
    }
    Ok(())
}
