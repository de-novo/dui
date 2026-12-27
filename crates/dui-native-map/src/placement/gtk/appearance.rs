//! A GTK object selects a layout, a visible part or matching declarations.
//! Send argument positions back to the host so SDK handles never move.
use super::*;
mod icon;

fn layout(v: &F) -> Result<F> {
    let class = v
        .string("path")
        .and_then(|path| path.split_once('.'))
        .map_or("", |pair| pair.0);
    if !setters::accepts(class, v.field("owner")) {
        return Err("Unverified GTK layout receiver".into());
    }
    let api = v.string("api").unwrap_or_default();
    let name = api
        .strip_prefix("Gtk.")
        .or_else(|| api.strip_prefix("Gtk"))
        .unwrap_or(api);
    let display = match name {
        "BoxLayout" | "CenterLayout" | "CellAreaBox" => "flex",
        "GridLayout" => "grid",
        _ => {
            return Err(format!(
                "The facts do not include how a {name} places the children"
            ));
        }
    };
    if (v.string("path") == Some("Widget.layout-manager")) == (name == "CellAreaBox") {
        return Err(format!("{api} does not belong to this GTK property"));
    }
    let fields = v
        .at("args")
        .items()
        .iter()
        .map(|arg| {
            let key = arg.string("name").unwrap_or_default();
            let path = if key == "orientation" {
                "Orientable.orientation".to_owned()
            } else {
                format!("{name}.{key}")
            };
            let mut member = obj([("path", text(path))]);
            if key.ends_with("spacing") && yes(arg, "numeric") {
                member.put("unit", text("dp"));
            }
            member
        })
        .collect();
    Ok(obj([
        ("display", keyword("display", display)),
        ("fields", F::List(fields)),
    ]))
}

fn selectors(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let value = v.string("value").unwrap_or_default();
    let words = if rule.has("words") {
        let prefix = format!("gtk-{}-", rule.string("enum").unwrap_or("undefined"));
        match rule.at("words").field(&word(value, &prefix)) {
            Some(F::Null) => return Ok(F::Null),
            Some(w) => vec![w.clone()],
            None => {
                return Err(format!(
                    "{value} is no value of {}",
                    last(v.string("path").unwrap_or_default())
                ));
            }
        }
    } else {
        if yes(v, "missing") {
            return Err(format!(
                "{value} is no value of {}",
                last(v.string("path").unwrap_or_default())
            ));
        }
        v.at("words").items().to_vec()
    };
    let template = rule.string("selector").unwrap_or_default();
    let keys = words
        .iter()
        .map(|s| text(template.replacen("{}", s.text().unwrap_or_default(), 1)))
        .collect();
    Ok(obj([("keys", F::List(keys)), ("words", F::List(words))]))
}

fn scale(v: &F) -> Result<F> {
    let dpi = number(v.at("dpi"), "gtk-xft-dpi")?;
    if dpi <= 0. {
        return Ok(F::Null);
    }
    let rule = v.at("rule");
    let factor = dpi / 1024. / number(rule.at("usual"), "desktop resolution")?;
    if !v.has("path") {
        return Ok(F::Bool(true));
    }
    if !rule.at("sizes").items().contains(v.at("path")) {
        return Ok(F::Null);
    }
    let size = number(v.at("size"), v.string("path").unwrap_or_default())?;
    Ok(n(size * factor))
}

fn pages(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let name = v.string("name").or_else(|| rule.string("usual"));
    let pages = v.at("pages");
    if !name.is_some_and(|key| pages.items().iter().any(|p| p.text() == Some(key))) {
        return Err(format!(
            "{} does not name the page {}",
            rule.string("pages").unwrap_or_default(),
            name.unwrap_or("undefined")
        ));
    }
    Ok(F::List(
        pages
            .items()
            .iter()
            .filter(|p| p.text() != name)
            .cloned()
            .collect(),
    ))
}

pub(super) fn read(v: &F) -> Result<F> {
    let rule = v.at("rule");
    match v.string("op") {
        Some("layoutObject") => layout(v),
        Some("cssRules") => selectors(v),
        Some("textResolution") => scale(v),
        Some("shownPage") => pages(v),
        Some("iconFile") => icon::select(v),
        Some("picture") => icon::picture(v),
        Some("partChosen") => rule
            .at("hides")
            .field(v.string("value").unwrap_or_default())
            .cloned()
            .ok_or_else(|| {
                format!(
                    "{} is not true or false",
                    v.string("path").unwrap_or_default()
                )
            }),
        Some("partShown") => {
            if !matches!(v.at("value"), F::Bool(_)) {
                return Err(format!(
                    "{} is not true or false",
                    last(v.string("path").unwrap_or_default())
                ));
            }
            Ok(F::Bool(v.at("value") == rule.at("hides")))
        }
        Some("ownMenubar") if !v.has("wants") => {
            Err("The facts do not include show-menubar of the window".into())
        }
        Some("ownMenubar") if !v.has("shell") => {
            Ok(request("shell", "whether the desktop shows the menu bar"))
        }
        Some("ownMenubar") => Ok(F::Bool(yes(v, "wants") && !yes(v, "shell"))),
        Some("shrinkingLabel") if !yes(v, "enabled") => Ok(F::List(vec![])),
        Some("menuArrow" | "shrinkingLabel") if !v.has("content") => Ok(request(
            "content",
            "whether the button shows a label, an icon or a child",
        )),
        Some("menuArrow") => Ok(F::Bool(
            yes(v, "always") || v.string("content") == Some("label"),
        )),
        Some("shrinkingLabel") => Ok(F::List(if v.string("content") == Some("label") {
            vec![
                obj([
                    ("path", rule.at("gives").at("end").clone()),
                    ("value", text("end")),
                ]),
                obj([
                    ("path", rule.at("gives").at("least").clone()),
                    ("value", n(0.)),
                    ("unit", text("dp")),
                ]),
            ]
        } else {
            vec![]
        })),
        Some("alwaysSensitive") => Ok(if yes(v, "enabled") {
            rule.at("state").clone()
        } else {
            F::Null
        }),
        _ => Err("Unknown desktop appearance".into()),
    }
}
