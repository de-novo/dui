//! A positive needs a complete pair per view and cohort. The old physical
//! controls are required too, but cannot contribute a claim.
use super::{Result, VIEWS};
use std::collections::BTreeMap;

const SIDES: [&str; 4] = [
    "opticalInsetTop",
    "opticalInsetStart",
    "opticalInsetBottom",
    "opticalInsetEnd",
];
pub(super) const PRIORITIES: [&str; 4] = [
    "contentHuggingX",
    "contentHuggingY",
    "contentResistanceX",
    "contentResistanceY",
];
pub(super) const BLENDS: [&str; 12] = [
    "source",
    "clear",
    "source-in",
    "source-out",
    "source-atop",
    "destination-in",
    "destination-out",
    "destination-over",
    "destination-atop",
    "xor",
    "plus",
    "plus-darker",
];

#[derive(Debug)]
struct Pair<'a> {
    image: &'a str,
    omitted: &'a str,
    alternate: usize,
}

fn observation<'a>(scores: &[&'a str], physical: bool) -> Result<Pair<'a>> {
    let &[removed, changed, image, omitted] = scores else {
        return Err("malformed image measurements".into());
    };
    let alternate = changed.parse::<usize>()?;
    let removal = removed.parse::<usize>()?;
    for digest in [image, omitted] {
        if digest.len() != 64 || !digest.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("invalid RGBA digest".into());
        }
    }
    if physical {
        if removal != 0 || alternate != 0 || image != omitted {
            return Err("physical frame must be ineffective".into());
        }
    } else if image == omitted || removal <= 8 || alternate <= 8 {
        return Err("no visible alternate or removal".into());
    }
    Ok(Pair {
        image,
        omitted,
        alternate,
    })
}

pub(super) fn insets() -> impl Iterator<Item = &'static str> {
    SIDES.into_iter()
}

fn placement(group: &str, p: &str, second: bool) -> Result<String> {
    let i = usize::from(second);
    let n = [8, 32][i];
    let text = match (group, p) {
        ("placement", "edgeConstraint") => format!("left = {}, top = {}", [32, 64][i], [40, 72][i]),
        ("edges", "edgeConstraint") => {
            format!("left = #anchor.right + {n}, top = #anchor.top + {n}")
        }
        ("centers", "edgeConstraint") => format!(
            "center-x = #anchor.center-x + {n}, center-y = #anchor.center-y + {}",
            n + 32
        ),
        ("sizes", "edgeConstraint") => format!(
            "left = #anchor.left, top = #anchor.bottom + 8, width = #anchor.width + {n}, height = #anchor.height + {n}"
        ),
        ("placement", "contentHuggingX" | "contentHuggingY") => {
            return Ok([400, 600][i].to_string());
        }
        ("placement", "contentResistanceX" | "contentResistanceY") => {
            return Ok([600, 400][i].to_string());
        }
        ("depth", "zIndex") => return Ok([2, 4][i].to_string()),
        ("left", "left") | ("top", "top") => return Ok(n.to_string()),
        (
            "alignment" | "dimensions" | "rtl-edges" | "rtl-dimensions" | "frame" | "rtl-frame",
            _,
        ) => {
            let side = SIDES
                .iter()
                .position(|s| *s == p)
                .ok_or("not an optical inset")?;
            let physical = if group.starts_with("rtl-") {
                [0, 3, 2, 1][side]
            } else {
                side
            };
            return Ok(([4, 6, 2, 8][physical] * (1 + i)).to_string());
        }
        _ => return Err("unexpected AppKit control".into()),
    };
    Ok(serde_json::to_string(&format!("\"{text}\""))?)
}

fn check_value(group: &str, p: &str, form: &str, second: bool, value: &str, basis: &str) -> Result {
    if group == "tiles" && p == "concentricCornerMinimum" {
        let amount = if second { 88.0 } else { 40.0 };
        let unit = form.strip_prefix("length:");
        let metric = basis.parse::<f64>()?;
        if !(form == "inherit" && metric == 1.0
            || unit.is_some_and(|u| super::super::apple::UNITS.contains(&u)))
            || !metric.is_finite()
            || metric <= 0.0
            || value.parse::<f64>()? != amount / metric
        {
            return Err("incorrect concentric minimum or unit".into());
        }
    } else if form != "inherit" || basis != "1" || value != placement(group, p, second)? {
        return Err("incorrect AppKit value or direction".into());
    }
    Ok(())
}

pub(super) fn trials(old: &str, new: &str) -> Result {
    let mut seen = BTreeMap::new();
    for (legacy, table, count) in [(true, old, 232), (false, new, 136)] {
        if table.lines().count() != count + 1 {
            return Err("incomplete Apple control series".into());
        }
        for line in table.lines().skip(1) {
            let fields: Vec<_> = line.split('\t').collect();
            let (view, g, p, form, v, value, basis, scores) = match (legacy, fields.as_slice()) {
                (true, &[view, g, p, v, value, ref tail @ ..]) => {
                    (view, g, p, "inherit", v, value, "1", tail)
                }
                (false, &[view, g, p, form, v, value, basis, ref tail @ ..]) => {
                    (view, g, p, form, v, value, basis, tail)
                }
                _ => return Err("malformed controls".into()),
            };
            if !VIEWS.contains(&view)
                || !matches!(v, "given" | "other")
                || legacy
                    != matches!(
                        g,
                        "placement"
                            | "alignment"
                            | "dimensions"
                            | "rtl-edges"
                            | "rtl-dimensions"
                            | "frame"
                            | "rtl-frame"
                    )
            {
                return Err("foreign view or cohort".into());
            }
            let second = v == "other";
            check_value(g, p, form, second, value, basis)?;
            let pair = observation(scores, g.ends_with("frame"))?;
            if seen.insert((view, g, p, form, second), pair).is_some() {
                return Err("repeated view or amount".into());
            }
        }
    }
    for (&(view, g, p, form, second), result) in &seen {
        let other = seen
            .get(&(view, g, p, form, !second))
            .ok_or("missing alternate")?;
        if result.omitted != other.omitted
            || result.alternate != other.alternate
            || (result.image == other.image) != g.ends_with("frame")
        {
            return Err("different control or identical alternate".into());
        }
        if g == "tiles" {
            let direct = seen
                .get(&(view, g, p, "inherit", second))
                .ok_or("missing minimum")?;
            if direct.image != result.image || direct.omitted != result.omitted {
                return Err("wrong clipped tiles".into());
            }
        }
    }
    Ok(())
}

pub(super) fn layers(text: &str) -> Result {
    let mut seen = BTreeMap::new();
    for row in text.lines().skip(1) {
        let fields: Vec<_> = row.split('\t').collect();
        let &[view, mode, ref scores @ ..] = fields.as_slice() else {
            return Err("malformed layer".into());
        };
        let pair = observation(scores, false)?;
        if !VIEWS.contains(&view)
            || !BLENDS.contains(&mode)
            || seen.insert((view, mode), pair).is_some()
        {
            return Err("unknown or repeated layer".into());
        }
    }
    for view in VIEWS {
        let mut unique = std::collections::BTreeSet::new();
        let reference = seen.get(&(view, "source")).ok_or("missing source")?;
        for mode in BLENDS {
            let pair = seen.get(&(view, mode)).ok_or("missing blend")?;
            if pair.omitted != reference.omitted || !unique.insert(pair.image) {
                return Err("duplicate layer or different backdrop".into());
            }
        }
    }
    Ok(())
}
