//! Opaque background held until the last window animation finishes.
use super::{
    navigation::{animator, length, resource},
    *,
};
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
