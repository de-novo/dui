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
    let arguments = obj([
        ("fromXDelta", n(x - a)),
        ("toXDelta", n(0.)),
        ("fromYDelta", n(y - b)),
        ("toYDelta", n(0.)),
        ("duration", g.at("duration").clone()),
        ("interpolator", g.at("interpolator").clone()),
    ]);
    Ok(obj([
        ("motion", text("effect")),
        ("type", text("translate")),
        ("arguments", arguments),
        ("unit", text("dp")),
        ("trigger", obj([("kind", text("change"))])),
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
pub(super) fn resource(f: &F) -> Read<(&'static str, &F)> {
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
pub(super) fn animator(v: &F) -> bool {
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
pub(super) fn length(v: &F) -> f64 {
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
    let mut plan = obj([(
        "trigger",
        obj([("kind", text("presence")), ("phase", text(phase))]),
    )]);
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
            Ok(extra) if !extra.at("tracks").items().is_empty() => plan.put("around", extra),
            Ok(_) => (),
            Err(e) => plan.put("error", text(&e)),
        }
    }
    Ok(plan)
}
