//! Resolve Android window styles and animator resources. The adapter applies
//! the returned effect or animator plan to its original source and trigger.
use super::*;
pub(super) fn movement(f: &F) -> Read<F> {
    if !f.has("windowNoMoveAnimation") && !f.has("theme") {
        return Err(
            "Whether the theme sets windowNoMoveAnimation is a fact of the application".into(),
        );
    }
    if yes(f, "windowNoMoveAnimation") || yes(f, "pinned") {
        return Ok(F::Null);
    }
    let place = |k| {
        pair(f.at(k)).ok_or_else(|| {
            gap(
                "The window's place before and after the change is a fact of the layout",
                k,
            )
        })
    };
    let [x, y] = place("before")?;
    let [a, b] = place("after")?;
    if x == a && y == b {
        return Ok(F::Null);
    }
    let g = args(
        windows()?
            .at("resources")
            .at("@android:anim/window_move_from_decor"),
    );
    Ok(obj([
        ("fromXDelta", n(x - a)),
        ("toXDelta", n(0.)),
        ("fromYDelta", n(y - b)),
        ("toYDelta", n(0.)),
        ("duration", g.at("duration").clone()),
        ("interpolator", g.at("interpolator").clone()),
    ]))
}
fn popup(f: &F) -> Read<&str> {
    match f.string("popupAnimationStyle") {
        Some("@empty" | "@null") => Ok("@null"),
        None | Some("@android:style/Animation.PopupWindow") => {
            if !f.has("isDropDown") {
                return Err("Whether the popup drops down from its anchor is a fact of the application's call".into());
            }
            Ok(if !truth(f.at("isDropDown")) {
                "@null"
            } else if truth(f.at("aboveAnchor")) {
                "Animation.DropDownUp"
            } else {
                "Animation.DropDownDown"
            })
        }
        Some(s) => Ok(s.strip_prefix("@android:style/").unwrap_or(s)),
    }
}
fn resource(f: &F) -> Read<(&'static str, &F)> {
    let a = f
        .string("attribute")
        .ok_or("The navigation names the attribute of the window animation style it reads")?;
    let phase = match a {
        "launchTaskBehindSourceAnimation" | "windowShowAnimation" => "enter",
        "launchTaskBehindTargetAnimation" | "windowHideAnimation" => "exit",
        _ if a.ends_with("EnterAnimation") => "enter",
        _ if a.ends_with("ExitAnimation") => "exit",
        _ => {
            return Err(gap(
                "The attribute is not one of a window that comes or goes",
                a,
            ));
        }
    };
    let style = if truth(f.at("popup")) {
        popup(f)?
    } else {
        f.string("windowAnimationStyle")
            .ok_or("The theme of the window names its window animation style")?
    };
    if style == "@null" {
        return Ok((phase, &F::Null));
    }
    let w = windows()?;
    let items = f
        .at("styles")
        .field(style)
        .or(w.at("styles").field(style))
        .ok_or_else(|| {
            gap(
                "The window animation style is a fact of the application",
                style,
            )
        })?;
    let Some(key) = items.string(a).filter(|k| *k != "@null") else {
        return Ok((phase, &F::Null));
    };
    let r = f
        .at("resources")
        .field(key)
        .or(w.at("resources").field(key))
        .ok_or_else(|| gap("The animation resource is a fact of the application", key))?;
    Ok((phase, r))
}
fn animator(v: &F) -> bool {
    name(v) == "objectAnimator" || name(v) == "set" && children(v).iter().any(animator)
}
fn within(v: &F, fills: bool, root: bool) -> Read<F> {
    let mut out = v.clone();
    let mut g = obj([]);
    for (k, val) in args(v).pairs() {
        if root
            && matches!(
                k.as_str(),
                "zAdjustment"
                    | "hasRoundedCorners"
                    | "detachWallpaper"
                    | "background"
                    | "showBackdrop"
                    | "backdropColor"
                    | "showWallpaper"
            )
        {
            continue;
        }
        if let Some(s) = val.text().filter(|s| s.ends_with("%p")) {
            if !fills {
                return Err(gap(
                    "A share of the screen is read only for a window that fills the screen",
                    s,
                ));
            }
            g.put(k, text(&s[..s.len() - 1]))
        } else {
            g.put(k, val.clone())
        }
    }
    out.put("arguments", g);
    if v.has("children") {
        out.put(
            "children",
            F::List(
                children(v)
                    .iter()
                    .map(|c| within(c, fills, false))
                    .collect::<Read<_>>()?,
            ),
        )
    }
    Ok(out)
}
fn length(v: &F) -> f64 {
    let duration = args(v).at("duration").number();
    let span = if v.has("children") {
        children(v)
            .iter()
            .map(|child| {
                duration.map_or_else(
                    || length(child),
                    |d| num(args(child), "startOffset", 0.) + d,
                )
            })
            .fold(0., f64::max)
    } else {
        duration.unwrap_or(0.)
    };
    num(args(v), "startOffset", 0.) + span
}
fn around(f: &F, v: &F) -> Read<F> {
    let g = args(v);
    let mut tracks = vec![];
    let z = match g.string("zAdjustment").unwrap_or("normal") {
        "normal" => 0.,
        "top" => 1.,
        "bottom" => -1.,
        s => return Err(gap("The stacking of the window is not known", s)),
    };
    if z != 0. {
        tracks.push(held(
            "zIndex",
            obj([("kind", text("number")), ("value", n(z))]),
        ))
    }
    if truth(g.at("hasRoundedCorners")) {
        let r = need(
            f,
            "screenCornerRadius",
            "A window that moves has the corners of the screen, whose radius is a fact of the device",
        )?;
        let radius = obj([("value", r.clone()), ("unit", text("dp"))]);
        let corner = obj([("x", radius.clone()), ("y", radius)]);
        let zero = obj([("value", n(0.)), ("unit", text("px"))]);
        let round =
            obj(["topLeft", "topRight", "bottomRight", "bottomLeft"]
                .map(|key| (key, corner.clone())));
        let mut inset = obj(["top", "right", "bottom", "left"].map(|key| (key, zero.clone())));
        inset.put("round", round);
        let clip = obj([("shape", obj([("inset", inset)]))]);
        tracks.push(held(
            "clipShape",
            obj([("kind", text("clipShape")), ("clips", F::List(vec![clip]))]),
        ))
    }
    Ok(obj([
        ("timing", obj([("durationMs", n(length(v)))])),
        ("tracks", F::List(tracks)),
    ]))
}
fn value(g: &F, k: &str) -> Read<F> {
    let v=g.field(k).ok_or_else(||gap("An animator without the value it starts from starts from the view's own, which the navigation does not give",k))?;
    if v.number().is_some() {
        return Ok(obj([("value", v.clone())]));
    }
    if let Ok(r) = prepare::Action::Resource.read(&obj([("value", v.clone())]))
        && r.has("unit")
    {
        return Ok(r);
    }
    Err(gap("The value of the animator is not known", &label(v)))
}
fn animate(g: &F, start: f64) -> Read<F> {
    let (a, b) = (value(g, "valueFrom")?, value(g, "valueTo")?);
    let input = need(g, "propertyName", "The animator names no property")?;
    let mut times = obj([]);
    for k in ["duration", "interpolator", "repeatCount", "repeatMode"] {
        times.assign(k, g.field(k))
    }
    times.put("startOffset", n(start));
    let unit = a
        .field("unit")
        .or(b.field("unit"))
        .cloned()
        .unwrap_or_else(|| text("px"));
    Ok(obj([
        ("input", input.clone()),
        (
            "values",
            obj([
                ("from", a.at("value").clone()),
                ("to", b.at("value").clone()),
            ]),
        ),
        ("unit", unit),
        (
            "spec",
            obj([("type", text("objectAnimator")), ("arguments", times)]),
        ),
    ]))
}
pub(super) fn navigation(f: &F) -> Read<F> {
    let (phase, r) = resource(f)?;
    if !exists(r) {
        return Ok(F::Null);
    }
    let mut plan = obj([("phase", text(phase))]);
    if animator(r) {
        let mut rows = vec![];
        vectors::visit(r, 0., false, &mut |g, start| {
            rows.push(animate(g, start)?);
            Ok(())
        })?;
        plan.put("animations", F::List(rows))
    } else {
        let fills = pair(f.at("window")).is_some_and(|size| Some(size) == pair(f.at("screen")));
        plan.put("effect", within(r, fills, true)?);
        // Only report an unavailable corner after evaluating the effect.
        match around(f, r) {
            Ok(extra) => plan.put("around", extra),
            Err(e) => plan.put("error", text(&e)),
        }
    }
    Ok(plan)
}
fn opaque(v: &F, key: &str) -> Read<String> {
    let color = prepare::Action::Color.read(v)?;
    let [r, g, b, _] = color.items() else {
        return Err(gap("The color is a resource of the application", key));
    };
    let byte = |v: &F| v.number().unwrap_or(0.) as u8;
    Ok(format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b)))
}
fn color(f: &F, g: &F) -> Read<Option<String>> {
    if !truth(g.at("showBackdrop")) {
        return Ok(None);
    }
    for (v, k) in [(f, "optionsColor"), (g, "backdropColor")] {
        if !v.has(k) {
            continue;
        }
        let s = v.string(k).unwrap_or_default();
        if matches!(s, "#000" | "#0000" | "#000000")
            || s.len() == 9 && s.starts_with("#00") && s[3..].bytes().all(|b| b.is_ascii_hexdigit())
        {
            continue;
        }
        return opaque(v.at(k), k).map(Some);
    }
    let value = need(
        f,
        "colorBackground",
        "The backdrop takes the colorBackground of the task's theme, which is a fact of the application",
    )?;
    let s = value.text().unwrap_or_default().to_ascii_lowercase();
    Ok(
        if s.len() == 7
            || s.len() == 5 && s.starts_with("#f")
            || s.len() == 9 && s.starts_with("#ff")
        {
            opaque(value, "colorBackground").ok()
        } else {
            None
        },
    )
}
pub(super) fn backdrop(f: &F) -> Read<F> {
    let ws = need(
        f,
        "windows",
        "The backdrop reads the windows of the navigation",
    )?
    .items();
    let mut shown = vec![];
    let mut task = false;
    let mut base = f.clone();
    base.assign("windows", None);
    for w in ws {
        let fact = overlay(&base, w);
        let (_, r) = resource(&fact)?;
        if exists(r) && !animator(r) {
            shown.push((args(r).clone(), length(r)))
        }
        task |= w
            .string("attribute")
            .is_some_and(|a| a.starts_with("taskOpen") || a.starts_with("taskClose"));
    }
    if task && !yes(f, "translucent") && !yes(f, "wallpaper") {
        return Err("A task that opens or closes lays the overview background of the system's palette under its windows, unless one is translucent or the wallpaper shows".into());
    }
    let mut colors = vec![];
    let mut end = 0_f64;
    for (g, d) in shown {
        end = end.max(d);
        if let Some(c) = color(f, &g)?
            && !colors.contains(&c)
        {
            colors.push(c)
        }
    }
    let Some(first) = colors.first() else {
        return Ok(F::List(vec![]));
    };
    if colors.len() > 1 {
        return Err(gap(
            "Windows that show backdrops of different colors give the one of the last change of the transition",
            &colors.join(" "),
        ));
    }
    let track = held(
        "background",
        obj([("kind", text("color")), ("value", text(first))]),
    );
    Ok(F::List(vec![obj([
        ("trigger", obj([("kind", text("change"))])),
        ("timing", obj([("durationMs", n(end))])),
        ("tracks", F::List(vec![track])),
    ])]))
}
