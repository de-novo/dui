//! Choose an edge effect before asking the glow or stretch sampler to run.
use super::{F, Read, gap, last, number, text};

fn drawn(rule: &F, chain: &F) -> Read<bool> {
    let Some(key) = rule.string("effect") else {
        return Ok(true);
    };
    for item in chain.items() {
        if item == &F::Null {
            return Ok(false);
        }
        match item.text().and_then(|name| rule.at("effects").field(name)) {
            Some(F::Bool(true)) => (),
            Some(F::Bool(false)) => return Ok(false),
            _ => return Err(gap("custom", key)),
        }
    }
    Ok(true)
}

fn opposite(side: &str) -> Option<&'static str> {
    match side {
        "left" => Some("right"),
        "right" => Some("left"),
        "top" => Some("bottom"),
        "bottom" => Some("top"),
        _ => None,
    }
}

fn side<'a>(rule: &F, v: &'a F) -> Read<Option<&'a str>> {
    let side = v.at("impact").string("side").unwrap_or_default();
    if let Some(direction) = rule.string("direction")
        && matches!(side, "leading" | "trailing")
    {
        if v.at("shown").at(side) == &F::Bool(false) {
            return Ok(None);
        }
        let end = match last(v.at("direction")) {
            Some("up") => "top",
            Some("down") => "bottom",
            other => other.unwrap_or_default(),
        };
        let start = opposite(end).ok_or_else(|| gap("A motion value is not known", direction))?;
        return Ok(Some(if side == "leading" { start } else { end }));
    }
    opposite(side).ok_or_else(|| gap("The side is not known", side))?;
    Ok(Some(side))
}

pub(super) fn plan(v: &F) -> Read<F> {
    let rule = v.at("rule");
    if !drawn(rule, v.at("chain"))? {
        return Ok(F::Null);
    }
    let stretch = rule.string("stretch");
    let stretched = if stretch.is_some() && rule.has("glow") {
        v.at("apiLevel")
            .number()
            .ok_or_else(|| gap("overscrollKind", ""))?
            >= rule
                .at("since")
                .number()
                .ok_or_else(|| gap("overscrollKind", ""))?
    } else {
        stretch.is_some()
    };
    let impact = v
        .field("impact")
        .ok_or("The speed that the edge takes up is known only in playback")?;
    let Some(side) = side(rule, v)? else {
        return Ok(F::Null);
    };
    let mut plan = F::object([
        ("side", text(side)),
        ("trigger", F::object([("kind", text("gesture"))])),
    ]);
    if !stretched && impact.has("pulled") {
        return Err(
            "The glow under a finger depends on its whole way, which is known only in playback"
                .into(),
        );
    }
    if stretched
        && stretch == Some("distance")
        && impact.at("length").number().is_none_or(|n| n <= 0.)
    {
        return Err(
            "The length of the scroller that the speed is measured against is not known".into(),
        );
    }
    let velocity = match impact.field("velocity") {
        None if stretched => 0.,
        value => value
            .and_then(F::number)
            .ok_or("The speed that the edge takes up is known only in playback")?,
    };
    plan.put(
        "velocity",
        number(if stretched && !impact.has("pulled") {
            velocity.abs()
        } else {
            velocity
        }),
    );
    if stretched {
        plan.put("stretch", rule.at("stretch").clone());
        plan.assign("length", impact.field("length"));
        if let Some(pulled) = impact.field("pulled") {
            plan.put(
                "pulled",
                number(pulled.number().ok_or("The movement needs finite numbers")?),
            );
        }
    }
    Ok(plan)
}
