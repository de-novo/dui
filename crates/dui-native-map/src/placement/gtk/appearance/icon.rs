//! The host owns the theme dictionary. Probe only the requested theme,
//! in order, and interpret the actual file name after fallback.
use super::*;

pub(super) fn select(v: &F) -> Result<F> {
    let source = v.at("source");
    if let Some(path) = source.string("url").filter(|s| !s.is_empty()) {
        return Ok(obj([("path", text(path))]));
    }
    match source.text() {
        Some("none") => return Ok(obj([("hide", F::Bool(true))])),
        Some("builtin") => return Ok(F::Null),
        _ => {}
    }
    let name = source
        .field("icon")
        .filter(|i| **i != F::Null)
        .unwrap_or(v.at("near"))
        .text()
        .ok_or("The facts do not include the name of the icon")?;
    let plain = name.strip_suffix("-symbolic").unwrap_or(name);
    let symbolic = format!("{plain}-symbolic");
    let keys = match v.string("style").unwrap_or("requested") {
        "symbolic" => vec![text(symbolic), text(plain)],
        "regular" => vec![text(plain), text(symbolic)],
        "requested" => vec![text(name), text(plain)],
        _ => vec![],
    };
    let mut result = obj([
        ("name", text(name)),
        ("keys", F::List(keys)),
        ("take", F::Bool(v.has("near"))),
    ]);
    result.assign("theme", v.field("theme"));
    Ok(result)
}

pub(super) fn picture(v: &F) -> Result<F> {
    let path = v.string("path").filter(|p| !p.is_empty()).ok_or_else(|| {
        format!(
            "{} has no file for {}",
            v.string("icons").unwrap_or_default(),
            v.string("name").unwrap_or_default()
        )
    })?;
    let stem = path
        .rsplit_once('.')
        .filter(|(_, ext)| {
            !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .map_or(path, |(name, _)| name);
    let symbolic = stem.ends_with("-symbolic");
    let reference = obj([("kind", text("project")), ("path", text(path))]);
    let center = obj([("alignment", n(0.5))]);
    let layer = obj([
        (
            "paint",
            obj([("kind", text("image")), ("reference", reference)]),
        ),
        ("position", obj([("x", center.clone()), ("y", center)])),
        ("size", obj([("kind", text("contain"))])),
        (
            "repeat",
            obj([("x", text("noRepeat")), ("y", text("noRepeat"))]),
        ),
    ]);
    let mut rows = vec![];
    if symbolic {
        rows.push(keyword("background", "currentcolor"));
    }
    rows.push(style(
        if symbolic { "maskLayers" } else { "fillLayers" },
        obj([
            ("kind", text("fillLayers")),
            ("layers", F::List(vec![layer])),
        ]),
    ));
    Ok(F::List(rows))
}
