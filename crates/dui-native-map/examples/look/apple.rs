use super::*;

pub(super) fn glyph(f: Js, name: Js, shape: Js) -> Reply {
    let glyphs = f.field("glyphs");
    if glyphs.at(name).yes() {
        return Err(format!("two glyphs are called {}", name.text()));
    }
    glyphs.set(name, shape);
    Ok(Js::UNDEFINED)
}

pub(super) fn text(f: Js, id: Js) -> Reply {
    let found = case(f, id)?.field("scenes").field("light").field("text");
    if !found.yes() {
        return Ok(found);
    }
    let out = Js::object();
    out.write("x", Js::num(round(found.field("x").n())));
    for k in ["color", "shows"] {
        out.write(k, found.field(k))
    }
    Ok(out)
}

pub(super) fn probe(f: Js, id: Js, name: Js, scene: Js) -> Reply {
    let v = case(f, id)?
        .field("scenes")
        .at(scene)
        .field("measured")
        .at(name);
    if v == Js::UNDEFINED {
        return Err(format!(
            "{} has no {} in {}",
            id.text(),
            name.text(),
            scene.text()
        ));
    }
    // Only the top-level numeric fields of a record are rounded. Lists are shared.
    let rounded = |v: Js| {
        if v.kind() == 1 {
            Js::num(round(v.n()))
        } else {
            v
        }
    };
    if v.kind() != 2 {
        return Ok(rounded(v));
    }
    let out = Js::object();
    for key in v.keys() {
        out.set(key, rounded(v.at(key)))
    }
    Ok(out)
}

pub(super) fn system_token(f: Js, seen: Js, under: Js) -> Js {
    let system = f.field("system");
    if !system.yes() {
        return Js::NULL;
    }
    let base = if !under.yes() {
        system.field("window")
    } else {
        under
    };
    let base = base.colors().map(|s| channels(&s));
    let seen = seen.colors().map(|s| channels(&s));
    let tokens = system.field("tokens");
    for key in tokens.keys() {
        let colors = tokens.at(key).pair();
        if (0..2).all(|i| near(over(channels(&colors[i].text()), base[i]), seen[i])) {
            return key;
        }
    }
    Js::NULL
}

pub(super) fn add(f: Js, key: Js, entry: Js) -> Reply {
    let tokens = f.field("tokens");
    let known = tokens.at(key);
    if known.yes() && !known.same_colors(entry) {
        return Err(format!("token {} has two values", key.text()));
    }
    tokens.set(key, entry);
    Ok(Js::UNDEFINED)
}

pub(super) fn color(f: Js, token: Js, id: Js, name: Js, field: Js, under: Js, opts: Js) -> Reply {
    let entry = |schemes: [&'static str; 2]| -> Reply {
        let read = |scheme: &'static str| -> Reply {
            let v = probe(f, id, name, Js::literal(scheme))?;
            Ok(if field.yes() { v.at(field) } else { v })
        };
        let out = pair([read(schemes[0])?, read(schemes[1])?]);
        out.write("source", Js::literal("measured"));
        Ok(out)
    };
    let active = entry(["light", "dark"])?;
    let flag = opts.field("inactive");
    let inactive = if flag == Js::UNDEFINED || flag.yes() {
        entry(["light-inactive", "dark-inactive"])?
    } else {
        active
    };
    let changes = !active.same_colors(inactive);
    if !changes {
        let system = system_token(f, active, under);
        if system.yes() {
            return Ok(Js::str(&format!("${}", system.text())));
        }
    }
    let known = f.field("tokens").at(token) != Js::UNDEFINED;
    add(f, token, active)?;
    let twins = f.field("inactive");
    if known && changes != twins.at(token).yes() {
        return Err(format!("token {} has two inactive values", token.text()));
    }
    if changes {
        let twin = Js::str(&format!("{}Inactive", token.text()));
        add(f, twin, inactive)?;
        twins.set(token, twin);
    }
    Ok(Js::str(&format!("${}", token.text())))
}

pub(super) fn changed(usual: Js, own: Js, noise: f64) -> Reply {
    let out = Js::object();
    for token in usual.keys() {
        let mut now = own.at(token);
        if now.0 <= 1
            && let Some(base) = token.text().strip_suffix("Inactive")
        {
            now = own.at(Js::str(base))
        }
        if !now.yes() {
            continue;
        }
        if now
            .colors()
            .iter()
            .zip(usual.at(token).colors())
            .any(|(a, b)| !tint::same(a, &b, noise))
        {
            out.set(token, pair(now.pair()));
        }
    }
    Ok(out)
}

fn refs(v: &[String; 2]) -> [&str; 2] {
    v.each_ref().map(String::as_str)
}

pub(super) fn shades(colors: Js, tints: Js, options: Js) -> Reply {
    let tint = tints.keys().next().ok_or("missing tint")?;
    let app = tint.text();
    let bases = options
        .field("bases")
        .items()
        .take(2)
        .map(|name| (name.text(), colors.at(name).colors()))
        .collect::<Vec<_>>();
    let windows = colors.at(options.field("window")).colors();
    let seen = tints.at(tint);
    for token in seen.keys() {
        let key = token.text();
        let original = colors.at(token);
        if !original.yes() || bases.iter().any(|(name, _)| name == &key) {
            continue;
        }
        let own = seen.at(token).colors();
        let usual = original.colors();
        let count = if key.ends_with("Inactive") { 2 } else { 1 };
        let found = bases.iter().take(count).rev().find_map(|(name, t)| {
            tint::pair(
                name,
                refs(t),
                &app,
                refs(&usual),
                refs(&own),
                refs(&windows),
            )
        });
        if let Some(shades) = found {
            let next = pair(shades.map(|s| Js::str(&s)));
            next.write("source", original.field("source"));
            colors.set(token, next);
        } else if own.iter().all(|c| c == &app) {
            let next = original.copy();
            next.write("author", Js::str("accentColor"));
            colors.set(token, next);
        }
    }
    Ok(Js::UNDEFINED)
}
