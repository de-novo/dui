//! Read a metric only when the active GTK mode needs it. Negative limits
//! reset a size request. An explicit zero still participates in clamping.
use super::*;

fn limit(v: &F, k: &str) -> Option<f64> {
    v.field(k).map(measured).filter(|x| *x >= 0.)
}

fn wanted(v: &F, width: f64) -> Result<F> {
    let rule = v.at("rule");
    let align = word(v.string("align").unwrap_or("fill"), "gtk-align-");
    if align != "fill" {
        return Ok(obj([
            ("path", rule.at("gives").at("most").clone()),
            ("value", n(width)),
        ]));
    }
    if !v.has("given") {
        return Ok(request(
            "given",
            "the width that the parent gives the widget",
        ));
    }
    let room = number(v.at("given"), rule.string("given").unwrap_or_default())?;
    Ok(obj([
        ("path", rule.at("gives").at("least").clone()),
        ("value", n(room)),
    ]))
}

fn widths(v: &F) -> Result<F> {
    let rule = v.at("rule");
    let mut opts = obj([("one", v.at("one").clone())]);
    opts.assign("fewest", rule.field("fewest"));
    let least = limit(v, "width").or_else(|| limit(v, "min"));
    let most = limit(v, "max").or_else(|| limit(v, "natural"));
    if least.is_none() && most.is_none() {
        return Ok(F::List(vec![]));
    }
    opts.assign("least", least.map(n).as_ref());
    opts.assign("most", most.map(n).as_ref());
    let ellipsis = word(v.string("ellipsis").unwrap_or_default(), "pango-ellipsize-");
    if !matches!(ellipsis.as_str(), "" | "none") {
        if !v.has("text") {
            return Ok(request("text", "the width of the text on one line"));
        }
        opts.put(
            "cut",
            n(number(
                v.at("text"),
                rule.string("text").unwrap_or_default(),
            )?),
        );
    }
    let result = characters(&opts);
    let mut rows = vec![];
    if let Some(value) = result.field("least") {
        rows.push(obj([
            ("path", rule.at("gives").at("least").clone()),
            ("value", value.clone()),
        ]));
    }
    if let Some(value) = result.at("most").number() {
        let next = wanted(v, value)?;
        if next.has("need") {
            return Ok(next);
        }
        rows.push(next);
    }
    Ok(F::List(rows))
}

fn wrap(v: &F) -> Result<F> {
    let mode = word(v.string("mode").unwrap_or_default(), "gtk-natural-wrap-");
    if mode == "inherit" {
        return Ok(F::List(vec![]));
    }
    let path = v
        .at("rule")
        .at("widths")
        .field(&mode)
        .ok_or_else(|| format!("{mode} is no natural wrap mode"))?;
    if !v.has("width") {
        let mut ask = request(
            "width",
            &format!("the width of the text with the natural wrap mode {mode}"),
        );
        ask.put("path", path.clone());
        return Ok(ask);
    }
    let next = wanted(v, number(v.at("width"), &mode)?)?;
    if next.has("need") {
        Ok(next)
    } else {
        Ok(F::List(vec![next]))
    }
}

fn content(v: &F) -> Result<F> {
    let side = v.at("rule").string("side").unwrap_or_default();
    if !v.has("propagate") {
        return Err(format!(
            "The limit applies with propagate-natural-{side}, which the facts do not include"
        ));
    }
    if !yes(v, "propagate") {
        return Ok(F::Null);
    }
    if !v.has("content") {
        return Ok(request("content", "the natural size of the content"));
    }
    let size = number(v.at("content").at(side), side)?;
    let least = limit(v, "least").unwrap_or(0.);
    let most = limit(v, "most").unwrap_or(f64::INFINITY);
    Ok(n(size.min(most).max(least)))
}

fn lines(v: &F) -> Result<F> {
    if v.has("single") {
        if !yes(v, "single") {
            return Ok(F::Null);
        }
        let keys = v.at("rule").at("letter").items();
        let mut total = 0.;
        for (key, path) in ["up", "down"].into_iter().zip(keys) {
            if !v.has(key) {
                let mut ask = request(key, "the ascent and descent of the font");
                ask.put("path", path.clone());
                return Ok(ask);
            }
            total += number(v.at(key), path.text().unwrap_or_default())?;
        }
        return Ok(n(total));
    }
    let count = if v.string("op") == Some("lineFactor") {
        number(v.at("factor"), "line-height")?
    } else {
        val(v, "min").max(val(v, "natural"))
    };
    if count <= 0. {
        return Ok(F::Null);
    }
    if !v.has("line") {
        return Ok(request("line", "the line height of the font"));
    }
    Ok(n(count
        * number(
            v.at("line"),
            v.at("rule").string("line").unwrap_or_default(),
        )?))
}

fn column(v: &F) -> Result<F> {
    let mode = word(
        v.string("mode").unwrap_or_default(),
        "gtk-tree-view-column-",
    );
    if mode == "fixed" {
        if !yes(v, "present") {
            return Err("The facts do not include the fixed width of the column".into());
        }
        return Ok(F::Null);
    }
    v.at("rule")
        .at("rows")
        .field(&mode)
        .cloned()
        .ok_or_else(|| format!("{mode} is no sizing of a column"))
}

pub(super) fn read(v: &F) -> Result<F> {
    match v.string("op") {
        Some("word") => Ok(text(word(
            v.string("value").unwrap_or_default(),
            &format!("gtk-{}-", v.string("prefix").unwrap_or_default()),
        ))),
        Some("characters") => widths(v),
        Some("naturalWrap") => wrap(v),
        Some("contentSize") => content(v),
        Some("lines" | "lineFactor") => lines(v),
        Some("columnWidth") => column(v),
        Some("tracks") => {
            // The host repeats the one shared track at the original array
            // length. This also preserves the host's invalid-length error.
            let track = obj([("min", dp(0.)), ("max", obj([("fr", n(1.))]))]);
            Ok(obj([
                ("display", keyword("display", "grid")),
                (
                    "columns",
                    style(
                        "gridTemplateColumns",
                        obj([("kind", text("tracks")), ("tracks", F::List(vec![track]))]),
                    ),
                ),
            ]))
        }
        Some("cellWrap") => {
            if !yes(v, "present") {
                return Err(
                    "The wrap mode applies with wrap-width, which the facts do not include".into(),
                );
            }
            if measured(v.at("width")) < 0. {
                return Ok(F::Null);
            }
            Ok(text(word(
                v.string("mode").unwrap_or("char"),
                "pango-wrap-",
            )))
        }
        _ => Err("Unknown GTK measurement".into()),
    }
}
