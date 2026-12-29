//! Model constraint expressions from GTK constraint objects and Qt Quick
//! anchors. The host retains the actual widget and source references.
//! https://doc.qt.io/qt-6/qtquick-positioning-anchors.html
//! https://docs.gtk.org/gtk4/class.Constraint.html
use super::*;

fn element(name: &str, own: Option<&str>) -> Result<String> {
    if matches!(name, "super" | "parent") {
        return Ok("parent".into());
    }
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return Err(format!(
            "The facts do not include the name of the widget {name}"
        ));
    }
    Ok(if Some(name) == own {
        "self".into()
    } else {
        format!("#{name}")
    })
}

fn signed(x: f64) -> String {
    if x == 0. {
        String::new()
    } else {
        format!(
            " {} {}",
            if x < 0. { "-" } else { "+" },
            js_text(six_decimals(x.abs()))
        )
    }
}

fn priority(v: Option<&F>, default: &str) -> Result<&'static str> {
    let s = v.map_or_else(
        || default.into(),
        |f| {
            f.text()
                .map(str::to_owned)
                .unwrap_or_else(|| f.to_json().to_string())
        },
    );
    match word(&s, "gtk-constraint-strength-").as_str() {
        "1001001000" | "required" => Ok(""),
        "1000000000" | "strong" => Ok(" @900"),
        "1000" | "medium" => Ok(" @500"),
        "1" | "weak" => Ok(" @100"),
        _ => Err(format!(
            "The strength {s} has no place among the named strengths"
        )),
    }
}

fn attribute(v: &F) -> Result<String> {
    let raw = if v == &F::Null {
        "none"
    } else {
        v.text().ok_or("The attribute is no edge of a widget")?
    };
    let name = word(raw, "gtk-constraint-attribute-");
    if !matches!(
        name.as_str(),
        "none"
            | "left"
            | "right"
            | "top"
            | "bottom"
            | "start"
            | "end"
            | "width"
            | "height"
            | "center-x"
            | "center-y"
            | "baseline"
    ) {
        return Err(format!("{raw} is no edge of a widget"));
    }
    Ok(name)
}

fn constraint(f: &F) -> Result<String> {
    let target = attribute(f.at("target-attribute"))?;
    if target == "none" {
        return Err("The constraint does not include the edge that it sets".into());
    }
    let relation = f.string("relation").unwrap_or("eq");
    let sign = match word(relation, "gtk-constraint-relation-").as_str() {
        "eq" => "=",
        "le" => "<=",
        "ge" => ">=",
        _ => return Err(format!("{relation} is no relation of a constraint")),
    };
    let source = attribute(f.at("source-attribute"))?;
    let component = |key, default| {
        f.field(key)
            .filter(|v| **v != F::Null)
            .map_or(Ok(default), |v| number(v, key))
    };
    let offset = component("constant", 0.)?;
    let factor = component("multiplier", 1.)?;
    let other = element(f.string("source").unwrap_or("parent"), f.string("target"))?;
    let rhs = if source == "none" {
        js_text(six_decimals(offset))
    } else {
        let multiple = if factor == 1. {
            String::new()
        } else {
            format!(" * {}", js_text(six_decimals(factor)))
        };
        format!("{other}.{source}{multiple}{}", signed(offset))
    };
    Ok(format!(
        "{target} {sign} {rhs}{}",
        priority(f.field("strength"), "required")?
    ))
}

fn guide(f: &F) -> Result<Vec<String>> {
    let mut out = vec![];
    for side in ["width", "height"] {
        for (key, op) in [("min", ">="), ("max", "<="), ("nat", "=")] {
            let Some(value) = f.field(&format!("{key}-{side}")) else {
                continue;
            };
            let x = number(value, side)?;
            if key == "min" && x == 0. {
                continue;
            }
            let strength = if key == "nat" {
                priority(f.field("strength").filter(|s| **s != F::Null), "medium")?
            } else {
                ""
            };
            out.push(format!("{side} {op} {}{strength}", js_text(x)));
        }
    }
    Ok(out)
}

fn model(lines: &[String]) -> F {
    keyword(
        "edgeConstraint",
        &F::Text(lines.join(", ")).to_json().to_string(),
    )
}

const LINES: [(&str, &str, &str); 7] = [
    ("left", "left", "leftMargin"),
    ("right", "right", "rightMargin"),
    ("top", "top", "topMargin"),
    ("bottom", "bottom", "bottomMargin"),
    ("horizontalCenter", "center-x", "horizontalCenterOffset"),
    ("verticalCenter", "center-y", "verticalCenterOffset"),
    ("baseline", "baseline", "baselineOffset"),
];
const BAD_LINE: &str = "The anchor does not name a line of another item, such as title.right";

fn anchors(v: &F) -> Result<F> {
    for owner in v.at("owners").items() {
        item_owner(Some(owner))?;
    }
    let f = v.at("fields");
    let mut take = vec![];
    let mut lines = vec![];
    let mut distance = |key: &str| {
        if let Some(own) = f.field(key) {
            return Some(own);
        }
        let value = v.at("near").field(key)?;
        take.push(text(format!("anchors.{key}")));
        Some(value)
    };
    for (key, edge, offset) in LINES {
        let center = matches!(key, "horizontalCenter" | "verticalCenter") && f.has("centerIn");
        let (name, line) = if center {
            (f.string("centerIn").ok_or(BAD_LINE)?, key)
        } else {
            let Some(value) = f.field(key) else { continue };
            value
                .text()
                .and_then(|s| s.rsplit_once('.'))
                .filter(|(name, _)| !name.is_empty())
                .ok_or(BAD_LINE)?
        };
        let (_, other, _) = LINES
            .iter()
            .find(|(anchor, _, _)| *anchor == line)
            .ok_or(BAD_LINE)?;
        let mut amount = distance(offset).filter(|x| **x != F::Null);
        if amount.is_none() && offset.ends_with("Margin") {
            amount = distance("margins").filter(|x| **x != F::Null);
        }
        let x = amount.map_or(Ok(0.), |a| number(a, offset))?;
        let delta = signed(if matches!(edge, "right" | "bottom") {
            -x
        } else {
            x
        });
        lines.push(format!("{edge} = {}.{other}{delta}", element(name, None)?));
    }
    if lines.is_empty() {
        return Err("The facts do not include the line that the item is anchored to".into());
    }
    Ok(obj([("model", model(&lines)), ("take", F::List(take))]))
}

pub(super) fn read(v: &F) -> Result<F> {
    match v.string("op") {
        Some("anchors") => anchors(v),
        Some("guides") => Ok(model(&guide(v.at("fields"))?)),
        Some("constraints") => {
            let mut lines = vec![];
            for f in v.at("fields").items() {
                if !f.has("target") {
                    return Err("The constraint does not include the widget that it places".into());
                }
                lines.push(constraint(f)?);
            }
            let parent = element(v.string("target").unwrap_or("parent"), None)? == "parent";
            Ok(obj([("parent", F::Bool(parent)), ("model", model(&lines))]))
        }
        _ => Err("Unknown edge rule".into()),
    }
}
