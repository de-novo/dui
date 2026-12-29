//! A level uses the nearest foreground colors unless the surrounding
//! style is itself a level. Prominence is read only on the label path
//! or as an optional constraint on explicitly colored levels.
use super::*;
const LEVELS: [&str; 5] = ["primary", "secondary", "tertiary", "quaternary", "quinary"];
const SHARES: [f64; 5] = [1., 0.5, 0.25, 0.18, 0.18];
fn role<'a>(rule: &'a F, style: &'a F) -> Option<(&'a str, &'a F)> {
    if flag(style, "nested") {
        return None;
    }
    let (path, name) = style.string("api")?.rsplit_once('.')?;
    if !path.ends_with("ShapeStyle") {
        return None;
    }
    Some((name, rule.at("only").field(name)?))
}
fn handle(style: &F) -> F {
    F::object([("index", style.at("index").clone())])
}
fn api(name: &F) -> F {
    F::object([("style", F::object([("api", name.clone())]))])
}
fn thin(mut style: F, level: usize) -> F {
    if level > 0 {
        style.put("thin", F::Bool(true));
        style.put("share", num(SHARES[level]));
    }
    style
}
fn prominence(v: &F, optional: bool) -> Result<&str, F> {
    v.string("prominence").ok_or_else(|| {
        F::object([
            ("ask", text("prominence")),
            ("optional", F::Bool(optional)),
            (
                "reason",
                text("whether the background behind the view is prominent"),
            ),
        ])
    })
}
fn label(v: &F, level: usize) -> Plan {
    let rule = v.at("rule");
    let style = |key| {
        rule.at(key)
            .items()
            .get(level)
            .ok_or_else(|| fail("The label style for this level is not given"))
    };
    match prominence(v, false)? {
        "standard" => Ok(api(style("labels")?)),
        "increased" => Ok(F::object([("style", style("prominent")?.clone())])),
        name => Err(fail(&format!(
            "The background prominence {name} is not known"
        ))),
    }
}
fn foreground(v: &F, level: usize, direct: bool) -> Plan {
    let Some(styles) = v.field("foreground") else {
        return Err(F::object([
            ("ask", text("foreground")),
            ("reason", text("the foreground style around the view")),
        ]));
    };
    let items = styles.items();
    let Some(first) = items.first() else {
        return label(v, if direct { 0 } else { level })
            .map(|s| if direct { thin(s, level) } else { s });
    };
    if items.len() > 1
        && v.string("path")
            .is_some_and(|s| s.contains("foregroundStyle"))
    {
        return Err(fail(
            "What a level means on a view with several foreground styles around it is not measured",
        ));
    }
    let surrounding = role(v.at("rule"), first).map(|(_, r)| r);
    if surrounding.is_some_and(|r| flag(r, "foreground")) {
        return Err(fail(
            "The foreground style around the view is that of a view further out",
        ));
    }
    if direct {
        return Ok(thin(handle(first), level));
    }
    if surrounding.is_some_and(|r| r.has("level")) {
        return label(v, level);
    }
    if prominence(v, true)? == "increased" {
        return Err(fail(
            "What a foreground style becomes on a prominent background is not measured",
        ));
    }
    Ok(if items.len() > 1 {
        handle(&items[level.min(items.len() - 1)])
    } else {
        thin(handle(first), level)
    })
}
fn usual(v: &F, name: &str, r: &F, level: usize) -> Plan {
    if r.has("around") {
        let Some(other) = v.field("replacement") else {
            return Err(F::object([
                ("ask", text("replacement")),
                ("name", text(name)),
                ("reason", text(&format!("the {name} style around the view"))),
            ]));
        };
        if *other != F::Null {
            return Ok(thin(handle(other), level));
        }
    }
    let colors = r.at("usual").items();
    if let Some(color) = colors.get(level) {
        return Ok(api(color));
    }
    if flag(r, "isClosed") {
        return Err(fail(&format!(
            "The {} level of {name} is not measured",
            LEVELS[level]
        )));
    }
    let first = colors
        .first()
        .ok_or_else(|| fail("The usual style for this role is not given"))?;
    Ok(thin(api(first), level))
}
pub(super) fn resolve(v: &F) -> Plan {
    let rule = v.at("rule");
    let name = v.string("name").unwrap_or("");
    let named = rule.at("only").at(name);
    let level = named.at("level").number().unwrap_or(0.) as usize;
    if level >= LEVELS.len() {
        return Err(fail("The style level is not known"));
    }
    let (key, chosen) = if let Some(receiver) = v.field("receiver") {
        if let Some(role) = role(rule, receiver) {
            role
        } else if receiver.field("api") == rule.field("primary") {
            return label(v, level);
        } else if receiver.field("api") == rule.field("secondary") || flag(receiver, "nested") {
            return Err(fail(
                "A level of a style that is one itself is not measured",
            ));
        } else {
            return Ok(thin(handle(receiver), level));
        }
    } else {
        (name, named)
    };
    if chosen.has("usual") {
        usual(v, key, chosen, level)
    } else {
        foreground(v, level, flag(chosen, "foreground"))
    }
}
