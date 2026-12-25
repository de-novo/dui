//! Only an explicit callback result can supply a size or a point.
//! The converter never runs application code.
use super::{Change, Result, Scope, V, json, text};

pub(super) fn read(s: &Scope, c: &mut Change) -> Result<()> {
    if s.own().get("value") == Some(&V::Null) {
        return Ok(());
    }
    let path = text(&s.own()["path"]);
    let missing =
        |what: &str| format!("{path} is code of the app, and the facts do not include {what}");
    let rule = &s.rule;
    if rule["by"] == "callbackPlace" {
        let point = &s.value()["result"];
        for (side, key) in [("left", "dx"), ("top", "dy")] {
            let n = point[key]
                .as_f64()
                .ok_or_else(|| missing("the point it returns"))?;
            c.gives.push(s.placed(side, n));
        }
        return Ok(());
    }
    let value = s
        .value()
        .get("result")
        .ok_or_else(|| missing("what it returns"))?;
    if let Some(each) = rule["each"].as_str() {
        let items = value.as_array().ok_or_else(|| {
            format!("{path} gives one length for each item, and the facts do not include them all")
        })?;
        let axis = s
            .near("scrollDirection")
            .filter(|x| !x.is_null())
            .unwrap_or(&rule["axis"]);
        let key = axis
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("It depends on the scroll axis, and the facts do not include scrollDirection")?;
        for (i, item) in items.iter().enumerate() {
            let on = format!("{each}-{}", i + 1);
            c.gives.push(s.like(
                text(&rule["gives"][key]),
                item.clone(),
                json!({"unit":"dp","on":on}),
            ));
        }
    } else {
        let v = match rule["as"].as_str() {
            Some(name) if !value.is_null() => json!({(name):value}),
            Some(_) | None => value.clone(),
        };
        c.gives.push(s.give(v, V::Null));
    }
    Ok(())
}
