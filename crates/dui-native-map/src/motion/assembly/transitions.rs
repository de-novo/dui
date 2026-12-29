//! Window transitions, with theme defaults and the other side's fallback.
use super::{
    schedule::{Scene, inherited, schedule},
    visibility::{animate, append, pixels},
    *,
};
pub(super) fn items(f: &F) -> Read<F> {
    if f.string("attribute")
        .is_some_and(|a| a.starts_with("fragment"))
    {
        return Ok(f.at("items").clone());
    }
    let theme = if let Some(key) = f.string("theme") {
        windows()?
            .at("themes")
            .field(key)
            .ok_or_else(|| gap("The theme is a fact of the application", key))?
    } else {
        if !f.has("items") {
            return Err("The theme of the window is a fact of the application".into());
        }
        &F::Null
    };
    Ok(overlay(theme, f.at("items")))
}
pub(super) fn lookup<'a>(f: &'a F, key: &str) -> Read<&'a F> {
    f.at("transitions")
        .field(key)
        .filter(|v| exists(v))
        .or(windows()?.at("transitions").field(key))
        .ok_or_else(|| gap("The transition resource is a fact of the application", key))
}
pub(super) fn resource<'a>(f: &'a F, items: &F, attr: &str) -> Read<Option<&'a F>> {
    let fallback = attr
        .replace("ReturnTransition", "EnterTransition")
        .replace("ReenterTransition", "ExitTransition")
        .replace("popupExitTransition", "popupEnterTransition");
    match items.string(attr).or_else(|| items.string(&fallback)) {
        None | Some("@null") => Ok(None),
        Some(key) => lookup(f, key).map(Some),
    }
}
pub(super) fn geometry(f: &F, root: [f64; 4], phase: &'static str) -> Read<Scene> {
    let density = f.at("density").number();
    let grid = |b| pixels(b, density.unwrap_or(1.));
    Ok(Scene {
        root: grid(root),
        size: [root[2], root[3]],
        density,
        phase,
        rate: f.at("refreshRate").number(),
        rtl: f.string("direction") == Some("rtl"),
        epicenter: f
            .field("epicenter")
            .filter(|x| exists(x))
            .map(views::rect)
            .transpose()?
            .map(grid),
        elevation: None,
    })
}
fn root(f: &F, fragment: bool) -> Read<[f64; 4]> {
    if exists(f.at("root")) {
        return views::rect(f.at("root"));
    }
    if fragment {
        return Err(
            "A fragment's transition runs in its container, whose box is a fact of the layout"
                .into(),
        );
    }
    let [w, h] = pair(f.at("window")).ok_or("The window size is a fact of the device")?;
    Ok([0., 0., w, h])
}
fn wait(f: &F, items: &F, attribute: &str) -> Read<bool> {
    let flag = match attribute {
        "windowEnterTransition" => "windowAllowEnterTransitionOverlap",
        "windowReenterTransition" => "windowAllowReturnTransitionOverlap",
        "fragmentEnterTransition" => "fragmentAllowEnterTransitionOverlap",
        "fragmentReenterTransition" => "fragmentAllowReturnTransitionOverlap",
        _ => return Ok(false),
    };
    if !no(items, flag) {
        return Ok(false);
    }
    need(
        f,
        "waitsMs",
        &gap(
            "The views wait until those of the other window have gone, which is the length of that window's transition",
            flag,
        ),
    )?;
    Ok(true)
}
pub(super) fn window(f: &F, length: bool) -> Read<F> {
    let attribute = f
        .string("attribute")
        .ok_or("The navigation names the transition attribute it reads")?;
    let phase = match attribute {
        "windowEnterTransition"
        | "fragmentEnterTransition"
        | "windowReenterTransition"
        | "fragmentReenterTransition" => "enter",
        "windowExitTransition"
        | "fragmentExitTransition"
        | "windowReturnTransition"
        | "fragmentReturnTransition" => "exit",
        _ => {
            return Err(gap(
                "The attribute is not one of a side of a navigation",
                attribute,
            ));
        }
    };
    let style = items(f)?;
    let fragment = attribute.starts_with("fragment");
    let empty = if length { n(0.) } else { F::List(vec![]) };
    if !fragment && !yes(&style, "windowActivityTransitions") {
        return Ok(empty);
    }
    let waiting = !length && wait(f, &style, attribute)?;
    let mut out = vec![];
    if !length && f.string("part") == Some("background") {
        if attribute == "windowReturnTransition" {
            return Err("The background fades out once the system has made the window translucent, at a time that the application does not set".into());
        }
        if attribute == "windowEnterTransition" {
            let duration = num(&style, "windowTransitionBackgroundFadeDuration", 300.);
            let timing = obj([("duration", n(duration)), ("startOffset", n(0.))]);
            out.push(animate(phase, "alpha", 0., 1., timing, false));
        }
    } else {
        let Some(node) = resource(f, &style, attribute)? else {
            return Ok(empty);
        };
        let root = root(f, fragment)?;
        let scene = geometry(f, root, phase)?;
        if !length {
            need(f, "views", "The transition reads the views of the window")?;
        }
        let views = views::window(f.at("views"), root)?;
        if !length {
            need(
                f,
                "node",
                "The element's place among the views is a fact of the layout",
            )?;
        }
        let tree = inherited(node, &F::Null);
        let plan = schedule(&tree, &views, &scene)?;
        if length {
            return Ok(if plan.end.is_finite() {
                n(plan.end)
            } else {
                text(&js_text(plan.end))
            });
        }
        for run in plan.runs {
            if run.view.at("path") == f.at("node") {
                append(&mut out, &scene, &run, 0.)?
            }
        }
    }
    if waiting {
        for row in &mut out {
            // Opaque offsets still need the host's primitive conversion.
            let mut spec = row.at("spec").clone();
            let mut timing = args(&spec).clone();
            if let (Some(start), Some(wait)) =
                (timing.at("startOffset").number(), f.at("waitsMs").number())
                && (start + wait).is_finite()
            {
                timing.put("startOffset", n(start + wait));
                spec.put("arguments", timing);
                row.put("spec", spec);
            } else {
                row.put("wait", F::Bool(true));
            }
        }
    }
    Ok(F::List(out))
}
pub(super) fn popup(f: &F) -> Read<F> {
    let a = f
        .string("attribute")
        .ok_or("The popup names the transition attribute it reads")?;
    let phase = match a {
        "popupEnterTransition" => "enter",
        "popupExitTransition" => "exit",
        _ => return Err(gap("The attribute is not a popup transition", a)),
    };
    let items = if truth(f.at("items")) {
        f.at("items")
    } else {
        let theme = f
            .string("theme")
            .ok_or("The theme of the popup is a fact of the application")?;
        let styles = windows()?
            .at("popups")
            .field(theme)
            .ok_or_else(|| gap("The theme is a fact of the application", theme))?;
        let style = f.string("popupStyle").ok_or(
            "The kind of popup names the style attribute of the theme it takes: popupStyle",
        )?;
        styles
            .field(style)
            .ok_or_else(|| gap("The theme names no such popup style", style))?
    };
    let Some(node) = resource(f, items, a)? else {
        return Ok(F::List(vec![]));
    };
    f.at("density").number().ok_or("The reveal places the popup on the pixels of the screen, whose density is a fact of the device")?;
    let [w, h] =
        pair(f.at("size")).ok_or("The size of the popup's background is a fact of the layout")?;
    if !f.has("epicenter") {
        return Err("The popup's anchor, relative to the popup, is a fact of the layout; a popup shown at a place without one has `epicenter: null`".into());
    }
    let root = [0., 0., w, h];
    let mut scene = geometry(f, root, phase)?;
    scene.rtl = false;
    let [x, y] = visibility::center(scene.root);
    scene.epicenter.get_or_insert([x, y, x, y]);
    scene.elevation = Some(num(f, "elevation", num(items, "popupElevation", 0.)));
    let views = [obj([("box", numbers(root)), ("path", numbers([0.]))])];
    let tree = inherited(node, &F::Null);
    let mut out = vec![];
    for run in schedule(&tree, &views, &scene)?.runs {
        if name(run.leaf) == "transition" {
            out.push(reveal::animation(&scene, &run)?)
        } else {
            append(&mut out, &scene, &run, 0.)?
        }
    }
    Ok(F::List(out))
}
